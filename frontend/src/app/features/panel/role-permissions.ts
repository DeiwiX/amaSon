import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal } from '@angular/core';
import { Observable } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { AdminRole, CatalogPermission, Department, IdentApi, RoleGrant } from '../../core/auth/app-modules';
import { DEPARTMENT_NAMES } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { esAdministracion } from '../docs/docs-permisos';
import { PrivilegiosDocs } from './privilegios-docs';

/**
 * Permisos de un rol: los concedidos, agrupados por módulo, con el botón para retirarlos, y el
 * formulario para conceder uno nuevo (RF-14, RF-16, RN-17). También cambia el nombre y la
 * descripción de los roles creados a mano y los da de baja o los reactiva (P-20).
 * Las reglas (permisos reservados al superadministrador, sensibles fuera del acceso transversal
 * de los jefes…) las aplica el servidor; aquí solo se enseña su respuesta.
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-role-permissions',
  imports: [Icon, PrivilegiosDocs],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './role-permissions.html',
  styleUrls: ['../../shared/controles.css', './admin-panel.css'],
})
export class RolePermissions {
  private readonly api = inject(IdentApi);
  private readonly auth = inject(AuthService);
  /** Privilegios de documentos y FTP: solo la administración (hoja del cliente, bloque 3). */
  protected readonly verDocs = computed(() => esAdministracion(this.auth.user()));

  readonly role = input.required<AdminRole>();
  readonly catalog = input.required<CatalogPermission[]>();
  readonly departments = input.required<Department[]>();
  readonly canGrant = input(false);
  readonly canManage = input(false);
  /** Algo ha cambiado: la página refresca roles y, si hace falta, la sesión propia. */
  readonly changed = output<string>();
  readonly closed = output<void>();

  protected readonly grants = signal<RoleGrant[]>([]);
  protected readonly loading = signal(true);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);

  protected readonly permission = signal('');
  protected readonly scope = signal<'todos' | 'propio'>('propio');
  protected readonly department = signal('');
  protected readonly name = signal('');
  protected readonly description = signal('');

  protected readonly isSuperAdmin = computed(() => this.role().code === 'SUPERADMIN');
  protected readonly activeDepartments = computed(() => this.departments().filter((d) => d.active));

  /** Concesiones agrupadas por módulo, con la descripción del catálogo. */
  protected readonly groups = computed(() => {
    const desc = new Map(this.catalog().map((p) => [p.code, p.description]));
    const byModule = new Map<string, (RoleGrant & { description: string | null })[]>();
    for (const g of [...this.grants()].sort((a, b) => a.permission.localeCompare(b.permission))) {
      const mod = g.permission.split('.')[0];
      byModule.set(mod, [...(byModule.get(mod) ?? []), { ...g, description: desc.get(g.permission) ?? null }]);
    }
    return [...byModule.entries()].map(([module, items]) => ({ module, items }));
  });

  /** Catálogo por módulo para el desplegable, sin lo que el rol ya tiene. */
  protected readonly options = computed(() => {
    const has = new Set(this.grants().filter((g) => !g.department).map((g) => g.permission));
    const byModule = new Map<string, CatalogPermission[]>();
    for (const p of this.catalog()) {
      if (has.has(p.code)) continue;
      byModule.set(p.module, [...(byModule.get(p.module) ?? []), p]);
    }
    return [...byModule.entries()].map(([module, items]) => ({ module, items }));
  });

  constructor() {
    effect(() => {
      const r = this.role();
      this.name.set(r.name);
      this.description.set(r.description ?? '');
      this.load(r.code);
    });
  }

  protected scopeLabel(g: RoleGrant): string {
    const s = g.scope === 'todos' ? 'Todos los departamentos' : 'Su departamento';
    return g.department ? `${s} · solo en ${DEPARTMENT_NAMES[g.department] ?? g.department}` : s;
  }

  protected grant(): void {
    if (!this.permission() || this.busy()) return;
    this.run(
      this.api.grantPermission(this.role().code, { permiso: this.permission(), ambito: this.scope(), departamento: this.department() || null }),
      'Permiso concedido. Tiene efecto al instante.',
      () => {
        this.permission.set('');
        this.department.set('');
      },
    );
  }

  protected revoke(g: RoleGrant): void {
    if (this.busy()) return;
    this.run(this.api.revokePermission(this.role().code, g.id), 'Permiso retirado. Tiene efecto al instante.');
  }

  protected saveRole(): void {
    if (this.busy() || !this.name().trim()) return;
    this.run(this.api.updateRole(this.role().code, { nombre: this.name().trim(), descripcion: this.description().trim() }), 'Rol guardado.');
  }

  protected setActive(active: boolean): void {
    if (this.busy()) return;
    const code = this.role().code;
    this.run(
      active ? this.api.reactivateRole(code) : this.api.deactivateRole(code),
      active ? 'Rol reactivado con los permisos que tenía.' : 'Rol dado de baja. Se conserva y se puede reactivar.',
    );
  }

  private load(code: string): void {
    this.loading.set(true);
    this.api.roleGrants(code).subscribe({
      next: (g) => {
        this.grants.set(g);
        this.loading.set(false);
      },
      error: (e) => {
        this.loading.set(false);
        this.showError(e);
      },
    });
  }

  private run(op: Observable<unknown>, ok: string, after?: () => void): void {
    this.busy.set(true);
    this.error.set(null);
    op.subscribe({
      next: () => {
        this.busy.set(false);
        after?.();
        this.load(this.role().code);
        this.changed.emit(ok);
      },
      error: (e) => {
        this.busy.set(false);
        this.showError(e);
      },
    });
  }

  private showError(e: unknown): void {
    const err = toApiError(e);
    this.error.set(err.detail || err.title);
  }
}
