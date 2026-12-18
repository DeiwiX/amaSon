import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../../core/api/api-error';
import { AuthService } from '../../../core/auth/auth.service';
import { BarraSuperior } from '../../../shared/barra-superior';
import { Icon } from '../../../shared/icon';
import { SideNav } from '../../../shared/side-nav';
import { Viewport } from '../../../shared/viewport';
import { ImpuestosApi, TipoImpuesto } from '../../catalogo/impuestos.api';
import { PackageService } from '../../package/package.service';
import { EstadoProducto, Producto, ProductosApi, aCentimos, euros } from './productos.api';
import { ESTADOS_PRODUCTO, TEXTOS_PRODUCTOS } from './productos.textos';

/**
 * «Productos de clientes» (RF-146) [PROPUESTA]: administración revisa las fichas que envían los
 * clientes y las publica (crea el artículo con la mercancía en el local del cliente), las rechaza
 * con un motivo o retira de la venta las publicadas. Necesita `marketplace.productos_publicar`;
 * la interfaz solo oculta, el servidor decide (RNF-05).
 */
@Component({
  selector: 'app-productos-revision-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './productos-revision.page.html',
  styleUrls: ['../../../shared/controles.css', '../../panel/users.page.css', '../../terceros/terceros.page.css', '../../terceros/tercero-ficha.css', './productos.css'],
})
export class ProductosRevisionPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(ProductosApi);
  private readonly impuestosApi = inject(ImpuestosApi);

  protected readonly t = TEXTOS_PRODUCTOS;
  protected readonly estados = ESTADOS_PRODUCTO;
  protected readonly euros = euros;
  protected readonly rows = signal<Producto[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  protected readonly estado = signal<EstadoProducto | ''>('pendiente');
  protected readonly abierto = signal<string | null>(null);
  protected readonly sel = computed(() => this.rows().find((p) => p.id === this.abierto()) ?? null);
  protected readonly impuestos = signal<TipoImpuesto[]>([]);
  protected readonly impuesto = signal('IVA21');
  protected readonly precio = signal('');
  protected readonly codigo = signal('');
  protected readonly motivo = signal('');
  protected readonly ocupado = signal(false);

  constructor() {
    this.impuestosApi.listar(true).subscribe({
      next: (l) => this.impuestos.set(l),
      error: () => this.impuestos.set([]),
    });
    this.load();
  }

  protected setEstado(v: string): void {
    this.estado.set(v === 'pendiente' || v === 'publicado' || v === 'rechazado' || v === 'retirado' ? v : '');
    this.abierto.set(null);
    this.load();
  }

  protected abrir(id: string): void {
    this.notice.set(null);
    this.error.set(null);
    this.precio.set('');
    this.codigo.set('');
    this.motivo.set('');
    this.abierto.set(this.abierto() === id ? null : id);
  }

  protected publicar(p: Producto): void {
    let precio: number | null = null;
    if (this.precio().trim()) {
      precio = aCentimos(this.precio());
      if (precio === null) {
        this.error.set(this.t['mis_productos.precio_malo']);
        return;
      }
    }
    this.hacer(
      this.api.publicar(p.id, { impuesto: this.impuesto(), precio_venta_centimos: precio, codigo_articulo: this.codigo().trim() || null }),
      this.t['revision.publicado'],
    );
  }

  protected rechazar(p: Producto): void {
    if (!this.motivo().trim()) {
      this.error.set(this.t['revision.motivo_falta']);
      return;
    }
    this.hacer(this.api.rechazar(p.id, this.motivo().trim()), this.t['revision.rechazado']);
  }

  protected retirar(p: Producto): void {
    if (!this.motivo().trim()) {
      this.error.set(this.t['revision.motivo_falta']);
      return;
    }
    this.hacer(this.api.retirar(p.id, this.motivo().trim()), this.t['revision.retirado_ok']);
  }

  private hacer(llamada: ReturnType<ProductosApi['publicar']>, ok: string): void {
    if (this.ocupado()) return;
    this.ocupado.set(true);
    llamada.subscribe({
      next: (p) => {
        this.ocupado.set(false);
        this.error.set(null);
        this.notice.set(p.articulo_codigo && p.estado === 'publicado' ? `${ok.replace(/\.$/, '')} con el código ${p.articulo_codigo}.` : ok);
        this.abierto.set(null);
        this.load();
      },
      error: (e) => {
        this.ocupado.set(false);
        this.error.set(toApiError(e).title);
      },
    });
  }

  protected medidas(p: Producto): string {
    const m = [p.largo_mm, p.ancho_mm, p.alto_mm];
    return m.every((x) => x === null) ? '—' : m.map((x) => x ?? '?').join(' × ') + ' mm';
  }

  protected cuando(iso: string): string {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? iso : d.toLocaleString('es-ES', { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' });
  }

  protected load(): void {
    this.loading.set(true);
    this.api.listar({ estado: this.estado(), tam: 200 }).subscribe({
      next: (p) => {
        this.rows.set(p.datos);
        this.total.set(p.total);
        this.loading.set(false);
      },
      error: (e) => {
        this.loading.set(false);
        this.error.set(toApiError(e).title);
      },
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
