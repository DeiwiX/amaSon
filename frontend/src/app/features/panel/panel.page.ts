import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from '@angular/core';
import { toSignal } from '@angular/core/rxjs-interop';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { visibleModules } from '../../core/auth/app-modules';
import { roleLabel } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Campana } from '../../shared/campana';
import { Icon } from '../../shared/icon';
import { tp } from './panel.textos';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { UnreadService } from '../mail/data/unread.service';
import { PackageService } from '../package/package.service';

/**
 * «Mi panel»: lo primero que ve cada usuario tras entrar. Una tarjeta por opción a la que tiene
 * permiso. El backend aún no tiene un resumen con cifras (GET /me/dashboard era una propuesta),
 * así que cada tarjeta dice si su módulo ya está activo en el servidor (GET /api/v1/modulos).
 */
@Component({
  selector: 'app-panel-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, Campana],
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
  protected readonly t = tp;

  protected readonly today = new Date().toLocaleDateString('es-ES', { weekday: 'long', day: 'numeric', month: 'long' });
  protected readonly unread = inject(UnreadService).count;
  protected readonly fragment = toSignal(this.route.fragment, { initialValue: null });
  protected readonly firstName = computed(() => (this.auth.user()?.fullName ?? '').split(' ')[0]);
  protected readonly roleNames = computed(() =>
    this.auth.user()?.isSuperAdmin ? [tp('panel.superadmin')] : (this.auth.user()?.roleAssignments ?? []).map(roleLabel),
  );
  protected readonly modules = computed(() =>
    // Solo los módulos que el servidor tiene activos; el resto no se enseña hasta que exista.
    visibleModules(this.auth.user(), this.auth.activeModules()),
  );

  constructor() {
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
