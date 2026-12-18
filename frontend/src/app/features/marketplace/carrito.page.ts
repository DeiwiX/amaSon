import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { LoginEmergente } from '../auth/login-emergente';
import { FotoArticulo } from '../../shared/foto-articulo';
import { Icon } from '../../shared/icon';
import { formatImporte } from '../pedidos/pedidos.api';
import { CarritoService } from './carrito.service';
import { conIva } from './disponibilidad';
import { MarketplaceBarra } from './marketplace-barra';
import { tm } from './marketplace.textos';

/**
 * Carrito del Marketplace (RF-142), público. Para confirmar hay que iniciar sesión como cliente: sin
 * sesión, «Continuar con la compra» abre el inicio de sesión en una ventana emergente sobre el carrito
 * y, al entrar, lleva a /marketplace/confirmar (que sigue protegida por authGuard).
 */
@Component({
  selector: 'app-carrito-page',
  imports: [RouterLink, Icon, MarketplaceBarra, LoginEmergente, FotoArticulo],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './carrito.page.html',
  styleUrls: ['../../shared/controles.css', './marketplace.css'],
})
export class CarritoPage {
  protected readonly carrito = inject(CarritoService);
  protected readonly auth = inject(AuthService);
  protected readonly t = tm;
  protected readonly unidad = (centimos: number, moneda: string) => formatImporte({ centimos, moneda });
  protected readonly conIva = conIva;
  /** Ventana emergente de inicio de sesión abierta. */
  protected readonly loginAbierto = signal(false);
  protected readonly total = computed(() => formatImporte({ centimos: this.carrito.totalCentimos(), moneda: 'EUR' }));
}
