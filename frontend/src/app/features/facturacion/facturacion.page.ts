import { ChangeDetectionStrategy, Component, WritableSignal, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { Observable } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { formatImporte } from '../pedidos/pedidos.api';
import {
  Albaran,
  EstadoPago,
  Factura,
  FacturaDetalle,
  FacturacionApi,
  Pago,
  ResumenIva,
  TipoFactura,
} from './facturacion.api';
import { ESTADOS_ALBARAN, ESTADOS_PAGO, MODALIDADES, ORIGENES, TIPOS_FACTURA, errorFacturacion, fecha, porcentaje, tf } from './facturacion.textos';

type Pestana = 'facturas' | 'albaranes' | 'cobros' | 'iva';
const TAM = 20;

/**
 * Facturación (RF-07, RF-123, PI-66, PI-102 a PI-104). Con `facturacion.facturas_ver` (Contabilidad,
 * administración, jefes) se ven las facturas con su detalle, PDF, cobros y rectificativas, los albaranes,
 * los cobros y el IVA por trimestre. Con `facturacion.mis_facturas_ver` (cliente) se ven solo las suyas
 * («Mis facturas»), con su PDF y el pago de lo pendiente. Quien protege es el servidor (RNF-05).
 */
@Component({
  selector: 'app-facturacion-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './facturacion.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', './facturacion.css'],
})
export class FacturacionPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly packages = inject(PackageService);
  private readonly api = inject(FacturacionApi);

  protected readonly tf = tf;
  protected readonly fecha = fecha;
  protected readonly porcentaje = porcentaje;
  protected readonly importe = formatImporte;
  protected readonly ESTADOS_PAGO = ESTADOS_PAGO;
  protected readonly TIPOS = TIPOS_FACTURA;
  protected readonly ORIGENES = ORIGENES;
  protected readonly ESTADOS_ALBARAN = ESTADOS_ALBARAN;
  protected readonly MODALIDADES = MODALIDADES;
  protected readonly estadosPago = Object.entries(ESTADOS_PAGO) as [EstadoPago, string][];
  protected readonly tipos = Object.entries(TIPOS_FACTURA) as [TipoFactura, string][];

  /** Gestión ve todas; el cliente, solo las suyas. */
  protected readonly gestion = this.auth.hasPermission('facturacion.facturas_ver');
  protected readonly puede = {
    rectificar: this.auth.hasPermission('facturacion.facturas_rectificar'),
    emitir: this.auth.hasPermission('facturacion.facturas_emitir'),
    cobrar: this.auth.hasPermission('facturacion.pagos_registrar'),
    pagar: this.auth.hasPermission('facturacion.mis_pagos_realizar'),
  };
  protected readonly pestanas: Pestana[] = [
    'facturas',
    ...(this.auth.hasPermission('facturacion.albaranes_ver') ? (['albaranes'] as Pestana[]) : []),
    ...(this.auth.hasPermission('facturacion.pagos_ver') ? (['cobros'] as Pestana[]) : []),
    'iva',
  ];
  protected readonly pestana = signal<Pestana>(this.pestanaInicial());

  // Filtros de facturas.
  protected readonly estadoPago = signal<EstadoPago | ''>('');
  protected readonly tipo = signal<TipoFactura | ''>('');
  protected readonly desde = signal('');
  protected readonly hasta = signal('');
  protected readonly pagina = signal(1);
  protected readonly anio = signal(new Date().getFullYear());

  protected readonly facturas = signal<Factura[]>([]);
  protected readonly albaranes = signal<Albaran[]>([]);
  protected readonly pagos = signal<Pago[]>([]);
  protected readonly iva = signal<ResumenIva[]>([]);
  protected readonly total = signal(0);
  protected readonly detalle = signal<FacturaDetalle | null>(null);
  protected readonly motivo = signal('');
  protected readonly rectificando = signal(false);

  protected readonly loading = signal(true);
  protected readonly ocupado = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);

  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  protected readonly anyFilter = computed(() => !!(this.estadoPago() || this.tipo() || this.desde() || this.hasta()));
  protected readonly ivaTotal = computed(() => {
    const filas = this.iva();
    const moneda = filas[0]?.base.moneda ?? 'EUR';
    return {
      base: { centimos: filas.reduce((s, r) => s + r.base.centimos, 0), moneda },
      cuota: { centimos: filas.reduce((s, r) => s + r.cuota.centimos, 0), moneda },
    };
  });

  constructor() {
    this.cargar();
    const id = this.route.snapshot.queryParamMap.get('factura');
    if (id) this.abrir(id);
  }

  private pestanaInicial(): Pestana {
    const pedida = this.route.snapshot.queryParamMap.get('pestana') as Pestana | null;
    return pedida && this.pestanas.includes(pedida) ? pedida : 'facturas';
  }

  protected nombrePestana(p: Pestana): string {
    return tf(`facturacion.pestana_${p}`);
  }

  protected cambiarPestana(p: Pestana): void {
    if (p === this.pestana()) return;
    this.pestana.set(p);
    this.pagina.set(1);
    this.detalle.set(null);
    this.router.navigate([], { relativeTo: this.route, queryParams: { pestana: p }, replaceUrl: true });
    this.cargar();
  }

  protected cargar(): void {
    this.loading.set(true);
    this.error.set(null);
    const fin = { error: (e: unknown) => this.fallo(e) };
    if (!this.gestion) {
      this.api.misFacturas(this.pagina(), TAM).subscribe({ next: (p) => this.listo(() => { this.facturas.set(p.datos); this.total.set(p.total); }), ...fin });
      return;
    }
    switch (this.pestana()) {
      case 'facturas':
        this.api
          .facturas({ estado_pago: this.estadoPago(), tipo: this.tipo(), desde: this.desde(), hasta: this.hasta(), pagina: this.pagina(), tam: TAM })
          .subscribe({ next: (p) => this.listo(() => { this.facturas.set(p.datos); this.total.set(p.total); }), ...fin });
        break;
      case 'albaranes':
        this.api.albaranes({ pagina: this.pagina(), tam: TAM }).subscribe({ next: (p) => this.listo(() => { this.albaranes.set(p.datos); this.total.set(p.total); }), ...fin });
        break;
      case 'cobros':
        this.api.pagos({ pagina: this.pagina(), tam: TAM }).subscribe({ next: (p) => this.listo(() => { this.pagos.set(p.datos); this.total.set(p.total); }), ...fin });
        break;
      case 'iva':
        this.api.iva(this.anio()).subscribe({ next: (r) => this.listo(() => this.iva.set(r)), ...fin });
        break;
    }
  }

  private listo(aplicar: () => void): void {
    aplicar();
    this.loading.set(false);
  }

  private fallo(e: unknown): void {
    this.error.set(errorFacturacion(e));
    this.loading.set(false);
    this.ocupado.set(false);
  }

  protected setFiltro(f: 'estadoPago' | 'tipo' | 'desde' | 'hasta', valor: string): void {
    ({ estadoPago: this.estadoPago, tipo: this.tipo, desde: this.desde, hasta: this.hasta }[f] as WritableSignal<string>).set(valor);
    this.pagina.set(1);
    this.cargar();
  }

  protected quitarFiltros(): void {
    this.estadoPago.set('');
    this.tipo.set('');
    this.desde.set('');
    this.hasta.set('');
    this.pagina.set(1);
    this.cargar();
  }

  protected setAnio(valor: string): void {
    const n = Number(valor);
    if (Number.isInteger(n) && n > 2000 && n < 3000) {
      this.anio.set(n);
      this.cargar();
    }
  }

  protected irPagina(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.cargar();
  }

  // ---------- Ficha de una factura ----------

  protected abrir(id: string): void {
    this.rectificando.set(false);
    this.motivo.set('');
    const req = this.gestion ? this.api.factura(id) : this.api.miFactura(id);
    req.subscribe({ next: (d) => this.detalle.set(d), error: (e) => this.fallo(e) });
  }

  protected cerrar(): void {
    this.detalle.set(null);
  }

  protected descargar(f: Factura): void {
    const req = this.gestion ? this.api.pdf(f.id) : this.api.miPdf(f.id);
    req.subscribe({
      next: (blob) => {
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `Factura ${f.codigo}.pdf`;
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected rectificar(f: Factura): void {
    const motivo = this.motivo().trim();
    if (!motivo) {
      this.error.set('Motivo: escribe por qué se rectifica la factura.');
      return;
    }
    this.hacer(this.api.rectificar(f.id, motivo), (r) => `Rectificativa ${r.codigo} emitida por ${this.importe(r.total)}.`, (r) => this.abrir(r.id));
  }

  protected cobrar(f: Factura): void {
    this.hacer(this.api.cobrarFactura(f.id, 'efectivo'), () => `Cobro de ${this.importe(f.pendiente)} registrado en ${f.codigo}.`, () => this.abrir(f.id));
  }

  protected pagar(f: Factura): void {
    this.hacer(this.api.pagarMia(f.id), () => `Factura ${f.codigo} pagada. Gracias.`, () => this.abrir(f.id));
  }

  protected cierre(): void {
    this.hacer(this.api.cierre(), (r) =>
      r.emitidas.length
        ? `${r.emitidas.length} ${r.emitidas.length === 1 ? 'factura emitida' : 'facturas emitidas'} de periodos vencidos.` +
          (r.errores.length ? ` ${r.errores.length} clientes no se pudieron facturar.` : '')
        : 'No había ningún periodo vencido por facturar.',
    );
  }

  private hacer<T>(op: Observable<T>, mensaje: (r: T) => string, despues?: (r: T) => void): void {
    this.ocupado.set(true);
    this.error.set(null);
    this.notice.set(null);
    op.subscribe({
      next: (r) => {
        this.ocupado.set(false);
        this.notice.set(mensaje(r));
        this.cargar();
        despues?.(r);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
