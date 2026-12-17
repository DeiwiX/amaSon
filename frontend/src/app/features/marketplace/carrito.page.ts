import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { RouterLink } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { formatImporte } from '../pedidos/pedidos.api';
import { CarritoService } from './carrito.service';
import { conIva } from './disponibilidad';
import { MarketplaceBarra } from './marketplace-barra';
import { tm } from './marketplace.textos';

/**
 * Carrito del Marketplace (RF-142), público. Para confirmar hay que iniciar sesión como cliente:
 * /marketplace/confirmar lo pide y vuelve aquí después (authGuard con returnUrl).
 */
@Component({
  selector: 'app-carrito-page',
  imports: [RouterLink, Icon, MarketplaceBarra],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './carrito.page.html',
  styleUrl: './marketplace.css',
})
export class CarritoPage {
  protected readonly carrito = inject(CarritoService);
  protected readonly auth = inject(AuthService);
  protected readonly t = tm;
  protected readonly unidad = (centimos: number, moneda: string) => formatImporte({ centimos, moneda });
  protected readonly conIva = conIva;
  protected readonly total = computed(() => formatImporte({ centimos: this.carrito.totalCentimos(), moneda: 'EUR' }));
}
