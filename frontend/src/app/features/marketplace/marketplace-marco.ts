import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { Router } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { MarketplaceBarra } from './marketplace-barra';

/**
 * Marco de las pantallas del comprador (escaparate, artículo, carrito y confirmar) [PROPUESTA · RF-142].
 * Con sesión y en escritorio enseña el menú lateral, como el resto de la aplicación, para no perderlo al
 * entrar en el Marketplace (RNF-01); sin sesión o en el móvil, solo la barra del Marketplace.
 */
@Component({
  selector: 'app-marketplace-marco',
  imports: [SideNav, MarketplaceBarra],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (conMenu()) { <app-side-nav (logout)="salir()" /> }
    <div class="contenido">
      <app-marketplace-barra [conMenu]="conMenu()" />
      <ng-content />
    </div>
  `,
  styles: `
    :host { display: flex; min-height: 100vh; }
    .contenido { flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column; }
  `,
})
export class MarketplaceMarco {
  private readonly auth = inject(AuthService);
  private readonly viewport = inject(Viewport);
  private readonly router = inject(Router);

  protected readonly conMenu = computed(() => this.auth.isAuthenticated() && !this.viewport.mobile());

  protected salir(): void {
    this.auth.logout().subscribe(() => this.router.navigateByUrl('/marketplace'));
  }
}
