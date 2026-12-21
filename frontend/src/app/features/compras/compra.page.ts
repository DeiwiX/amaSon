import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { PantallaCompras } from './base';
import { ComprasApi, FacturaCompraListado, PedidoCompraFicha } from './compras.api';

/**
 * Ficha de un pedido de compra (HU-49; RF-113, RN-22, RNF-08): datos, artículos con lo recibido,
 * totales, cambios de estado según los permisos, registro de lo que llega (entra en el almacén,
 * provisional D-01) y facturas del proveedor que lo citan.
 */
@Component({
  selector: 'app-compra-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './compra.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './compras.css'],
})
export class CompraPage extends PantallaCompras {
  private readonly api = inject(ComprasApi);
  private readonly id = inject(ActivatedRoute).snapshot.paramMap.get('id') ?? '';

  protected readonly canModify = this.auth.hasPermission('compras.pedidos_modificar');
  protected readonly canBaja = this.auth.hasPermission('compras.pedidos_dar_baja');
  protected readonly canDelete = this.auth.hasPermission('compras.pedidos_eliminar');
  protected readonly canFacturas = this.auth.hasPermission('compras.facturas_ver');
  protected readonly canGestionarFacturas = this.auth.hasPermission('compras.facturas_gestionar');

  protected readonly pedido = signal<PedidoCompraFicha | null>(null);
  protected readonly facturas = signal<FacturaCompraListado[]>([]);
  protected readonly loading = signal(true);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly ok = signal<string | null>((history.state as { created?: string } | null)?.created ?? null);

  protected readonly cancelando = signal(false);
  protected readonly motivo = signal('');
  protected readonly eliminando = signal(false);

  /** Recepción: albarán y unidades que llegan por número de línea. */
  protected readonly albaran = signal('');
  protected readonly llegan = signal<Record<number, string>>({});
  protected readonly triedRecepcion = signal(false);

  protected readonly recibible = computed(() => {
    const p = this.pedido();
    return !!p && this.canModify && ['enviado', 'confirmado', 'recibido_parcial'].includes(p.estado);
  });
  protected readonly cancelable = computed(() => {
    const p = this.pedido();
    return !!p && this.canBaja && ['borrador', 'enviado', 'confirmado'].includes(p.estado) && p.unidades_recibidas === 0;
  });
  protected readonly erroresRecepcion = computed(() => {
    const p = this.pedido();
    const e: Record<string, string> = {};
    if (!p) return e;
    if (!this.albaran().trim()) e['albaran'] = this.tc('ficha.falta_albaran');
    let alguna = false;
    for (const l of p.lineas) {
      const v = (this.llegan()[l.linea] ?? '').trim();
      if (!v) continue;
      const n = Number(v);
      if (!Number.isInteger(n) || n < 0) e[`l${l.linea}`] = this.tc('nueva.cantidad_mal');
      else if (n > l.cantidad - l.cantidad_recibida) e[`l${l.linea}`] = this.tc('ficha.de_mas');
      else if (n > 0) alguna = true;
    }
    if (!alguna) e['lineas'] = this.tc('ficha.nada_llega');
    return e;
  });

  constructor() {
    super();
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.api.get(this.id).subscribe({
      next: (p) => {
        this.pedido.set(p);
        this.llegan.set(Object.fromEntries(p.lineas.map((l) => [l.linea, String(l.cantidad - l.cantidad_recibida)])));
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
    if (this.canFacturas) {
      this.api.facturas({ pedido_id: this.id, tam: 50 }).subscribe({ next: (f) => this.facturas.set(f.datos), error: () => this.facturas.set([]) });
    }
  }

  protected pendiente(linea: number): number {
    const l = this.pedido()?.lineas.find((x) => x.linea === linea);
    return l ? l.cantidad - l.cantidad_recibida : 0;
  }

  protected setLlegan(linea: number, value: string): void {
    this.llegan.update((m) => ({ ...m, [linea]: value }));
  }

  protected accion(a: 'enviar' | 'confirmar' | 'reactivar' | 'eliminar'): void {
    this.hacer(this.api.accion(this.id, a), a === 'eliminar');
  }

  protected cancelar(): void {
    this.hacer(this.api.cancel(this.id, this.motivo().trim()));
    this.cancelando.set(false);
  }

  protected recibir(): void {
    this.triedRecepcion.set(true);
    if (Object.keys(this.erroresRecepcion()).length) return;
    const lineas = Object.entries(this.llegan())
      .map(([linea, v]) => ({ linea: Number(linea), cantidad: Number(v || 0) }))
      .filter((l) => l.cantidad > 0);
    this.hacer(this.api.recibir(this.id, { albaran_proveedor: this.albaran().trim(), lineas }));
    this.albaran.set('');
    this.triedRecepcion.set(false);
  }

  private hacer(peticion: ReturnType<ComprasApi['accion']>, salir = false): void {
    this.busy.set(true);
    this.error.set(null);
    this.ok.set(null);
    peticion.subscribe({
      next: () => {
        this.busy.set(false);
        if (salir) this.router.navigate(['/compras']);
        else this.load();
      },
      error: (e) => {
        this.busy.set(false);
        this.error.set(toApiError(e).title);
      },
    });
  }
}
