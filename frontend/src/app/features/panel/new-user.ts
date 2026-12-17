import { ChangeDetectionStrategy, Component, computed, inject, input, output, signal } from '@angular/core';
import { toApiError } from '../../core/api/api-error';
import { AdminRole, Department, IdentApi } from '../../core/auth/app-modules';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { scrollIntoViewOnOpen } from '../../shared/scroll-into-view';
import { generatePassword } from './password';
import { ta, tieneEspaciosEnLosExtremos } from '../auth/acceso.textos';

/** Roles de las cuentas externas: no son de empleado. */
const ROLES_EXTERNOS = ['CLIENTE', 'COMERCIO'];

/**
 * Alta de una cuenta de empleado o de comercio colaborador con su rol inicial
 * (POST /ident/usuarios, permiso ident.usuarios_crear; RF-04, RF-14, PI-68, §8.1 regla 12).
 * Un jefe solo da altas en su departamento y con roles de empleado; administrador, jefe y
 * superadministrador los asigna administración (P-12). Lo comprueba el servidor y, si no deja,
 * se enseña su explicación. Los clientes del portal no se dan de alta aquí: se registran ellos (PI-68).
 * La contraseña inicial se genera al azar y se enseña una vez para dársela a la persona; tendrá que
 * cambiarla al entrar (PI-69). La ficha laboral (RR. HH., RF-118) aún no existe en el servidor.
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
  private readonly auth = inject(AuthService);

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
  protected readonly done = signal<{ email: string; password: string } | null>(null);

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
    () => !!this.name().trim() && !!this.email().trim() && !!this.role() && this.password().length >= 10 && !this.busy(),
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
    if (tieneEspaciosEnLosExtremos(this.password())) {
      this.error.set(ta('alta_cuenta.espacios'));
      return;
    }
    this.busy.set(true);
    this.error.set(null);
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
      })
      .subscribe({
        next: (r) => {
          this.busy.set(false);
          this.done.set({ email, password });
          this.created.emit({ id: r.id, message: `Cuenta de ${this.name().trim()} creada. Tendrá que cambiar la contraseña al entrar.` });
        },
        error: (e) => {
          this.busy.set(false);
          const err = toApiError(e);
          this.error.set(err.detail || err.title);
        },
      });
  }

  /** Deja el formulario listo para otra alta. */
  protected another(): void {
    this.done.set(null);
    this.name.set('');
    this.email.set('');
    this.role.set(this.type() === 'comercio' ? 'COMERCIO' : '');
    this.password.set(generatePassword());
  }
}

