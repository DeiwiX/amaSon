import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from '@angular/core';
import { toSignal } from '@angular/core/rxjs-interop';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { APP_MODULES, Dashboard, DashboardApi } from '../../core/auth/app-modules';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { MailApi } from '../mail/data/mail.api';
import { PackageService } from '../package/package.service';

/**
 * «Mi panel»: lo primero que ve cada trabajador tras entrar. Muestra una tarjeta por
 * módulo al que tiene acceso, con datos reales de la BD (GET /me/dashboard).
 */
@Component({
  selector: 'app-panel-page',
  imports: [Icon, SideNav, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './panel.page.html',
  styleUrl: './panel.page.css',
})
export class PanelPage {
  protected readonly auth = inject(AuthService);
  protected readonly viewport = inject(Viewport);
  private readonly api = inject(DashboardApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly route = inject(ActivatedRoute);

  protected readonly total = APP_MODULES.length;
  protected readonly today = new Date().toLocaleDateString('es-ES', { weekday: 'long', day: 'numeric', month: 'long' });
  protected readonly data = signal<Dashboard | null>(null);
  protected readonly error = signal<string | null>(null);
  protected readonly unread = signal<number | null>(null);
  protected readonly fragment = toSignal(this.route.fragment, { initialValue: null });
  protected readonly firstName = computed(() => (this.auth.user()?.fullName ?? '').split(' ')[0]);
  protected readonly visibleCount = computed(() => {
    const perms = new Set(this.auth.user()?.permissions ?? []);
    return APP_MODULES.filter((m) => perms.has(m.permission)).length;
  });
  protected readonly skeleton = computed(() => Array.from({ length: Math.max(1, this.visibleCount()) }));

  constructor() {
    this.api.dashboard().subscribe({
      next: (d) => this.data.set(d),
      error: (e) => this.error.set(toApiError(e).title),
    });
    if (this.auth.hasPermission('correo.consultar')) {
      inject(MailApi).unreadCount().subscribe({ next: (c) => this.unread.set(c.total), error: () => this.unread.set(0) });
    }
    effect(() => {
      const id = this.fragment();
      if (id && this.data()) queueMicrotask(() => document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'center' }));
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}

