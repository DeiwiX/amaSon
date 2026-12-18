import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { FotoArticulo } from '../../shared/foto-articulo';
import { Icon } from '../../shared/icon';
import { formatImporte } from '../pedidos/pedidos.api';
import { CarritoService } from './carrito.service';
import { conIva, disponibilidad } from './disponibilidad';
import { MarketplaceBarra } from './marketplace-barra';
import { ArticuloEscaparate, MarketplaceApi } from './marketplace.api';
import { tm } from './marketplace.textos';

const TAM = 24;

/**
 * Escaparate del Marketplace (RF-142, HU-18): público, sin sesión. Artículos del catálogo con precio
 * y disponibilidad; se añaden al carrito sin iniciar sesión. [PROPUESTA · RL2]
 */
@Component({
  selector: 'app-escaparate-page',
  imports: [RouterLink, Icon, MarketplaceBarra, FotoArticulo],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './escaparate.page.html',
  styleUrls: ['../../shared/controles.css', './marketplace.css', './escaparate.page.css'],
})
export class EscaparatePage {
  private readonly api = inject(MarketplaceApi);
  protected readonly carrito = inject(CarritoService);
  protected readonly t = tm;
  protected readonly dispo = disponibilidad;
  protected readonly precio = (a: ArticuloEscaparate) => formatImporte({ centimos: conIva(a), moneda: a.precio_venta.moneda });

  protected readonly q = signal('');
  protected readonly pagina = signal(1);
  protected readonly articulos = signal<ArticuloEscaparate[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  /** Último artículo añadido, para confirmarlo junto a su botón. */
  protected readonly anadido = signal<string | null>(null);
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));

  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    this.api.escaparate({ q: this.q().trim(), pagina: this.pagina(), tam: TAM }).subscribe({
      next: (p) => {
        this.articulos.set(p.datos);
        this.total.set(p.total);
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }

  protected onSearch(value: string): void {
    this.q.set(value);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.pagina.set(1);
      this.load();
    }, 300);
  }

  protected goPage(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.load();
  }

  protected anadir(a: ArticuloEscaparate): void {
    this.carrito.anadir(a);
    this.anadido.set(a.id);
    setTimeout(() => this.anadido.update((v) => (v === a.id ? null : v)), 1800);
  }
}
