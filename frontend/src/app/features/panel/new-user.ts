import { ChangeDetectionStrategy, Component, computed, inject, input, output, signal } from '@angular/core';
import { toApiError } from '../../core/api/api-error';
import { AdminRole, Department, IdentApi } from '../../core/auth/app-modules';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { scrollIntoViewOnOpen } from '../../shared/scroll-into-view';
import { generatePassword } from './password';
import { ta, tieneEspaciosEnLosExtremos } from '../auth/acceso.textos';
import { RrhhApi, peticionAlta, rellenarDesdeCuenta, separarNombre } from '../rrhh/rrhh.api';
import { errorRrhh, tr } from '../rrhh/rrhh.textos';

/** Roles de las cuentas externas: no son de empleado. */
const ROLES_EXTERNOS = ['CLIENTE', 'COMERCIO'];

/**
 * Alta de una cuenta de empleado o de comercio colaborador con su rol inicial
 * (POST /ident/usuarios, permiso ident.usuarios_crear; RF-04, RF-14, PI-68, §8.1 regla 12).
 * Un jefe solo da altas en su departamento y con roles de empleado; administrador, jefe y
 * superadministrador los asigna administración (P-12). Lo comprueba el servidor y, si no deja,
 * se enseña su explicación. Los clientes del portal no se dan de alta aquí: piden el alta y la acepta
 * administración desde «Solicitudes» (PI-68, 17 dic 2026).
 * La contraseña inicial se genera al azar y se enseña una vez para dársela a la persona; tendrá que
 * cambiarla al entrar (PI-69).
 *
 * Con la cuenta de un empleado se crea a la vez su ficha de RR. HH. (RF-04, PI-03), enlazada a la
 * cuenta, para que le salga «Mi ficha» al entrar: el nombre, el correo y el departamento se copian de
 * la cuenta y quien da el alta escribe el resto (DNI o NIE, teléfono y domicilio). Es la misma alta
 * manual hecha por una persona (RN-16), no una automatización. Solo sale a quien tiene
 * `rrhh.empleados_crear` y si el servidor tiene el módulo rrhh. Si la cuenta se crea pero la ficha
 * no (por ejemplo, un DNI con la letra mal), la cuenta se conserva y se puede reintentar solo la ficha.
 * [PROVISIONAL · PI-112] Datos de RR. HH. pendientes de validación legal.
 *
 * Con la cuenta de un empleado, administración (`correo.cuentas_gestionar`) crea también su buzón
 * de correo, marcado por defecto (hoja del cliente, 21 dic 2026, bloque 5); antes solo se creaba
 * la primera vez que se abría (RF-95). Si la cuenta se crea pero el buzón no, se avisa: se puede
 * crear después desde la cuenta.
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-new-user',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './new-user.html',
  styleUrls: ['../../shared/controles.css', './admin-panel.css'],
})
export class NewUser {
  private readonly api = inject(IdentApi);
  private readonly rrhh = inject(RrhhApi);
  private readonly auth = inject(AuthService);

  protected readonly tr = tr;

  readonly roles = input.required<AdminRole[]>();
  readonly departments = input.required<Department[]>();
  /** Alta hecha: id de la cuenta nueva. */
  readonly created = output<{ id: string; message: string }>();
  readonly closed = output<void>();

  protected readonly name = signal('');
  protected readonly email = signal('');
  protected readonly type = signal<'interno' | 'comercio'>('interno');
  protected readonly role = signal('');
  protected readonly department = signal('');
  protected readonly password = signal(generatePassword());
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  /** Datos de la cuenta recién creada, para dárselos a la persona. */
  protected readonly done = signal<{ email: string; password: string; ficha: string | null } | null>(null);

  // ---- Buzón de correo (hoja del cliente, bloque 5) ----
  /** Quien da el alta gestiona buzones y el servidor tiene el correo. */
  protected readonly canBuzon = computed(() => this.auth.hasPermission('correo.cuentas_gestionar') && this.auth.isModuleActive('correo'));
  protected readonly withBuzon = signal(true);
  /** Buzón creado con la cuenta, o el aviso de por qué no. */
  protected readonly buzon = signal<{ direccion: string | null; aviso: string | null } | null>(null);

  // ---- Ficha de empleado (RR. HH.) ----
  /** Quien da el alta puede crear fichas y el servidor tiene el módulo rrhh. */
  protected readonly canFicha = computed(() => this.auth.hasPermission('rrhh.empleados_crear') && this.auth.isModuleActive('rrhh'));
  protected readonly withFicha = signal(true);
  protected readonly fichaOn = computed(() => this.type() === 'interno' && this.canFicha() && this.withFicha());
  protected readonly dni = signal('');
  protected readonly phone = signal('');
  protected readonly street = signal('');
  protected readonly street2 = signal('');
  protected readonly zip = signal('');
  protected readonly town = signal('');
  protected readonly province = signal('');
  protected readonly job = signal('');
  protected readonly driver = signal(false);
  protected readonly licence = signal('');
  /** Campo de la ficha que el servidor ha rechazado. */
  protected readonly badField = signal<string | null>(null);
  /** Cuenta ya creada cuya ficha falló: el siguiente envío solo crea la ficha. */
  protected readonly pendingAccount = signal<{ id: string; email: string; password: string } | null>(null);
  protected readonly fichaReady = computed(
    () =>
      !this.fichaOn() ||
      (!!this.dni().trim() && !!this.phone().trim() && !!this.street().trim() && !!this.zip().trim() &&
        !!this.town().trim() && !!this.province().trim() && (!this.driver() || !!this.licence().trim())),
  );

  /** Roles de alta que tienen sentido para la clase de cuenta. */
  protected readonly roleOptions = computed(() =>
    this.roles().filter((r) => r.active && (this.type() === 'comercio' ? r.code === 'COMERCIO' : !ROLES_EXTERNOS.includes(r.code))),
  );
  protected readonly activeDepartments = computed(() => this.departments().filter((d) => d.active));
  /** Un jefe de departamento (sin permisos de administración) solo da altas en el suyo. */
  protected readonly ownDepartments = computed(() => {
    const u = this.auth.user();
    if (!u || u.isSuperAdmin || this.auth.hasPermission('ident.permisos_gestionar')) return null;
    const own = u.roleAssignments.filter((a) => a.role === 'JEFE_DEPTO' && a.department).map((a) => a.department as string);
    return own.length ? own : null;
  });
  protected readonly departmentOptions = computed(() => {
    const own = this.ownDepartments();
    return own ? this.activeDepartments().filter((d) => own.includes(d.code)) : this.activeDepartments();
  });
  protected readonly ready = computed(
    () =>
      !!this.name().trim() && !!this.email().trim() && !!this.role() && this.password().length >= 10 && this.fichaReady() && !this.busy(),
  );

  constructor() {
    scrollIntoViewOnOpen();
  }

  protected setType(v: string): void {
    this.type.set(v === 'comercio' ? 'comercio' : 'interno');
    this.role.set(this.type() === 'comercio' ? 'COMERCIO' : '');
    if (this.type() === 'comercio') this.department.set('');
  }

  protected regenerate(): void {
    this.password.set(generatePassword());
  }

  protected submit(): void {
    if (!this.ready()) return;
    const pending = this.pendingAccount();
    if (pending) {
      this.createFicha(pending);
      return;
    }
    if (tieneEspaciosEnLosExtremos(this.password())) {
      this.error.set(ta('alta_cuenta.espacios'));
      return;
    }
    if (this.fichaOn()) {
      if (!separarNombre(this.name()).apellidos) {
        this.error.set(tr('alta_ficha.nombre_completo'));
        return;
      }
      if (!this.department()) {
        this.error.set(tr('alta_ficha.departamento'));
        return;
      }
    }
    this.busy.set(true);
    this.error.set(null);
    this.badField.set(null);
    const email = this.email().trim();
    const password = this.password();
    this.api
      .createUser({
        correo: email,
        nombre_visible: this.name().trim(),
        tipo: this.type(),
        rol: this.role(),
        departamento: this.department() || null,
        contrasena_inicial: password,
        ...(this.type() === 'interno' && this.canBuzon() ? { crear_buzon: this.withBuzon() } : {}),
      })
      .subscribe({
        next: (r) => {
          this.buzon.set(r.buzon || r.aviso_buzon ? { direccion: r.buzon?.direccion ?? null, aviso: r.aviso_buzon ?? null } : null);
          this.created.emit({ id: r.id, message: `Cuenta de ${this.name().trim()} creada. Tendrá que cambiar la contraseña al entrar.` });
          if (this.fichaOn()) this.createFicha({ id: r.id, email, password });
          else {
            this.busy.set(false);
            this.done.set({ email, password, ficha: null });
          }
        },
        error: (e) => {
          this.busy.set(false);
          const err = toApiError(e);
          this.error.set(err.detail || err.title);
        },
      });
  }

  /** Crea la ficha de RR. HH. enlazada a la cuenta recién creada. */
  private createFicha(account: { id: string; email: string; password: string }): void {
    this.busy.set(true);
    this.error.set(null);
    this.badField.set(null);
    const base = rellenarDesdeCuenta(
      {
        nombre: '', apellidos: '', documento_identidad: this.dni(), email_corporativo: '', telefono: this.phone(),
        direccion: { linea1: this.street(), linea2: this.street2(), codigo_postal: this.zip(), localidad: this.town(), provincia: this.province(), pais: 'ES' },
        departamento: this.department(), sector: '', puesto: this.job(), es_repartidor: this.driver(),
        permiso_conducir: this.licence(), usuario_id: '',
      },
      { id: account.id, nombre: this.name(), correo: account.email, departamento: this.department() || null },
    );
    this.rrhh.crear(base).subscribe({
      next: (r) => {
        this.busy.set(false);
        this.pendingAccount.set(null);
        this.done.set({ email: account.email, password: account.password, ficha: r.codigo });
        this.created.emit({ id: account.id, message: `Cuenta y ficha ${r.codigo} de ${this.name().trim()} creadas. Tendrá que cambiar la contraseña al entrar.` });
      },
      error: (e) => {
        this.busy.set(false);
        this.pendingAccount.set(account);
        const { campo, texto } = errorRrhh(e);
        this.badField.set(campo);
        this.error.set(`${tr('alta_ficha.cuenta_sin_ficha')} ${texto} ${tr('alta_ficha.reintentar')}`);
      },
    });
  }

  /** Sin crear la ficha: la cuenta ya existe; la ficha se puede crear luego desde Plantilla. */
  protected skipFicha(): void {
    const pending = this.pendingAccount();
    if (!pending) return;
    this.pendingAccount.set(null);
    this.error.set(null);
    this.badField.set(null);
    this.done.set({ email: pending.email, password: pending.password, ficha: null });
  }

  protected bad(campo: string): boolean {
    return this.badField() === campo;
  }

  /** Deja el formulario listo para otra alta. */
  protected another(): void {
    this.done.set(null);
    this.buzon.set(null);
    this.pendingAccount.set(null);
    this.name.set('');
    this.email.set('');
    for (const campo of [this.dni, this.phone, this.street, this.street2, this.zip, this.town, this.province, this.job, this.licence]) campo.set('');
    this.driver.set(false);
    this.role.set(this.type() === 'comercio' ? 'COMERCIO' : '');
    this.password.set(generatePassword());
  }
}

