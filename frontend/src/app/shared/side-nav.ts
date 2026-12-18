import { afterNextRender, ChangeDetectionStrategy, Component, computed, effect, ElementRef, inject, input, output, signal, viewChild } from '@angular/core';
import { IsActiveMatchOptions, RouterLink, RouterLinkActive } from '@angular/router';
import { GROUP_TITLES, availableModules, visibleModules } from '../core/auth/app-modules';
import { roleLabel } from '../core/auth/auth.models';
import { AuthService } from '../core/auth/auth.service';
import { UnreadService } from '../features/mail/data/unread.service';
import { Icon } from './icon';
import { Logo } from './logo';

/**
 * Posición del desplazamiento del menú. Cada pantalla pinta su propio menú lateral, así que al cambiar
 * de pantalla se crea de nuevo: se guarda aquí para que no vuelva arriba al pinchar una opción.
 */
let desplazamientoGuardado = 0;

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
  protected readonly mail = inject(UnreadService);
  /** Si la página no lo indica, el contador sale de la consulta periódica (HU-08). */
  readonly unread = input<number | null>(null);
  readonly bump = input(false);
  readonly logout = output<void>();
  protected readonly unreadShown = computed(() => this.unread() ?? this.mail.count() ?? 0);
  /** «Salto» del contador cuando llegan mensajes nuevos. */
  protected readonly bumped = signal(false);
  protected readonly bumpShown = computed(() => this.bump() || this.bumped());

  private readonly menu = viewChild<ElementRef<HTMLElement>>('menu');

  constructor() {
    afterNextRender(() => {
      const el = this.menu()?.nativeElement;
      if (el) el.scrollTop = desplazamientoGuardado;
    });
    let last: number | null = null;
    effect(() => {
      const n = this.unreadShown();
      if (last !== null && n > last) {
        this.bumped.set(true);
        setTimeout(() => this.bumped.set(false), 500);
      }
      last = n;
    });
  }
  protected guardarDesplazamiento(e: Event): void {
    desplazamientoGuardado = (e.target as HTMLElement).scrollTop;
  }

  /** Varias opciones van a /panel#modulo: el fragmento también cuenta para marcar la actual. */
  protected readonly exactWithFragment: IsActiveMatchOptions = { paths: 'exact', queryParams: 'exact', fragment: 'exact', matrixParams: 'ignored' };

  protected readonly groups = computed(() => {
    const mods = visibleModules(this.auth.user(), this.auth.activeModules(), this.auth.simulatedModules());
    return (Object.keys(GROUP_TITLES) as (keyof typeof GROUP_TITLES)[])
      .map((id) => ({ id, title: GROUP_TITLES[id], items: mods.filter((m) => m.group === id) }))
      .filter((g) => g.items.length);
  });
  /** Opciones de módulos ya activos que su rol no tiene concedidas. */
  protected readonly hidden = computed(() => {
    const active = this.auth.activeModules();
    const simulated = this.auth.simulatedModules();
    return availableModules(active, simulated).length - visibleModules(this.auth.user(), active, simulated).length;
  });
  protected readonly roleNames = computed(() => (this.auth.user()?.roleAssignments ?? []).map(roleLabel));
  protected readonly roleText = computed(() => this.roleNames().join(', '));
  /** Iniciales del rol principal, para la insignia del pie. */
  protected readonly badge = computed(() => (this.auth.user()?.isSuperAdmin ? 'SA' : (this.auth.user()?.roles[0] ?? '?').slice(0, 2)));
}
