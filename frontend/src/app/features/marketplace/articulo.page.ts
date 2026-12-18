import { ChangeDetectionStrategy, Component, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { FotoArticulo } from '../../shared/foto-articulo';
import { Icon } from '../../shared/icon';
import { formatImporte } from '../pedidos/pedidos.api';
import { CarritoService } from './carrito.service';
import { conIva, disponibilidad } from './disponibilidad';
import { MarketplaceMarco } from './marketplace-marco';
import { ArticuloEscaparate, MarketplaceApi } from './marketplace.api';
import { tm } from './marketplace.textos';

/** Ficha pública de un artículo del escaparate (RF-142): precio, disponibilidad y añadir al carrito. */
@Component({
  selector: 'app-articulo-page',
  imports: [RouterLink, Icon, MarketplaceMarco, FotoArticulo],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './articulo.page.html',
  styleUrls: ['../../shared/controles.css', './marketplace.css', './escaparate.page.css'],
})
export class ArticuloPage {
  /** /marketplace/articulo/:id (withComponentInputBinding). */
  readonly id = input.required<string>();

  private readonly api = inject(MarketplaceApi);
  private readonly carrito = inject(CarritoService);
  protected readonly t = tm;
  protected readonly dispo = disponibilidad;
  protected readonly importe = formatImporte;
  protected readonly precio = (a: ArticuloEscaparate) => formatImporte({ centimos: conIva(a), moneda: a.precio_venta.moneda });

  protected readonly articulo = signal<ArticuloEscaparate | null>(null);
  protected readonly error = signal<string | null>(null);
  protected readonly cantidad = signal(1);
  protected readonly anadido = signal(false);

  constructor() {
    effect(() => {
      const id = this.id();
      this.articulo.set(null);
      this.error.set(null);
      this.api.articulo(id).subscribe({
        next: (a) => this.articulo.set(a),
        error: (e) => this.error.set(toApiError(e).title),
      });
    });
  }

  protected anadir(a: ArticuloEscaparate): void {
    this.carrito.anadir(a, Math.max(1, this.cantidad()));
    this.anadido.set(true);
  }
}
