import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { Icon } from '../../shared/icon';
import { ESTADO_ORDEN_TEXTOS } from '../logistica/logistica.textos';
import { formatImporte } from '../pedidos/pedidos.api';
import { MarketplaceBarra } from './marketplace-barra';
import { MarketplaceApi, MiCompra } from './marketplace.api';
import { tm } from './marketplace.textos';

/**
 * «Mis compras» (RF-144; marketplace.comprar): las compras del cliente en el Marketplace y el estado
 * de la orden de envío que mueve Logística, con enlace al seguimiento público (RF-26, PI-71).
 */
@Component({
  selector: 'app-mis-compras-page',
  imports: [RouterLink, Icon, MarketplaceBarra, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mis-compras.page.html',
  styleUrl: './marketplace.css',
})
export class MisComprasPage {
  private readonly api = inject(MarketplaceApi);
  protected readonly t = tm;
  protected readonly importe = formatImporte;
  protected readonly estadoTexto = ESTADO_ORDEN_TEXTOS;

  protected readonly compras = signal<MiCompra[]>([]);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);

  constructor() {
    this.api.misCompras({ tam: 100 }).subscribe({
      next: (p) => {
        this.compras.set(p.datos);
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }
}
