import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { EnviosApi, EstadoOrden, OrdenFicha, OrdenListado, TipoOrden } from './envios.api';
import { PedidoPuntosForm } from './pedido-puntos.form';
import { ClaveLogistica, ESTADO_ORDEN_TEXTOS, ORIGEN_TEXTOS, TEXTOS_LOGISTICA, TIPO_ORDEN_TEXTOS } from './logistica.textos';

const TAM = 20;

/**
 * Bandeja de Logística (RF-143, RL2 §4; envios.ordenes_ver): las órdenes de envío que crea el
 * Marketplace, entregas y devoluciones, en una tabla como la de Excel (RNF-01) con filtro por tipo,
 * estado y búsqueda.
 */
@Component({
  selector: 'app-ordenes-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, PedidoPuntosForm],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './ordenes.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './logistica.css'],
})
export class OrdenesPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(EnviosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveLogistica) => TEXTOS_LOGISTICA[k];
  protected readonly estadoTexto = ESTADO_ORDEN_TEXTOS;
  protected readonly origenTexto = ORIGEN_TEXTOS;
  protected readonly tipoTexto = TIPO_ORDEN_TEXTOS;
  protected readonly estados = Object.entries(ESTADO_ORDEN_TEXTOS) as [EstadoOrden, string][];
  protected readonly tipos = Object.entries(TIPO_ORDEN_TEXTOS) as [TipoOrden, string][];

  protected readonly q = signal('');
  protected readonly tipo = signal<TipoOrden | ''>('');
  protected readonly estado = signal<EstadoOrden | ''>('');
  protected readonly pagina = signal(1);
  protected readonly ordenes = signal<OrdenListado[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  protected readonly anyFilter = computed(() => !!(this.q() || this.estado() || this.tipo()));

  /** Pedido entre dos puntos de entrega (bloque 2 de la hoja; envios.envios_crear). */
  protected readonly puedeCrear = this.auth.hasPermission('envios.envios_crear');
  protected readonly nuevoPedido = signal(false);

  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    this.api.ordenes({ q: this.q().trim(), tipo: this.tipo(), estado: this.estado(), pagina: this.pagina(), tam: TAM }).subscribe({
      next: (p) => {
        this.ordenes.set(p.datos);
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
    this.timer = setTimeout(() => this.reload(), 300);
  }

  protected setTipo(value: string): void {
    this.tipo.set(value as TipoOrden | '');
    this.reload();
  }

  protected setEstado(value: string): void {
    this.estado.set(value as EstadoOrden | '');
    this.reload();
  }

  protected clear(): void {
    this.q.set('');
    this.tipo.set('');
    this.estado.set('');
    this.reload();
  }

  protected goPage(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.load();
  }

  protected pedidoCreado(o: OrdenFicha): void {
    this.nuevoPedido.set(false);
    this.router.navigate(['/logistica/ordenes', o.id]);
  }

  protected open(o: OrdenListado): void {
    this.router.navigate(['/logistica/ordenes', o.id]);
  }

  private reload(): void {
    this.pagina.set(1);
    this.load();
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
