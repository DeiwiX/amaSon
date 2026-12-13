import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from '@angular/core';
import { toSignal } from '@angular/core/rxjs-interop';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { APP_MODULES, visibleModules } from '../../core/auth/app-modules';
import { roleLabel } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { MailApi } from '../mail/data/mail.api';
import { PackageService } from '../package/package.service';

/**
 * «Mi panel»: lo primero que ve cada usuario tras entrar. Una tarjeta por opción a la que tiene
 * permiso. El backend aún no tiene un resumen con cifras (GET /me/dashboard era una propuesta),
 * así que cada tarjeta dice si su módulo ya está activo en el servidor (GET /api/v1/modulos).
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
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly route = inject(ActivatedRoute);

  /** Opciones que ya existen en el servidor (las demás no se cuentan ni se enseñan). */
  protected readonly total = computed(() => {
    const active = this.auth.activeModules();
    return APP_MODULES.filter((m) => active === null || active.includes(m.backendModule)).length;
  });
  protected readonly today = new Date().toLocaleDateString('es-ES', { weekday: 'long', day: 'numeric', month: 'long' });
  protected readonly unread = signal<number | null>(null);
  protected readonly fragment = toSignal(this.route.fragment, { initialValue: null });
  protected readonly firstName = computed(() => (this.auth.user()?.fullName ?? '').split(' ')[0]);
  protected readonly roleNames = computed(() =>
    this.auth.user()?.isSuperAdmin ? ['Superadministrador'] : (this.auth.user()?.roleAssignments ?? []).map(roleLabel),
  );
  protected readonly modules = computed(() =>
    // Solo los módulos que el servidor tiene activos; el resto no se enseña hasta que exista.
    visibleModules(this.auth.user(), this.auth.activeModules()).map((m) => ({ ...m, active: true, hint: 'Disponible' })),
  );
  /** Porcentaje de opciones del ERP a las que tiene acceso (anillo del panel). */
  protected readonly share = computed(() => Math.round((this.modules().length / Math.max(1, this.total())) * 100));

  constructor() {
    if (this.auth.canUseMail()) {
      inject(MailApi).unreadCount().subscribe({ next: (c) => this.unread.set(c.total), error: () => this.unread.set(null) });
    }
    effect(() => {
      const id = this.fragment();
      if (id) queueMicrotask(() => document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'center' }));
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
