import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { catchError, forkJoin, map, of, switchMap } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { AdminRole, AdminUser, CatalogPermission, Department, IdentApi } from '../../core/auth/app-modules';
import { roleLabel } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { RolePermissions } from './role-permissions';
import { NewUser } from './new-user';
import { UserAccount } from './user-account';
import { UserRoles } from './user-roles';

type RoleRow = AdminRole & { permissions: number | null };

/**
 * Usuarios y roles del backend real (RF-14, §8.1): GET /api/v1/ident/usuarios (ident.usuarios_ver)
 * y GET /api/v1/ident/roles con sus permisos (ident.permisos_ver). Si falta el segundo permiso,
 * se ven las cuentas sin la tabla de roles.
 *
 * Gestión, según los permisos de quien entra (la interfaz solo oculta; el servidor decide, RNF-05):
 * - ident.roles_asignar: asignar y retirar roles a una cuenta (UserRoles).
 * - ident.permisos_gestionar: conceder y retirar permisos a un rol (RolePermissions).
 * - ident.roles_gestionar: crear roles, renombrarlos y darlos de baja o reactivarlos.
 * - ident.usuarios_crear: dar de alta cuentas de empleado o de comercio con su rol inicial (NewUser).
 * - ident.usuarios_modificar, contrasenas_restablecer, usuarios_dar_baja y usuarios_eliminar:
 *   datos, contraseña, baja/reactivación y eliminación de una cuenta (UserAccount; RF-04, PI-69, P-08).
 * Los cambios valen al instante (P-21): si tocan a quien está dentro, se vuelve a leer su sesión
 * para que el menú cambie sin cerrar sesión.
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-users-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, UserRoles, RolePermissions, NewUser, UserAccount],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './users.page.html',
  styleUrls: ['../../shared/controles.css', './users.page.css'],
})
export class UsersPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(IdentApi);

  protected readonly users = signal<AdminUser[]>([]);
  protected readonly total = signal(0);
  protected readonly roles = signal<RoleRow[]>([]);
  protected readonly error = signal<string | null>(null);
  protected readonly filter = signal('');
  protected readonly canSeeRoles = computed(() => this.auth.hasPermission('ident.permisos_ver'));
  protected readonly canAssign = computed(() => this.auth.hasPermission('ident.roles_asignar'));
  /** Enlace «Actividad» de cada empleado a su auditoría (RF-106). */
  protected readonly canAudit = computed(() => this.auth.hasPermission('ident.auditoria_ver'));
  protected readonly canGrant = computed(() => this.auth.hasPermission('ident.permisos_gestionar'));
  protected readonly canManageRoles = computed(() => this.auth.hasPermission('ident.roles_gestionar'));
  protected readonly canCreateUser = computed(() => this.auth.hasPermission('ident.usuarios_crear'));
  protected readonly canManageAccount = computed(() =>
    ['ident.usuarios_modificar', 'ident.contrasenas_restablecer', 'ident.usuarios_dar_baja', 'ident.usuarios_eliminar'].some((p) => this.auth.hasPermission(p)),
  );
  protected readonly hasActions = computed(() => this.canAssign() || this.canManageAccount() || this.canAudit());
  protected readonly newUserOpen = signal(false);
  protected readonly accountUserId = signal<string | null>(null);
  protected readonly accountUser = computed(() => this.users().find((u) => u.id === this.accountUserId()) ?? null);
  protected readonly catalog = signal<CatalogPermission[]>([]);
  protected readonly departments = signal<Department[]>([]);
  protected readonly notice = signal<string | null>(null);
  /** Cuenta y rol que se están editando. */
  protected readonly editingUserId = signal<string | null>(null);
  protected readonly editingRoleCode = signal<string | null>(null);
  protected readonly editingUser = computed(() => this.users().find((u) => u.id === this.editingUserId()) ?? null);
  protected readonly editingRole = computed(() => this.roles().find((r) => r.code === this.editingRoleCode()) ?? null);
  /** Formulario de rol nuevo. */
  protected readonly newRoleOpen = signal(false);
  protected readonly newCode = signal('');
  protected readonly newName = signal('');
  protected readonly newDescription = signal('');
  protected readonly newRoleError = signal<string | null>(null);
  protected readonly maxPerms = computed(() => Math.max(1, ...this.roles().map((r) => r.permissions ?? 0)));
  protected readonly filtered = computed(() => {
    const f = this.filter().trim().toLowerCase();
    if (!f) return this.users();
    return this.users().filter((u) => `${u.fullName} ${u.email} ${u.roles.map((r) => this.label(r)).join(' ')}`.toLowerCase().includes(f));
  });

  constructor() {
    this.loadUsers();
    if (this.canSeeRoles()) {
      this.loadRoles();
      this.api.permissionCatalog().subscribe({ next: (c) => this.catalog.set(c), error: () => this.catalog.set([]) });
      this.api.departments().subscribe({ next: (d) => this.departments.set(d), error: () => this.departments.set([]) });
    }
  }

  protected editUser(id: string): void {
    this.editingRoleCode.set(null);
    this.accountUserId.set(null);
    this.newUserOpen.set(false);
    this.editingUserId.set(this.editingUserId() === id ? null : id);
  }

  protected editAccount(id: string): void {
    this.editingRoleCode.set(null);
    this.editingUserId.set(null);
    this.newUserOpen.set(false);
    this.accountUserId.set(this.accountUserId() === id ? null : id);
  }

  protected openNewUser(): void {
    this.editingUserId.set(null);
    this.editingRoleCode.set(null);
    this.accountUserId.set(null);
    this.newUserOpen.set(!this.newUserOpen());
  }

  protected afterRemove(message: string): void {
    this.accountUserId.set(null);
    this.afterChange(message);
  }

  protected editRole(code: string): void {
    this.editingUserId.set(null);
    this.accountUserId.set(null);
    this.newUserOpen.set(false);
    this.editingRoleCode.set(this.editingRoleCode() === code ? null : code);
  }

  /** Tras un cambio: vuelve a pedir los datos y, si afecta a quien está dentro, su sesión. */
  protected afterChange(message: string): void {
    this.notice.set(message);
    this.loadUsers();
    if (this.canSeeRoles()) this.loadRoles();
    this.auth.me().subscribe({ error: () => undefined });
  }

  protected createRole(): void {
    const codigo = this.newCode().trim().toUpperCase();
    if (!codigo || !this.newName().trim()) return;
    this.newRoleError.set(null);
    this.api.createRole({ codigo, nombre: this.newName().trim(), descripcion: this.newDescription().trim() || null }).subscribe({
      next: () => {
        this.newRoleOpen.set(false);
        this.newCode.set('');
        this.newName.set('');
        this.newDescription.set('');
        this.afterChange('Rol creado, sin permisos. Concédele los que necesite.');
        this.editingRoleCode.set(codigo);
      },
      error: (e) => {
        const err = toApiError(e);
        this.newRoleError.set(err.detail || err.title);
      },
    });
  }

  private loadUsers(): void {
    this.api.users().subscribe({
      next: (p) => {
        this.users.set(p.datos);
        this.total.set(p.total);
      },
      error: (e) => this.error.set(toApiError(e).title),
    });
  }

  private loadRoles(): void {
    this.api
      .roles()
      .pipe(
        switchMap((roles) =>
          roles.length
            ? forkJoin(roles.map((r) => this.api.rolePermissions(r.code).pipe(map((p) => p.length), catchError(() => of(null)))))
                .pipe(map((counts) => roles.map((r, i) => ({ ...r, permissions: counts[i] }))))
            : of([]),
        ),
      )
      .subscribe({ next: (r) => this.roles.set(r), error: (e) => this.error.set(toApiError(e).title) });
  }

  protected label(r: { role: string; department: string | null }): string {
    return roleLabel(r);
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
