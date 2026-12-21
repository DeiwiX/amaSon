import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal, untracked } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Observable } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { AdminUser, IdentApi } from '../../core/auth/app-modules';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { scrollIntoViewOnOpen } from '../../shared/scroll-into-view';
import { generatePassword } from './password';
import { EmpleadoListado, RrhhApi } from '../rrhh/rrhh.api';
import { tr } from '../rrhh/rrhh.textos';

/**
 * Gestión de una cuenta (RF-04, RF-14, §8.1 reglas 7, 8, 12 y 17):
 * - ident.usuarios_modificar: cambiar el nombre o el correo con el que entra.
 * - ident.contrasenas_restablecer: fijar una contraseña nueva, que tendrá que cambiar al entrar (PI-69).
 * - ident.usuarios_dar_baja: dar de baja (cierra sus sesiones al instante) o reactivar.
 * - ident.usuarios_eliminar: eliminar definitivamente una cuenta ya de baja (P-08).
 * Sin doble confirmación en lo que se puede deshacer (P-22); eliminar sí pide confirmarlo porque no
 * tiene vuelta atrás. Quién puede qué sobre quién lo decide el servidor.
 * - correo.cuentas_gestionar: crear el buzón de correo de un empleado que aún no lo tiene (hoja del
 *   cliente, bloque 5; antes solo se creaba la primera vez que lo abría, RF-95).
 * - rrhh.empleados_ver: ver si la cuenta de un empleado tiene ficha de RR. HH. y abrirla en Plantilla
 *   para editarla; con rrhh.empleados_crear, crearla con los datos de la cuenta ya puestos (RF-04).
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-user-account',
  imports: [Icon, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './user-account.html',
  styleUrls: ['../../shared/controles.css', './admin-panel.css'],
})
export class UserAccount {
  private readonly api = inject(IdentApi);
  private readonly auth = inject(AuthService);
  private readonly rrhh = inject(RrhhApi);

  protected readonly tr = tr;
  readonly user = input.required<AdminUser>();
  readonly changed = output<string>();
  /** La cuenta ya no existe (eliminada). */
  readonly removed = output<string>();
  readonly closed = output<void>();

  protected readonly canModify = computed(() => this.auth.hasPermission('ident.usuarios_modificar'));
  protected readonly canReset = computed(() => this.auth.hasPermission('ident.contrasenas_restablecer'));
  protected readonly canDeactivate = computed(() => this.auth.hasPermission('ident.usuarios_dar_baja'));
  protected readonly canDelete = computed(() => this.auth.hasPermission('ident.usuarios_eliminar'));
  /** Crear el buzón: cuentas de empleado activas, quien gestiona buzones y con el correo activo. */
  protected readonly canMailbox = computed(
    () => this.user().type === 'interno' && this.user().status !== 'baja' && this.auth.hasPermission('correo.cuentas_gestionar') && this.auth.isModuleActive('correo'),
  );
  /** Dirección del buzón recién creado (o que ya tenía), para enseñarla. */
  protected readonly mailbox = signal<string | null>(null);
  /** Solo cambia al abrir otra cuenta, no al recargar la lista. */
  private readonly userId = computed(() => this.user().id);
  protected readonly isSelf = computed(() => this.auth.user()?.id === this.user().id);

  /** Ficha de RR. HH. de la cuenta: solo para empleados y para quien puede ver fichas. */
  protected readonly canSeeFicha = computed(
    () => this.user().type === 'interno' && this.auth.hasPermission('rrhh.empleados_ver') && this.auth.isModuleActive('rrhh'),
  );
  protected readonly canCreateFicha = computed(() => this.auth.hasPermission('rrhh.empleados_crear'));
  /** undefined: cargando; null: sin ficha. */
  protected readonly ficha = signal<EmpleadoListado | null | undefined>(undefined);

  protected readonly name = signal('');
  protected readonly email = signal('');
  protected readonly newPassword = signal<string | null>(null);
  protected readonly confirmDelete = signal(false);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly dirty = computed(
    () => this.name().trim() !== this.user().fullName || this.email().trim().toLowerCase() !== this.user().email.toLowerCase(),
  );

  constructor() {
    scrollIntoViewOnOpen();
    // Al cambiar de cuenta (o al recargar la lista) el formulario vuelve a sus datos.
    effect(() => {
      const u = this.user();
      untracked(() => {
        this.name.set(u.fullName);
        this.email.set(u.email);
        this.confirmDelete.set(false);
      });
    });
    effect(() => {
      this.userId();
      untracked(() => {
        this.newPassword.set(null);
        this.mailbox.set(null);
        this.error.set(null);
        this.loadFicha();
      });
    });
  }

  private loadFicha(): void {
    this.ficha.set(undefined);
    if (!this.canSeeFicha()) return;
    const id = this.user().id;
    this.rrhh.empleados({ usuario_id: id, tam: 1 }).subscribe({
      next: (p) => {
        if (this.user().id === id) this.ficha.set(p.datos[0] ?? null);
      },
      error: () => this.ficha.set(null),
    });
  }

  protected save(): void {
    if (!this.dirty() || this.busy()) return;
    const u = this.user();
    const body: { nombre_visible?: string; correo?: string } = {};
    if (this.name().trim() !== u.fullName) body.nombre_visible = this.name().trim();
    if (this.email().trim().toLowerCase() !== u.email.toLowerCase()) body.correo = this.email().trim();
    this.run(this.api.updateUser(u.id, body), () => this.changed.emit('Datos de la cuenta guardados.'));
  }

  protected resetPassword(): void {
    if (this.busy()) return;
    const clave = generatePassword();
    this.run(this.api.resetPassword(this.user().id, clave), () => {
      this.newPassword.set(clave);
      this.changed.emit(`Contraseña restablecida. ${this.user().fullName} tendrá que cambiarla al entrar.`);
    });
  }

  protected createMailbox(): void {
    if (this.busy()) return;
    this.busy.set(true);
    this.error.set(null);
    this.api.createMailbox(this.user().id).subscribe({
      next: (b) => {
        this.busy.set(false);
        this.mailbox.set(b.direccion);
        this.changed.emit(`Buzón de correo ${b.direccion} creado.`);
      },
      error: (e) => {
        this.busy.set(false);
        const err = toApiError(e);
        // 409: ya lo tenía; se enseña su dirección como hecho, no como error.
        const ya = err.status === 409 ? /ya tiene su buzón: (\S+)/.exec(err.detail ?? '') : null;
        if (ya) this.mailbox.set(ya[1]);
        else this.error.set(err.detail || err.title);
      },
    });
  }

  protected deactivate(): void {
    if (this.busy()) return;
    this.run(this.api.deactivateUser(this.user().id), () =>
      this.changed.emit(`${this.user().fullName} queda de baja: ya no puede entrar y sus sesiones se han cerrado.`),
    );
  }

  protected reactivate(): void {
    if (this.busy()) return;
    this.run(this.api.reactivateUser(this.user().id), () => this.changed.emit(`${this.user().fullName} vuelve a estar activo.`));
  }

  protected delete(): void {
    if (this.busy()) return;
    if (!this.confirmDelete()) {
      this.confirmDelete.set(true);
      return;
    }
    const name = this.user().fullName;
    this.run(this.api.deleteUser(this.user().id), () => this.removed.emit(`La cuenta de ${name} se ha eliminado definitivamente.`));
  }

  private run(op: Observable<unknown>, ok: () => void): void {
    this.busy.set(true);
    this.error.set(null);
    op.subscribe({
      next: () => {
        this.busy.set(false);
        ok();
      },
      error: (e) => {
        this.busy.set(false);
        this.confirmDelete.set(false);
        const err = toApiError(e);
        this.error.set(err.detail || err.title);
      },
    });
  }
}

