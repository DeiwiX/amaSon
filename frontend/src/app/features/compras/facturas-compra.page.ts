import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { PantallaCompras } from './base';
import { ComprasApi, ESTADOS_PAGO, EstadoPago, FacturaCompraListado, IvaSoportado, ProveedorBreve } from './compras.api';
import { aCentimos } from './compras.textos';

const TAM = 20;

interface Tipo {
  porcentaje: string;
  base: string;
  cuota: string;
}

/**
 * Facturas de proveedor (HU-49; RN-22, PI-101): listado con estado de pago y filtros, alta con
 * desglose de IVA que tiene que cuadrar con el total, y resumen del IVA soportado del trimestre.
 * Las facturas no se borran (provisional PI-112).
 */
@Component({
  selector: 'app-facturas-compra-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './facturas-compra.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './compras.css'],
})
export class FacturasCompraPage extends PantallaCompras {
  private readonly api = inject(ComprasApi);
  private readonly query = inject(ActivatedRoute).snapshot.queryParamMap;

  protected readonly canGestionar = this.auth.hasPermission('compras.facturas_gestionar');
  protected readonly estadosPago = ESTADOS_PAGO;
  protected readonly trimestres = [1, 2, 3, 4];

  protected readonly proveedores = signal<ProveedorBreve[]>([]);
  protected readonly proveedor = signal('');
  protected readonly estadoPago = signal<EstadoPago | ''>('');
  protected readonly numero = signal('');
  protected readonly pagina = signal(1);
  protected readonly facturas = signal<FacturaCompraListado[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly ok = signal<string | null>(null);
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));

  private readonly hoy = new Date();
  protected readonly anio = signal(this.hoy.getFullYear());
  protected readonly trimestre = signal(Math.floor(this.hoy.getMonth() / 3) + 1);
  protected readonly iva = signal<IvaSoportado | null>(null);

  // Alta de una factura.
  protected readonly abierta = signal(this.query.get('nueva') === '1');
  protected readonly fProveedor = signal(this.query.get('proveedor') ?? '');
  protected readonly fNumero = signal('');
  protected readonly fPedido = signal(this.query.get('pedido') ?? '');
  protected readonly fFecha = signal(this.hoy.toISOString().slice(0, 10));
  protected readonly fVence = signal('');
  protected readonly fTotal = signal('');
  protected readonly fDocumento = signal('');
  protected readonly tipos = signal<Tipo[]>([{ porcentaje: '21', base: '', cuota: '' }]);
  protected readonly tried = signal(false);
  protected readonly saving = signal(false);
  protected readonly serverErrors = signal<Record<string, string[]>>({});

  protected readonly errores = computed(() => {
    const e: Record<string, string> = {};
    if (!this.fProveedor()) e['proveedor_id'] = this.tc('nueva.falta_proveedor');
    if (!this.fNumero().trim()) e['numero_proveedor'] = this.tc('facturas.falta_numero');
    if (!this.fFecha()) e['fecha'] = this.tc('facturas.falta_fecha');
    const total = aCentimos(this.fTotal());
    if (total === null || total <= 0) e['total'] = this.tc('nueva.precio_mal');
    let suma = 0;
    for (const t of this.tipos()) {
      const b = aCentimos(t.base), c = aCentimos(t.cuota), p = Number(t.porcentaje.replace(',', '.'));
      if (b === null || c === null || !(p >= 0 && p <= 100)) e['impuestos'] = this.tc('nueva.precio_mal');
      else suma += b + c;
    }
    if (!e['impuestos'] && total !== null && Math.abs(suma - total) > 1) e['impuestos'] = this.tc('facturas.no_cuadra');
    for (const [k, v] of Object.entries(this.serverErrors())) e[k] ??= v[0];
    return e;
  });

  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    super();
    this.api.proveedores().subscribe({ next: (p) => this.proveedores.set(p.datos), error: () => this.proveedores.set([]) });
    this.load();
    this.cargarIva();
  }

  protected load(): void {
    this.loading.set(true);
    this.api
      .facturas({ proveedor_id: this.proveedor(), estado_pago: this.estadoPago(), numero: this.numero().trim(), pagina: this.pagina(), tam: TAM })
      .subscribe({
        next: (p) => {
          this.facturas.set(p.datos);
          this.total.set(p.total);
          this.loading.set(false);
        },
        error: (e) => {
          this.error.set(toApiError(e).title);
          this.loading.set(false);
        },
      });
  }

  protected cargarIva(): void {
    this.api.iva(this.anio(), this.trimestre()).subscribe({ next: (i) => this.iva.set(i), error: (e) => this.error.set(toApiError(e).title) });
  }

  protected set(f: 'proveedor' | 'estado', value: string): void {
    if (f === 'estado') this.estadoPago.set(value as EstadoPago | '');
    else this.proveedor.set(value);
    this.pagina.set(1);
    this.load();
  }

  protected buscar(value: string): void {
    this.numero.set(value);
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

  protected setIva(f: 'anio' | 'trimestre', value: string): void {
    (f === 'anio' ? this.anio : this.trimestre).set(Number(value));
    this.cargarIva();
  }

  protected setTipo(i: number, f: keyof Tipo, value: string): void {
    this.tipos.update((l) => l.map((t, k) => (k === i ? { ...t, [f]: value } : t)));
  }

  protected addTipo(): void {
    this.tipos.update((l) => [...l, { porcentaje: '10', base: '', cuota: '' }]);
  }

  protected removeTipo(i: number): void {
    this.tipos.update((l) => l.filter((_, k) => k !== i));
  }

  /** Rellena la cuota con base × porcentaje si está vacía. */
  protected sugerirCuota(i: number): void {
    const t = this.tipos()[i];
    const b = aCentimos(t.base), p = Number(t.porcentaje.replace(',', '.'));
    if (b === null || !(p >= 0) || t.cuota.trim()) return;
    this.setTipo(i, 'cuota', (Math.round((b * p) / 100) / 100).toFixed(2).replace('.', ','));
  }

  protected err(campo: string): string | null {
    return this.tried() || this.serverErrors()[campo] ? (this.errores()[campo] ?? null) : null;
  }

  protected guardar(): void {
    this.tried.set(true);
    this.serverErrors.set({});
    this.error.set(null);
    if (Object.keys(this.errores()).length) return;
    this.saving.set(true);
    this.api
      .registrarFactura({
        proveedor_id: this.fProveedor(),
        numero_proveedor: this.fNumero().trim(),
        pedido_id: this.fPedido().trim() || null,
        fecha: this.fFecha(),
        vencimiento: this.fVence() || null,
        total: { centimos: aCentimos(this.fTotal())!, moneda: 'EUR' },
        impuestos: this.tipos().map((t) => ({
          porcentaje: Number(t.porcentaje.replace(',', '.')), base_cent: aCentimos(t.base)!, cuota_cent: aCentimos(t.cuota)!,
        })),
        documento_id: this.fDocumento().trim() || null,
      })
      .subscribe({
        next: (r) => {
          this.saving.set(false);
          this.router.navigate(['/compras/facturas', r.id], { state: { diferencia: r.diferencia_cent ?? null } });
        },
        error: (e) => {
          const err = toApiError(e);
          this.saving.set(false);
          this.error.set(err.title);
          this.serverErrors.set(err.fieldErrors);
        },
      });
  }

  protected open(f: FacturaCompraListado): void {
    this.router.navigate(['/compras/facturas', f.id]);
  }
}
