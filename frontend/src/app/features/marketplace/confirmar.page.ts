import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { Icon } from '../../shared/icon';
import { PuntoDisponible } from '../puntos/puntos.api';
import { SelectorPunto } from '../puntos/selector-punto';
import { PackageService } from '../package/package.service';
import { formatImporte } from '../pedidos/pedidos.api';
import { CarritoService } from './carrito.service';
import { conIva } from './disponibilidad';
import { MarketplaceBarra } from './marketplace-barra';
import { CompraConfirmada, MarketplaceApi } from './marketplace.api';
import { tm } from './marketplace.textos';

/**
 * Confirmar la compra (RF-142, RF-143; marketplace.comprar). Al confirmar, el servidor crea en la misma
 * operación el pedido comercial (canal «marketplace») y la orden de envío de Logística, y devuelve sus
 * números. Pago ficticio, sin pasarela ni datos de tarjeta (PI-112). [PROPUESTA · RL2]
 * El comprador elige entre su dirección y un punto de recogida (RF-63, RF-64), con el buscador de puntos
 * disponibles. [PROPUESTA]
 */
@Component({
  selector: 'app-confirmar-page',
  imports: [RouterLink, Icon, MarketplaceBarra, DatePipe, SelectorPunto],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './confirmar.page.html',
  styleUrls: ['../../shared/controles.css', './marketplace.css'],
})
export class ConfirmarPage {
  private readonly api = inject(MarketplaceApi);
  private readonly packages = inject(PackageService);
  protected readonly carrito = inject(CarritoService);
  protected readonly t = tm;
  protected readonly importe = formatImporte;
  protected readonly unidad = (centimos: number) => formatImporte({ centimos, moneda: 'EUR' });
  protected readonly conIva = conIva;
  protected readonly total = computed(() => formatImporte({ centimos: this.carrito.totalCentimos(), moneda: 'EUR' }));

  protected readonly enviando = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly hecho = signal<CompraConfirmada | null>(null);
  /** A su dirección o a un punto de recogida (RF-64). */
  protected readonly modo = signal<'domicilio' | 'punto'>('domicilio');
  protected readonly punto = signal<PuntoDisponible | null>(null);
  protected readonly puntoConfirmado = signal<PuntoDisponible | null>(null);

  protected confirmar(): void {
    const lineas = this.carrito.lineas().map((l) => ({ articulo_id: l.articulo.id, cantidad: l.cantidad }));
    if (!lineas.length || this.enviando()) return;
    const punto = this.modo() === 'punto' ? this.punto() : null;
    if (this.modo() === 'punto' && !punto) {
      this.error.set(this.t('confirmar.falta_punto'));
      return;
    }
    this.enviando.set(true);
    this.error.set(null);
    this.api.comprar({ lineas, direccion_entrega_id: null, punto_recogida: punto?.codigo ?? null }).subscribe({
      next: (r) => {
        this.puntoConfirmado.set(punto);
        this.hecho.set(r);
        this.carrito.vaciar();
        // Para que «Seguir un pedido» lo ofrezca sin tener que escribirlo.
        this.packages.remember(r.pedido_codigo);
        this.enviando.set(false);
      },
      error: (e) => {
        const err = toApiError(e);
        const campos = Object.values(err.fieldErrors).flat();
        this.error.set(campos.length ? `${err.title}: ${campos.join(' · ')}` : err.title);
        this.enviando.set(false);
      },
    });
  }
}
