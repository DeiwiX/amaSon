import { ChangeDetectionStrategy, Component, computed, inject, input, output, signal } from '@angular/core';
import { Observable } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { AdminRole, AdminUser, Department, IdentApi } from '../../core/auth/app-modules';
import { roleLabel } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { esAdministracion } from '../docs/docs-permisos';
import { PrivilegiosDocs } from './privilegios-docs';

/**
 * Roles de una cuenta: asignar uno nuevo (con departamento y fecha de fin opcionales, P-19) y
 * retirar los que tiene, con efecto inmediato (RF-14, RN-17, P-21). Quién puede asignar qué rol
 * (P-12: un jefe, solo roles de empleado de su departamento) lo decide el servidor; si no deja,
 * se enseña su explicación.
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-user-roles',
  imports: [Icon, PrivilegiosDocs],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './user-roles.html',
  styleUrls: ['../../shared/controles.css', './admin-panel.css'],
})
export class UserRoles {
  private readonly api = inject(IdentApi);
  private readonly auth = inject(AuthService);
  /** Privilegios de documentos y FTP: solo la administración (hoja del cliente, bloque 3). */
  protected readonly verDocs = computed(() => esAdministracion(this.auth.user()));

  readonly user = input.required<AdminUser>();
  readonly roles = input.required<AdminRole[]>();
  readonly departments = input.required<Department[]>();
  /** Algo ha cambiado: la página vuelve a pedir las cuentas. */
  readonly changed = output<string>();
  readonly closed = output<void>();

  protected readonly role = signal('');
  protected readonly department = signal('');
  protected readonly until = signal('');
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly today = new Date().toISOString().slice(0, 10);

  /** Roles de alta que se pueden asignar (el de superadministrador solo lo da otro, P-07). */
  protected readonly assignable = computed(() => this.roles().filter((r) => r.active));
  protected readonly activeDepartments = computed(() => this.departments().filter((d) => d.active));

  protected label(r: { role: string; department: string | null }): string {
    return roleLabel(r);
  }

  protected assign(): void {
    if (!this.role() || this.busy()) return;
    this.run(
      this.api.assignRole(this.user().id, { rol: this.role(), departamento: this.department() || null, hasta: this.until() || null }),
      'Rol asignado. Tiene efecto al instante.',
      () => {
        this.role.set('');
        this.department.set('');
        this.until.set('');
      },
    );
  }

  protected remove(assignmentId: string): void {
    if (this.busy()) return;
    this.run(this.api.removeRole(this.user().id, assignmentId), 'Rol retirado. Tiene efecto al instante.');
  }

  private run(op: Observable<unknown>, ok: string, after?: () => void): void {
    this.busy.set(true);
    this.error.set(null);
    op.subscribe({
      next: () => {
        this.busy.set(false);
        after?.();
        this.changed.emit(ok);
      },
      error: (e) => {
        this.busy.set(false);
        const err = toApiError(e);
        this.error.set(err.detail || err.title);
      },
    });
  }
}
