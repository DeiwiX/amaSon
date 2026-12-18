import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { ClienteListado, PedidosApi } from '../pedidos/pedidos.api';
import { ClavesApi, CredencialApi, CredencialEmitida } from './claves-api.api';
import { ClaveEnviosDirectos, TEXTOS_ENVIOS_DIRECTOS } from './envios-directos.textos';

/**
 * Claves de la API para empresas (RF-147; envios.credenciales_api_gestionar): Logística las
 * emite a una empresa cliente con cuenta del portal, las ve y las revoca. La clave se enseña solo
 * al emitirla. [PROPUESTA · RL2] [PROVISIONAL · PI-121, PI-123]
 */
@Component({
  selector: 'app-claves-api-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './claves-api.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', '../pedidos/pedido-nuevo.page.css', '../logistica/logistica.css', './envios-directos.css'],
})
export class ClavesApiPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(ClavesApi);
  private readonly pedidos = inject(PedidosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveEnviosDirectos) => TEXTOS_ENVIOS_DIRECTOS[k];

  protected readonly claves = signal<CredencialApi[]>([]);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);
  protected readonly emitida = signal<CredencialEmitida | null>(null);
  protected readonly ocupado = signal(false);

  protected readonly busqueda = signal('');
  protected readonly resultados = signal<ClienteListado[]>([]);
  protected readonly cliente = signal<ClienteListado | null>(null);
  protected readonly nombre = signal('');
  /** Nombre de cada cliente ya visto, para la tabla. */
  private readonly nombres = signal<Record<string, string>>({});
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.cargar();
  }

  protected nombreCliente(id: string): string {
    return this.nombres()[id] ?? `#${id}`;
  }

  private cargar(): void {
    this.loading.set(true);
    this.api.listar().subscribe({
      next: (l) => {
        this.claves.set(l);
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }

  protected buscar(q: string): void {
    this.busqueda.set(q);
    clearTimeout(this.timer);
    if (q.trim().length < 2) {
      this.resultados.set([]);
      return;
    }
    this.timer = setTimeout(() => this.pedidos.clientes(q.trim()).subscribe({
      next: (p) => this.resultados.set(p.datos),
      error: (e) => this.error.set(toApiError(e).title),
    }), 250);
  }

  protected elegir(c: ClienteListado): void {
    this.cliente.set(c);
    this.resultados.set([]);
    this.nombres.update((n) => ({ ...n, [c.id]: `${c.nombre} ${c.apellidos ?? ''}`.trim() }));
  }

  protected emitir(): void {
    const c = this.cliente();
    if (!c || !this.nombre().trim() || this.ocupado()) return;
    this.ocupado.set(true);
    this.error.set(null);
    this.aviso.set(null);
    this.api.emitir(c.id, this.nombre().trim()).subscribe({
      next: (k) => {
        this.emitida.set(k);
        this.nombre.set('');
        this.ocupado.set(false);
        this.cargar();
      },
      error: (e) => {
        const err = toApiError(e);
        this.error.set(err.detail ?? err.title);
        this.ocupado.set(false);
      },
    });
  }

  protected revocar(k: CredencialApi): void {
    if (this.ocupado()) return;
    this.ocupado.set(true);
    this.error.set(null);
    this.api.revocar(k.id).subscribe({
      next: () => {
        this.aviso.set(this.t('claves.revocada_ok'));
        if (this.emitida()?.id === k.id) this.emitida.set(null);
        this.ocupado.set(false);
        this.cargar();
      },
      error: (e) => {
        const err = toApiError(e);
        this.error.set(err.detail ?? err.title);
        this.ocupado.set(false);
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
