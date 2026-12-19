import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { ESTADO_ORDEN_TEXTOS } from '../logistica/logistica.textos';
import { PackageService } from '../package/package.service';
import { EnvioDirecto, EnviosDirectosApi, importeTexto } from './envios-directos.api';
import { ClaveEnviosDirectos, TEXTOS_ENVIOS_DIRECTOS } from './envios-directos.textos';

const TAM = 20;

/**
 * «Mis envíos» (RF-145; envios.mis_envios_ver, ámbito propio, como el servidor): los paquetes que
 * el cliente manda sin compra en el Marketplace, con su estado y si están pagados. «Enviar un
 * paquete» solo sale con envios.mis_envios_contratar (QA-37). [PROPUESTA · RL2]
 */
@Component({
  selector: 'app-mis-envios-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mis-envios.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', '../logistica/logistica.css'],
})
export class MisEnviosPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(EnviosDirectosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveEnviosDirectos) => TEXTOS_ENVIOS_DIRECTOS[k];
  protected readonly puedeContratar = this.auth.hasPermission('envios.mis_envios_contratar');
  protected readonly estadoTexto = ESTADO_ORDEN_TEXTOS;
  protected readonly importe = importeTexto;
  /** Nombre del tipo de paquete por su código (la lista es pública). */
  private readonly nombresTipo = signal<Record<string, string>>({});
  protected readonly nombreTipo = (codigo: string | null) => (codigo ? this.nombresTipo()[codigo] ?? codigo : '—');

  protected readonly pagina = signal(1);
  protected readonly envios = signal<EnvioDirecto[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));

  constructor() {
    this.api.tiposPaquete().subscribe({ next: (t) => this.nombresTipo.set(Object.fromEntries(t.map((x) => [x.codigo, x.nombre]))) });
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    this.api.misEnvios(this.pagina(), TAM).subscribe({
      next: (p) => {
        this.envios.set(p.datos);
        this.total.set(p.total);
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }

  protected goPage(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.load();
  }

  protected open(e: EnvioDirecto): void {
    this.router.navigate(['/mis-envios', e.id]);
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
