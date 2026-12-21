import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { PantallaCompras } from './base';
import { ComprasApi, FacturaCompraFicha, METODOS_PAGO, MetodoPago, PagoCompra } from './compras.api';
import { aCentimos } from './compras.textos';

/**
 * Ficha de una factura de proveedor (HU-49; RN-22, PI-101): datos, desglose de IVA, diferencia con
 * lo recibido del pedido, pagos (sensibles: compras.pagos_ver) y alta de un pago
 * (compras.pagos_registrar), que no puede superar lo que queda por pagar.
 */
@Component({
  selector: 'app-factura-compra-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './factura-compra.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './compras.css'],
})
export class FacturaCompraPage extends PantallaCompras {
  private readonly api = inject(ComprasApi);
  private readonly id = inject(ActivatedRoute).snapshot.paramMap.get('id') ?? '';

  protected readonly canPagosVer = this.auth.hasPermission('compras.pagos_ver');
  protected readonly canPagar = this.auth.hasPermission('compras.pagos_registrar');
  protected readonly metodos = METODOS_PAGO;

  protected readonly factura = signal<FacturaCompraFicha | null>(null);
  protected readonly pagos = signal<PagoCompra[]>([]);
  protected readonly error = signal<string | null>(null);
  protected readonly busy = signal(false);

  protected readonly importePago = signal('');
  protected readonly metodo = signal<MetodoPago>('transferencia');
  protected readonly fecha = signal(new Date().toISOString().slice(0, 10));
  protected readonly referencia = signal('');
  protected readonly tried = signal(false);

  protected readonly pendiente = computed(() => {
    const f = this.factura();
    return f ? f.total.centimos - f.pagado.centimos : 0;
  });
  protected readonly importeError = computed(() => {
    const c = aCentimos(this.importePago());
    return c === null || c <= 0 || c > this.pendiente() ? this.tc('factura.importe_mal') : null;
  });

  constructor() {
    super();
    this.load();
  }

  protected load(): void {
    this.api.factura(this.id).subscribe({
      next: (f) => this.factura.set(f),
      error: (e) => this.error.set(toApiError(e).title),
    });
    if (this.canPagosVer) {
      this.api.pagos(this.id).subscribe({ next: (p) => this.pagos.set(p), error: (e) => this.error.set(toApiError(e).title) });
    }
  }

  protected pagar(): void {
    this.tried.set(true);
    if (this.importeError()) return;
    this.busy.set(true);
    this.error.set(null);
    this.api
      .pagar(this.id, {
        fecha: this.fecha() || null,
        importe: { centimos: aCentimos(this.importePago())!, moneda: 'EUR' },
        metodo: this.metodo(),
        referencia: this.referencia().trim() || null,
      })
      .subscribe({
        next: () => {
          this.busy.set(false);
          this.tried.set(false);
          this.importePago.set('');
          this.referencia.set('');
          this.load();
        },
        error: (e) => {
          this.busy.set(false);
          this.error.set(toApiError(e).title);
        },
      });
  }
}
