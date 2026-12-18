import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { ArticuloListado } from '../pedidos/pedidos.api';
import { PantallaCompras } from './base';
import { AlmacenBreve, ComprasApi, ProveedorBreve } from './compras.api';
import { aCentimos } from './compras.textos';

interface Linea {
  articulo: ArticuloListado;
  cantidad: number;
  /** Texto del precio acordado en euros; vacío: el del catálogo. */
  precio: string;
}

/**
 * Nuevo pedido de compra en borrador (HU-49; RF-113, PI-16, PI-99): proveedor de alta, almacén
 * destino, pedido de venta opcional y artículos. El servidor copia el precio de compra de ese
 * proveedor y el IVA del catálogo, salvo el precio acordado que se indique (RN-22).
 *
 * Desde una alerta de almacén («Pedir al proveedor», RF-117; QA-30) llega con `?articulo=<id>&codigo=<código>
 * &almacen=<id>`: el artículo entra como primera línea y ese almacén queda como destino.
 */
@Component({
  selector: 'app-compra-nueva-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './compra-nueva.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './compras.css'],
})
export class CompraNuevaPage extends PantallaCompras {
  private readonly api = inject(ComprasApi);
  private readonly route = inject(ActivatedRoute);

  protected readonly proveedores = signal<ProveedorBreve[]>([]);
  protected readonly almacenes = signal<AlmacenBreve[]>([]);
  protected readonly proveedor = signal('');
  protected readonly almacen = signal('');
  protected readonly venta = signal('');
  protected readonly lineas = signal<Linea[]>([]);
  protected readonly query = signal('');
  protected readonly articulos = signal<ArticuloListado[]>([]);

  protected readonly tried = signal(false);
  protected readonly saving = signal(false);
  protected readonly serverError = signal<string | null>(null);
  protected readonly serverErrors = signal<Record<string, string[]>>({});

  protected readonly errors = computed(() => {
    const e: Record<string, string> = {};
    if (!this.proveedor()) e['proveedor_id'] = this.tc('nueva.falta_proveedor');
    if (!this.almacen()) e['almacen_destino_id'] = this.tc('nueva.falta_almacen');
    if (!this.lineas().length) e['lineas'] = this.tc('nueva.falta_lineas');
    this.lineas().forEach((l, i) => {
      if (!Number.isInteger(l.cantidad) || l.cantidad < 1 || l.cantidad > 1_000_000) e[`cantidad${i}`] = this.tc('nueva.cantidad_mal');
      if (l.precio.trim() && aCentimos(l.precio) === null) e[`precio${i}`] = this.tc('nueva.precio_mal');
    });
    for (const [k, v] of Object.entries(this.serverErrors())) e[k] ??= v[0];
    return e;
  });
  protected readonly valid = computed(() => Object.keys(this.errors()).length === 0);

  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    super();
    this.api.proveedores().subscribe({ next: (p) => this.proveedores.set(p.datos), error: (e) => this.serverError.set(toApiError(e).title) });
    this.api.almacenes().subscribe({
      next: (p) => {
        this.almacenes.set(p.datos);
        const destino = this.route.snapshot.queryParamMap.get('almacen');
        if (destino && p.datos.some((a) => a.id === destino)) this.almacen.set(destino);
        else if (p.datos.length === 1) this.almacen.set(p.datos[0].id);
      },
      error: (e) => this.serverError.set(toApiError(e).title),
    });
    this.articuloDeAlerta();
  }

  /** Pone como primera línea el artículo de la alerta de almacén, si viene en la dirección. */
  private articuloDeAlerta(): void {
    const q = this.route.snapshot.queryParamMap;
    const id = q.get('articulo');
    const codigo = q.get('codigo');
    if (!id || !codigo) return;
    this.api.articulos(codigo).subscribe({
      next: (p) => {
        const a = p.datos.find((x) => x.id === id);
        if (a && !this.lineas().length) this.add(a);
      },
      error: (e) => this.serverError.set(toApiError(e).title),
    });
  }

  protected err(field: string): string | null {
    return this.tried() || this.serverErrors()[field] ? (this.errors()[field] ?? null) : null;
  }

  protected search(q: string): void {
    this.query.set(q);
    clearTimeout(this.timer);
    if (q.trim().length < 2) return this.articulos.set([]);
    this.timer = setTimeout(() =>
      this.api.articulos(q.trim()).subscribe({ next: (p) => this.articulos.set(p.datos), error: (e) => this.serverError.set(toApiError(e).title) }), 250);
  }

  protected add(a: ArticuloListado): void {
    const list = this.lineas();
    const i = list.findIndex((l) => l.articulo.id === a.id);
    this.lineas.set(i >= 0 ? list.map((l, n) => (n === i ? { ...l, cantidad: l.cantidad + 1 } : l)) : [...list, { articulo: a, cantidad: 1, precio: '' }]);
    this.articulos.set([]);
    this.query.set('');
    this.serverErrors.set({});
  }

  protected setLinea(i: number, field: 'cantidad' | 'precio', value: string): void {
    this.lineas.update((list) => list.map((l, k) => (k === i ? { ...l, [field]: field === 'cantidad' ? (value === '' ? NaN : Number(value)) : value } : l)));
  }

  protected remove(i: number): void {
    this.lineas.update((list) => list.filter((_, k) => k !== i));
  }

  protected save(): void {
    this.tried.set(true);
    this.serverErrors.set({});
    this.serverError.set(null);
    if (!this.valid()) return;
    this.saving.set(true);
    this.api
      .create({
        proveedor_id: this.proveedor(),
        almacen_destino_id: this.almacen(),
        pedido_venta_id: this.venta().trim() || null,
        lineas: this.lineas().map((l) => {
          const c = l.precio.trim() ? aCentimos(l.precio) : null;
          return { articulo_id: l.articulo.id, cantidad: l.cantidad, precio_unitario: c === null ? null : { centimos: c, moneda: 'EUR' } };
        }),
      })
      .subscribe({
        next: (r) => this.router.navigate(['/compras', r.id], { state: { created: r.codigo } }),
        error: (e) => {
          const err = toApiError(e);
          this.saving.set(false);
          this.serverError.set(err.title);
          this.serverErrors.set(err.fieldErrors);
        },
      });
  }
}
