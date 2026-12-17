import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, WritableSignal, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { tm } from '../marketplace/marketplace.textos';
import { PackageService } from '../package/package.service';
import {
  CANAL_LABELS,
  Canal,
  ESTADO_LABELS,
  EstadoPedido,
  FiltroPedidos,
  PedidoListado,
  PedidosApi,
  formatImporte,
} from './pedidos.api';

const TAM = 20;

/**
 * Pedidos. Con `pedidos.pedidos_ver` (gestión) busca entre todos por número, cliente, fecha,
 * estado y canal (HU-12, RF-26). Con `pedidos.mis_pedidos_ver` (cliente) ve solo los suyos,
 * más recientes primero, con filtro por estado y fecha (HU-10, RF-70). Filtros combinables (RNF-01).
 */
@Component({
  selector: 'app-pedidos-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './pedidos.page.html',
  styleUrls: ['../../shared/controles.css', './pedidos.css'],
})
export class PedidosPage {
  protected readonly auth = inject(AuthService);
  protected readonly viewport = inject(Viewport);
  private readonly api = inject(PedidosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  /** Gestión ve todos; el cliente, solo los suyos. */
  protected readonly gestion = this.auth.hasPermission('pedidos.pedidos_ver');
  protected readonly canCreate = this.auth.hasPermission('pedidos.pedidos_crear');
  protected readonly canBuy = this.auth.hasPermission('marketplace.comprar');
  protected readonly tm = tm;
  protected readonly estados = Object.entries(ESTADO_LABELS) as [EstadoPedido, string][];
  protected readonly canales = Object.entries(CANAL_LABELS) as [Canal, string][];
  protected readonly estadoLabel = ESTADO_LABELS;
  protected readonly canalLabel = CANAL_LABELS;
  protected readonly importe = formatImporte;

  protected readonly buscar = signal('');
  protected readonly estado = signal<EstadoPedido | ''>('');
  protected readonly canal = signal<Canal | ''>('');
  protected readonly desde = signal('');
  protected readonly hasta = signal('');
  protected readonly pagina = signal(1);

  protected readonly pedidos = signal<PedidoListado[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly fieldErrors = signal<Record<string, string[]>>({});

  /** El listado del cliente solo filtra por estado en el servidor; la fecha se filtra aquí. */
  protected readonly shown = computed(() => {
    if (this.gestion) return this.pedidos();
    const d = this.desde(), h = this.hasta();
    return this.pedidos().filter((p) => (!d || p.momento.slice(0, 10) >= d) && (!h || p.momento.slice(0, 10) <= h));
  });
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  protected readonly dateError = computed(() =>
    this.desde() && this.hasta() && this.desde() > this.hasta() ? 'La fecha final es anterior a la inicial' : null,
  );
  protected readonly anyFilter = computed(() => !!(this.buscar() || this.estado() || this.canal() || this.desde() || this.hasta()));

  private searchTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.load();
  }

  protected load(): void {
    if (this.dateError()) return;
    this.loading.set(true);
    this.error.set(null);
    const req = this.gestion
      ? this.api.list(this.filtro())
      : this.api.mine({ estado: this.estado(), pagina: this.pagina(), tam: 200 });
    req.subscribe({
      next: (p) => {
        this.pedidos.set(p.datos);
        this.total.set(p.total);
        this.fieldErrors.set({});
        this.loading.set(false);
      },
      error: (e) => {
        const err = toApiError(e);
        this.fieldErrors.set(err.fieldErrors);
        this.error.set(err.title);
        this.loading.set(false);
      },
    });
  }

  private filtro(): FiltroPedidos {
    return {
      buscar: this.buscar().trim(), estado: this.estado(), canal: this.canal(),
      desde: this.desde(), hasta: this.hasta(), pagina: this.pagina(), tam: TAM,
    };
  }

  protected onSearch(value: string): void {
    this.buscar.set(value);
    clearTimeout(this.searchTimer);
    this.searchTimer = setTimeout(() => this.reload(), 300);
  }

  /** Cambia un filtro y vuelve a la primera página. */
  protected set(f: 'estado' | 'canal' | 'desde' | 'hasta', value: string): void {
    ({ estado: this.estado, canal: this.canal, desde: this.desde, hasta: this.hasta }[f] as WritableSignal<string>).set(value);
    // La fecha del cliente se filtra en el navegador: no hace falta pedir de nuevo.
    if (this.gestion || f === 'estado') this.reload();
  }

  protected clear(): void {
    this.buscar.set('');
    this.estado.set('');
    this.canal.set('');
    this.desde.set('');
    this.hasta.set('');
    this.reload();
  }

  protected goPage(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.load();
  }

  protected open(p: PedidoListado): void {
    this.router.navigate(['/pedidos', p.id]);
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
