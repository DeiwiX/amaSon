import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { catchError, forkJoin, map, of, switchMap } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { AdminRole, AdminUser, IdentApi } from '../../core/auth/app-modules';
import { roleLabel } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';

type RoleRow = AdminRole & { permissions: number | null };

/**
 * Usuarios y roles del backend real: GET /api/v1/ident/usuarios (ident.usuarios_ver) y
 * GET /api/v1/ident/roles con sus permisos (ident.permisos_ver). Si falta el segundo permiso,
 * se ven las cuentas sin la tabla de roles.
 */
@Component({
  selector: 'app-users-page',
  imports: [Icon, SideNav, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './users.page.html',
  styleUrl: './users.page.css',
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
  protected readonly canSeeRoles = this.auth.hasPermission('ident.permisos_ver');
  protected readonly maxPerms = computed(() => Math.max(1, ...this.roles().map((r) => r.permissions ?? 0)));
  protected readonly filtered = computed(() => {
    const f = this.filter().trim().toLowerCase();
    if (!f) return this.users();
    return this.users().filter((u) => `${u.fullName} ${u.email} ${u.roles.map((r) => this.label(r)).join(' ')}`.toLowerCase().includes(f));
  });

  constructor() {
    this.api.users().subscribe({
      next: (p) => {
        this.users.set(p.datos);
        this.total.set(p.total);
      },
      error: (e) => this.error.set(toApiError(e).title),
    });
    if (this.canSeeRoles) {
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
