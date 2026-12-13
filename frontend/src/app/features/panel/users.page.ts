import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { forkJoin } from 'rxjs';
import { AdminRole, AdminUser, DashboardApi } from '../../core/auth/app-modules';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';

/** Usuarios y roles leídos de la BD (usuario, usuario_rol, rol, rol_permiso). Exige usuario.consultar. */
@Component({
  selector: 'app-users-page',
  imports: [Icon, SideNav, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './users.page.html',
  styleUrl: './users.page.css',
})
export class UsersPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly users = signal<AdminUser[]>([]);
  protected readonly roles = signal<AdminRole[]>([]);
  protected readonly error = signal<string | null>(null);
  protected readonly filter = signal('');
  protected readonly maxPerms = computed(() => Math.max(1, ...this.roles().map((r) => r.permissions.length)));
  protected readonly filtered = computed(() => {
    const f = this.filter().trim().toLowerCase();
    if (!f) return this.users();
    return this.users().filter((u) => `${u.fullName} ${u.email} ${u.department ?? ''} ${u.roles.join(' ')}`.toLowerCase().includes(f));
  });

  constructor() {
    const api = inject(DashboardApi);
    forkJoin([api.users(), api.roles()]).subscribe({
      next: ([u, r]) => {
        this.users.set(u);
        this.roles.set(r);
      },
      error: (e) => this.error.set(toApiError(e).title),
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
