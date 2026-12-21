import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, DestroyRef, computed, effect, inject, input, signal, untracked } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { Observable } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { MarketplaceApi, MiCompra } from '../marketplace/marketplace.api';
import { tm } from '../marketplace/marketplace.textos';
import { ESTADO_ORDEN_TEXTOS } from '../logistica/logistica.textos';
import { ESTADOS_CANCELABLES, EnviosApi } from '../logistica/envios.api';
import { CANAL_LABELS, ESTADOS_EN_ORDEN, ESTADO_LABELS, EstadoPedido, PedidoFicha, PedidosApi, formatImporte } from './pedidos.api';

/** Desde cada estado, a cuál se suele pasar después (botón principal de gestión). [PROVISIONAL · PI-12] */
const SIGUIENTE: Partial<Record<EstadoPedido, EstadoPedido>> = {
  en_preparacion: 'preparado',
  preparado: 'enviado',
  enviado: 'en_reparto',
  en_reparto: 'recibido',
};

/**
 * Detalle de un pedido (HU-11, RF-18, RF-26): artículos con importes, dirección de entrega,
 * estado actual y el recorrido por los estados. El cliente solo ve lo suyo (GET /mis-pedidos/{id});
 * gestión además puede avanzar el estado, marcar incidencia o cancelarlo.
 * El contrato aún no da la fecha de cada cambio de estado ni los envíos del pedido: el recorrido
 * se deduce del estado actual y el envío se consulta en el seguimiento público. [PROVISIONAL]
 */
@Component({
  selector: 'app-pedido-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './pedido.page.html',
  styleUrls: ['../../shared/controles.css', './pedidos.css', './pedido.page.css'],
})
export class PedidoPage {
  /** Viene de la ruta /pedidos/:id. */
  readonly id = input.required<string>();

  protected readonly auth = inject(AuthService);
  protected readonly viewport = inject(Viewport);
  private readonly api = inject(PedidosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly gestion = this.auth.hasPermission('pedidos.pedidos_ver');
  protected readonly canModify = this.auth.hasPermission('pedidos.pedidos_modificar');
  protected readonly canCancel = this.auth.hasPermission('pedidos.pedidos_dar_baja');
  protected readonly estadoLabel = ESTADO_LABELS;
  protected readonly canalLabel = CANAL_LABELS;
  protected readonly importe = formatImporte;
  protected readonly tm = tm;
  protected readonly estadoOrden = ESTADO_ORDEN_TEXTOS;
  private readonly marketplace = inject(MarketplaceApi);
  private readonly envios = inject(EnviosApi);
  protected readonly canBuy = this.auth.hasPermission('marketplace.comprar');
  /** La compra del Marketplace con su devolución, si este pedido es una (RF-73, RF-144). [PROVISIONAL · PI-112] */
  protected readonly compra = signal<MiCompra | null>(null);
  protected readonly motivoDevolucion = signal('');
  protected readonly devolucionError = signal<string | null>(null);
  protected readonly devolviendo = signal(false);
  /** El cliente cancela el envío de su compra (RF-74, §7.3). [PROVISIONAL · PI-112] */
  protected readonly puedeCancelarMio = this.auth.hasPermission('envios.mis_envios_cancelar_devolver');
  protected readonly motivoCancelacion = signal('');
  protected readonly cancelacionError = signal<string | null>(null);
  protected readonly cancelandoMio = signal(false);
  protected readonly cancelableMio = computed(() => {
    const e = this.compra()?.estado_envio;
    return this.puedeCancelarMio && !!e && ESTADOS_CANCELABLES.includes(e);
  });

  protected readonly pedido = signal<PedidoFicha | null>(null);
  protected readonly error = signal<string | null>(null);
  protected readonly actionError = signal<string | null>(null);
  protected readonly busy = signal(false);
  protected readonly cancelling = signal(false);
  protected readonly motivo = signal('');
  protected readonly toast = signal<string | null>(null);

  /** Recorrido: estados hechos, el actual y los que faltan. Incidencia y cancelación se marcan aparte. */
  protected readonly steps = computed(() => {
    const p = this.pedido();
    if (!p) return [];
    const i = ESTADOS_EN_ORDEN.indexOf(p.estado);
    return ESTADOS_EN_ORDEN.map((e, n) => ({
      code: e,
      label: ESTADO_LABELS[e],
      state: i < 0 ? 'todo' : n < i ? 'done' : n === i ? 'now' : 'todo',
    }));
  });
  /** Los pedidos del Marketplace siguen a su envío (PI-12): su estado no se avanza a mano. */
  protected readonly next = computed(() => {
    const p = this.pedido();
    return p && p.canal !== 'marketplace' ? (SIGUIENTE[p.estado] ?? null) : null;
  });
  protected readonly cancellable = computed(() => {
    const e = this.pedido()?.estado;
    return !!e && e !== 'recibido' && e !== 'cancelado';
  });

  constructor() {
    effect(() => {
      const id = this.id();
      untracked(() => this.load(id));
    });
    // El estado del pedido lo mueve Logística (PI-12, ADR-0023): mientras el pedido sigue abierto
    // y la ventana se ve, se vuelve a pedir cada 30 s y al volver a la ventana, como la campana
    // de avisos. [PROVISIONAL · RNF-12] hasta escuchar el WebSocket /eventos.
    const refrescar = () => {
      const e = this.pedido()?.estado;
      if (document.visibilityState === 'visible' && e && e !== 'recibido' && e !== 'cancelado') {
        this.load(this.id());
      }
    };
    const reloj = setInterval(refrescar, 30_000);
    document.addEventListener('visibilitychange', refrescar);
    inject(DestroyRef).onDestroy(() => {
      clearInterval(reloj);
      document.removeEventListener('visibilitychange', refrescar);
    });
  }

  private load(id: string): void {
    this.error.set(null);
    (this.gestion ? this.api.get(id) : this.api.mineOne(id)).subscribe({
      next: (p) => {
        this.pedido.set(p);
        if (!this.gestion && this.canBuy && p.canal === 'marketplace') this.loadCompra(p.id);
      },
      error: (e) => this.error.set(toApiError(e).title),
    });
  }

  private loadCompra(pedidoId: string): void {
    this.marketplace.misCompras({ tam: 200 }).subscribe({
      next: (r) => this.compra.set(r.datos.find((c) => c.pedido_id === pedidoId) ?? null),
      error: () => this.compra.set(null),
    });
  }

  protected devolver(): void {
    const c = this.compra();
    if (!c) return;
    this.devolviendo.set(true);
    this.devolucionError.set(null);
    this.marketplace.devolver(c.pedido_id, this.motivoDevolucion().trim() || null).subscribe({
      next: () => {
        this.devolviendo.set(false);
        this.motivoDevolucion.set('');
        this.flash(tm('devolucion.pedida'));
        this.loadCompra(c.pedido_id);
      },
      error: (e) => {
        this.devolviendo.set(false);
        this.devolucionError.set(toApiError(e).title);
      },
    });
  }

  protected cancelarMio(): void {
    const c = this.compra();
    if (!c) return;
    this.cancelandoMio.set(true);
    this.cancelacionError.set(null);
    this.envios.cancelarMiEnvio(c.pedido_id, this.motivoCancelacion().trim() || null).subscribe({
      next: (r) => {
        this.cancelandoMio.set(false);
        this.motivoCancelacion.set('');
        this.flash(tm(r.durante_reparto ? 'cancelacion.hecha_reparto' : 'cancelacion.hecha'));
        this.load(this.id());
      },
      error: (e) => {
        this.cancelandoMio.set(false);
        this.cancelacionError.set(toApiError(e).title);
      },
    });
  }

  protected advance(estado: EstadoPedido): void {
    this.run(this.api.setEstado(this.id(), estado), `Pedido ${ESTADO_LABELS[estado].toLowerCase()}`);
  }

  protected confirmCancel(): void {
    const m = this.motivo().trim();
    if (!m) {
      this.actionError.set('Indica el motivo de la cancelación');
      return;
    }
    this.run(this.api.cancel(this.id(), m), 'Pedido cancelado', () => this.cancelling.set(false));
  }

  private run(req: Observable<unknown>, done: string, after?: () => void): void {
    this.busy.set(true);
    this.actionError.set(null);
    req.subscribe({
      next: () => {
        this.busy.set(false);
        after?.();
        this.flash(done);
        this.load(this.id());
      },
      error: (e) => {
        this.busy.set(false);
        this.actionError.set(toApiError(e).title);
      },
    });
  }

  private flash(text: string): void {
    this.toast.set(text);
    setTimeout(() => this.toast() === text && this.toast.set(null), 3000);
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
