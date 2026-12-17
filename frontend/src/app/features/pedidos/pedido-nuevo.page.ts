import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { ArticuloListado, CANAL_LABELS, Canal, ClienteListado, PedidosApi, formatImporte } from './pedidos.api';

interface Linea {
  articulo: ArticuloListado;
  cantidad: number;
  descuento: number;
}

/**
 * Registrar un pedido comercial (HU-09, RF-18, RN-22): cliente, canal, artículos con cantidad y
 * descuento, y observaciones. El precio y el IVA se copian del catálogo al pedir; aquí solo se
 * calcula una vista previa del total (el importe válido es el que devuelve el servidor).
 * El envío se registra aparte, cuando exista el módulo `envios` (pedido ≠ envío). [PROVISIONAL]
 */
@Component({
  selector: 'app-pedido-nuevo-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './pedido-nuevo.page.html',
  styleUrls: ['../../shared/controles.css', './pedidos.css', './pedido-nuevo.page.css'],
})
export class PedidoNuevoPage {
  protected readonly auth = inject(AuthService);
  protected readonly viewport = inject(Viewport);
  private readonly api = inject(PedidosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  /** «Marketplace» no se elige a mano: lo pone la compra del escaparate (RF-142). */
  protected readonly canales = (Object.entries(CANAL_LABELS) as [Canal, string][]).filter(([c]) => c !== 'marketplace');
  protected readonly importe = formatImporte;

  protected readonly cliente = signal<ClienteListado | null>(null);
  protected readonly clienteQuery = signal('');
  protected readonly clientes = signal<ClienteListado[]>([]);
  protected readonly canal = signal<Canal>('telefono');
  protected readonly observaciones = signal('');
  protected readonly lineas = signal<Linea[]>([]);
  protected readonly articuloQuery = signal('');
  protected readonly articulos = signal<ArticuloListado[]>([]);

  protected readonly tried = signal(false);
  protected readonly saving = signal(false);
  protected readonly serverError = signal<string | null>(null);
  protected readonly serverErrors = signal<Record<string, string[]>>({});

  /** Vista previa: base con descuento + IVA de cada artículo, redondeado por línea como el servidor. */
  protected readonly totals = computed(() => {
    let base = 0, iva = 0;
    for (const l of this.lineas()) {
      const b = Math.round(l.articulo.precio_venta.centimos * l.cantidad * (1 - l.descuento / 100));
      base += b;
      iva += Math.round((b * l.articulo.porcentaje_impuesto) / 100);
    }
    return { base: { centimos: base, moneda: 'EUR' }, impuesto: { centimos: iva, moneda: 'EUR' }, total: { centimos: base + iva, moneda: 'EUR' } };
  });

  protected readonly errors = computed(() => {
    const e: Record<string, string> = {};
    if (!this.cliente()) e['cliente_id'] = 'Elige el cliente';
    if (!this.lineas().length) e['lineas'] = 'Añade al menos un artículo';
    this.lineas().forEach((l, i) => {
      if (!Number.isInteger(l.cantidad) || l.cantidad < 1 || l.cantidad > 9999) e[`cantidad${i}`] = 'Entre 1 y 9999';
      if (!(l.descuento >= 0 && l.descuento <= 100)) e[`descuento${i}`] = 'Entre 0 y 100';
    });
    for (const [k, v] of Object.entries(this.serverErrors())) e[k] ??= v[0];
    return e;
  });
  protected readonly valid = computed(() => Object.keys(this.errors()).length === 0);

  private clienteTimer: ReturnType<typeof setTimeout> | undefined;
  private articuloTimer: ReturnType<typeof setTimeout> | undefined;

  protected err(field: string): string | null {
    return this.tried() || this.serverErrors()[field] ? (this.errors()[field] ?? null) : null;
  }

  protected searchClientes(q: string): void {
    this.clienteQuery.set(q);
    clearTimeout(this.clienteTimer);
    if (q.trim().length < 2) return this.clientes.set([]);
    this.clienteTimer = setTimeout(() =>
      this.api.clientes(q.trim()).subscribe({ next: (p) => this.clientes.set(p.datos), error: (e) => this.serverError.set(toApiError(e).title) }), 250);
  }

  protected pickCliente(c: ClienteListado): void {
    this.cliente.set(c);
    this.clientes.set([]);
    this.clienteQuery.set('');
  }

  protected searchArticulos(q: string): void {
    this.articuloQuery.set(q);
    clearTimeout(this.articuloTimer);
    if (q.trim().length < 2) return this.articulos.set([]);
    this.articuloTimer = setTimeout(() =>
      this.api.articulos(q.trim()).subscribe({ next: (p) => this.articulos.set(p.datos), error: (e) => this.serverError.set(toApiError(e).title) }), 250);
  }

  /** Si el artículo ya está, suma una unidad en vez de repetir la línea. */
  protected addArticulo(a: ArticuloListado): void {
    const list = this.lineas();
    const i = list.findIndex((l) => l.articulo.id === a.id);
    this.lineas.set(i >= 0 ? list.map((l, n) => (n === i ? { ...l, cantidad: l.cantidad + 1 } : l)) : [...list, { articulo: a, cantidad: 1, descuento: 0 }]);
    this.articulos.set([]);
    this.articuloQuery.set('');
    this.serverErrors.set({});
  }

  protected setLinea(i: number, field: 'cantidad' | 'descuento', value: string): void {
    const n = value === '' ? NaN : Number(value);
    this.lineas.update((list) => list.map((l, k) => (k === i ? { ...l, [field]: field === 'descuento' && value === '' ? 0 : n } : l)));
  }

  protected removeLinea(i: number): void {
    this.lineas.update((list) => list.filter((_, k) => k !== i));
  }

  protected lineTotal(l: Linea) {
    const b = Math.round(l.articulo.precio_venta.centimos * (l.cantidad || 0) * (1 - (l.descuento || 0) / 100));
    return { centimos: b + Math.round((b * l.articulo.porcentaje_impuesto) / 100), moneda: 'EUR' };
  }

  protected save(): void {
    this.tried.set(true);
    this.serverErrors.set({});
    this.serverError.set(null);
    if (!this.valid()) return;
    this.saving.set(true);
    this.api
      .create({
        cliente_id: this.cliente()!.id,
        canal: this.canal(),
        observaciones: this.observaciones().trim() || null,
        lineas: this.lineas().map((l) => ({ articulo_id: l.articulo.id, cantidad: l.cantidad, descuento_pct: l.descuento || null })),
      })
      .subscribe({
        next: (r) => this.router.navigate(['/pedidos', r.id], { state: { created: r.codigo } }),
        error: (e) => {
          const err = toApiError(e);
          this.saving.set(false);
          this.serverError.set(err.title);
          this.serverErrors.set(this.mapLineErrors(err.fieldErrors));
        },
      });
  }

  /** El servidor indica `lineas[2].cantidad`; aquí cada campo se llama `cantidad2`. */
  private mapLineErrors(errors: Record<string, string[]>): Record<string, string[]> {
    const out: Record<string, string[]> = {};
    for (const [k, v] of Object.entries(errors)) {
      const m = k.match(/^lineas\[(\d+)\]\.(cantidad|descuento_pct|articulo_id)$/);
      out[m ? `${m[2] === 'descuento_pct' ? 'descuento' : m[2] === 'articulo_id' ? 'lineas' : 'cantidad'}${m[2] === 'articulo_id' ? '' : m[1]}` : k] = v;
    }
    return out;
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
