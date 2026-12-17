import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { PantallaCompras } from './base';
import { ComprasApi, ESTADOS_COMPRA, EstadoCompra, PedidoCompraListado, ProveedorBreve, ReposicionRevisada } from './compras.api';

const TAM = 20;

/**
 * Pedidos de compra (HU-49; RF-113, RF-114, RNF-01): tabla con filtros combinables por estado,
 * proveedor, artículo, código y fechas, como una hoja de Excel. «Revisar pedidos sin existencias»
 * crea los borradores de PI-99 (no los manda al proveedor, provisional D-02).
 */
@Component({
  selector: 'app-compras-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './compras.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './compras.css'],
})
export class ComprasPage extends PantallaCompras {
  private readonly api = inject(ComprasApi);

  protected readonly canCreate = this.auth.hasPermission('compras.pedidos_crear');
  protected readonly canFacturas = this.auth.hasPermission('compras.facturas_ver');
  protected readonly estados = ESTADOS_COMPRA;

  protected readonly buscar = signal('');
  protected readonly articulo = signal('');
  protected readonly estado = signal<EstadoCompra | ''>('');
  protected readonly proveedor = signal('');
  protected readonly desde = signal('');
  protected readonly hasta = signal('');
  protected readonly pagina = signal(1);

  protected readonly proveedores = signal<ProveedorBreve[]>([]);
  protected readonly pedidos = signal<PedidoCompraListado[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly revisando = signal(false);
  protected readonly revision = signal<ReposicionRevisada | null>(null);

  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  protected readonly anyFilter = computed(() =>
    !!(this.buscar() || this.articulo() || this.estado() || this.proveedor() || this.desde() || this.hasta()));

  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    super();
    this.api.proveedores().subscribe({ next: (p) => this.proveedores.set(p.datos), error: () => this.proveedores.set([]) });
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    this.api
      .list({
        buscar: this.buscar().trim(), articulo: this.articulo().trim(), estado: this.estado(), proveedor_id: this.proveedor(),
        desde: this.desde(), hasta: this.hasta(), pagina: this.pagina(), tam: TAM,
      })
      .subscribe({
        next: (p) => {
          this.pedidos.set(p.datos);
          this.total.set(p.total);
          this.loading.set(false);
        },
        error: (e) => {
          this.error.set(toApiError(e).title);
          this.loading.set(false);
        },
      });
  }

  protected texto(f: 'buscar' | 'articulo', value: string): void {
    (f === 'buscar' ? this.buscar : this.articulo).set(value);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.reload(), 300);
  }

  protected set(f: 'estado' | 'proveedor' | 'desde' | 'hasta', value: string): void {
    if (f === 'estado') this.estado.set(value as EstadoCompra | '');
    else ({ proveedor: this.proveedor, desde: this.desde, hasta: this.hasta })[f].set(value);
    this.reload();
  }

  protected clear(): void {
    for (const s of [this.buscar, this.articulo, this.proveedor, this.desde, this.hasta]) s.set('');
    this.estado.set('');
    this.reload();
  }

  protected goPage(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.load();
  }

  protected open(p: PedidoCompraListado): void {
    this.router.navigate(['/compras', p.id]);
  }

  protected revisar(): void {
    this.revisando.set(true);
    this.revision.set(null);
    this.api.reposicion().subscribe({
      next: (r) => {
        this.revision.set(r);
        this.revisando.set(false);
        if (r.creados.length) this.reload();
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.revisando.set(false);
      },
    });
  }

  private reload(): void {
    this.pagina.set(1);
    this.load();
  }
}
