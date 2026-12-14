import { ChangeDetectionStrategy, Component, computed, inject, input, output } from '@angular/core';
import { IsActiveMatchOptions, RouterLink, RouterLinkActive } from '@angular/router';
import { APP_MODULES, GROUP_TITLES, visibleModules } from '../core/auth/app-modules';
import { roleLabel } from '../core/auth/auth.models';
import { AuthService } from '../core/auth/auth.service';
import { Icon } from './icon';
import { Logo } from './logo';

/**
 * Menú lateral del ERP (escritorio). Las opciones salen de los permisos del usuario:
 * un repartidor ve pocas, un jefe de departamento bastantes y el superadministrador todas.
 */
@Component({
  selector: 'app-side-nav',
  imports: [Icon, Logo, RouterLink, RouterLinkActive],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './side-nav.html',
  styleUrl: './side-nav.css',
})
export class SideNav {
  protected readonly auth = inject(AuthService);
  readonly unread = input(0);
  readonly bump = input(false);
  readonly logout = output<void>();
  /** Varias opciones van a /panel#modulo: el fragmento también cuenta para marcar la actual. */
  protected readonly exactWithFragment: IsActiveMatchOptions = { paths: 'exact', queryParams: 'exact', fragment: 'exact', matrixParams: 'ignored' };

  protected readonly groups = computed(() => {
    const mods = visibleModules(this.auth.user(), this.auth.activeModules());
    return (Object.keys(GROUP_TITLES) as (keyof typeof GROUP_TITLES)[])
      .map((id) => ({ id, title: GROUP_TITLES[id], items: mods.filter((m) => m.group === id) }))
      .filter((g) => g.items.length);
  });
  /** Opciones de módulos ya activos que su rol no tiene concedidas. */
  protected readonly hidden = computed(() => {
    const active = this.auth.activeModules();
    const available = APP_MODULES.filter((m) => active === null || active.includes(m.backendModule)).length;
    return available - visibleModules(this.auth.user(), active).length;
  });
  protected readonly roleNames = computed(() => (this.auth.user()?.roleAssignments ?? []).map(roleLabel));
  protected readonly roleText = computed(() => this.roleNames().join(', '));
  /** Iniciales del rol principal, para la insignia del pie. */
  protected readonly badge = computed(() => (this.auth.user()?.isSuperAdmin ? 'SA' : (this.auth.user()?.roles[0] ?? '?').slice(0, 2)));
}
