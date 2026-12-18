import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { Logo } from '../../shared/logo';
import { CarritoService } from './carrito.service';
import { tm } from './marketplace.textos';

/** Barra superior de las pantallas del comprador: escaparate, carrito, mis pedidos, seguimiento y, con sesión, vuelta al panel. */
@Component({
  selector: 'app-marketplace-barra',
  imports: [RouterLink, Icon, Logo],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <nav class="barra" aria-label="Marketplace">
      <a class="marca" routerLink="/marketplace"><app-logo [size]="30" /><span>amaSón</span><small>{{ t('escaparate.titulo') }}</small></a>
      <span class="hueco"></span>
      @if (auth.isAuthenticated()) {
        <a class="enlace" routerLink="/panel"><app-icon name="dashboard" [size]="18" /><span class="txt">{{ t('escaparate.panel') }}</span></a>
      }
      <a class="enlace" routerLink="/paquete"><app-icon name="truck" [size]="18" /><span class="txt">{{ t('escaparate.seguir') }}</span></a>
      @if (auth.hasPermission('pedidos.mis_pedidos_ver') || auth.hasPermission('marketplace.comprar')) {
        <a class="enlace" routerLink="/pedidos"><app-icon name="bag" [size]="18" /><span class="txt">{{ t('escaparate.mis_pedidos') }}</span></a>
      } @else if (!auth.isAuthenticated()) {
        <a class="enlace" routerLink="/alta-cliente"><app-icon name="pen" [size]="18" /><span class="txt">{{ t('escaparate.alta') }}</span></a>
        <a class="enlace" routerLink="/login" [queryParams]="{ returnUrl: '/marketplace' }"><app-icon name="user" [size]="18" /><span class="txt">{{ t('escaparate.entrar') }}</span></a>
      }
      @if (auth.user(); as u) {
        <span class="quien" [title]="u.email">{{ u.fullName }}</span>
        <button type="button" class="enlace" (click)="salir()"><app-icon name="logout" [size]="18" /><span class="txt">{{ t('escaparate.salir') }}</span></button>
      }
      <a class="carrito" routerLink="/marketplace/carrito" [attr.aria-label]="t('escaparate.carrito') + ': ' + carrito.unidades()">
        <app-icon name="cart" [size]="18" /><span class="txt">{{ t('escaparate.carrito') }}</span>
        @if (carrito.unidades()) { <span class="cuenta">{{ carrito.unidades() }}</span> }
      </a>
    </nav>
  `,
  styles: `
    .barra { display: flex; align-items: center; gap: 8px; padding: calc(12px + env(safe-area-inset-top)) calc(32px + env(safe-area-inset-right)) 12px calc(32px + env(safe-area-inset-left)); background: var(--grad-navy); color: #fff; box-shadow: var(--sh-navy); }
    .marca { display: flex; align-items: center; gap: 10px; color: #fff; text-decoration: none; font-weight: 800; font-size: 18px; }
    .marca small { font-weight: 600; font-size: 12px; color: var(--on-navy); letter-spacing: 0.06em; text-transform: uppercase; }
    .hueco { flex: 1 1 auto; }
    .enlace, .carrito { display: inline-flex; align-items: center; gap: 6px; height: 36px; padding: 0 12px; border-radius: 10px; color: var(--on-navy); text-decoration: none; font-weight: 600; font-size: 13px; }
    .quien { color: var(--on-navy); font-size: 13px; font-weight: 600; padding: 0 4px; max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    button.enlace { border: 0; background: transparent; cursor: pointer; font: inherit; font-weight: 600; font-size: 13px; }
    .enlace:hover { color: #fff; background: rgba(255, 255, 255, 0.08); }
    .carrito { background: var(--grad-orange); color: #fff; box-shadow: var(--sh-orange); }
    .cuenta { min-width: 20px; height: 20px; padding: 0 6px; border-radius: 999px; background: #fff; color: var(--orange-ink); font-size: 12px; font-weight: 800; display: inline-flex; align-items: center; justify-content: center; }
    @media (max-width: 720px) { .barra { padding: calc(10px + env(safe-area-inset-top)) calc(14px + env(safe-area-inset-right)) 10px calc(14px + env(safe-area-inset-left)); } .txt, .marca small, .quien { display: none; } }
  `,
})
export class MarketplaceBarra {
  protected readonly auth = inject(AuthService);
  protected readonly carrito = inject(CarritoService);
  private readonly router = inject(Router);
  protected readonly t = tm;

  protected salir(): void {
    this.auth.logout().subscribe(() => this.router.navigateByUrl('/marketplace'));
  }
}
