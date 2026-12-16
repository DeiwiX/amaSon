import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { formatImporte } from '../pedidos/pedidos.api';
import { Envio, EstadoEnvio, ParticularesApi, SIGUIENTES_ENVIO } from './particulares.api';
import { ESTADO_ENVIO_TEXTOS, te } from './particulares.textos';

const TAM = 20;

/**
 * Bandeja de envíos de Logística (HU-39; envios.envios_ver y envios.envios_modificar): tabla como la de
 * Excel (RNF-01) con filtros y cambio de estado en la misma fila. Cada cambio avisa al cliente
 * [PROVISIONAL · PI-122]; una incidencia pide nota. [PROPUESTA · RL2]
 */
@Component({
  selector: 'app-bandeja-envios-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './bandeja-envios.page.html',
  styleUrls: ['../pedidos/pedidos.css', '../logistica/logistica.css', './bandeja.css'],
})
export class BandejaEnviosPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(ParticularesApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = te;
  protected readonly importe = formatImporte;
  protected readonly estadoTexto = ESTADO_ENVIO_TEXTOS;
  protected readonly estados = Object.entries(ESTADO_ENVIO_TEXTOS) as [EstadoEnvio, string][];
  protected readonly siguientes = SIGUIENTES_ENVIO;
  protected readonly puedeModificar = computed(() => this.auth.hasPermission('envios.envios_modificar'));

  protected readonly q = signal('');
  protected readonly estado = signal<EstadoEnvio | ''>('');
  protected readonly pagina = signal(1);
  protected readonly envios = signal<Envio[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly notas = signal<Record<string, string>>({});
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    this.api.envios({ q: this.q().trim(), estado: this.estado(), pagina: this.pagina(), tam: TAM }).subscribe({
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

  protected onSearch(v: string): void {
    this.q.set(v);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.pagina.set(1);
      this.load();
    }, 300);
  }

  protected setEstado(v: string): void {
    this.estado.set(v as EstadoEnvio | '');
    this.pagina.set(1);
    this.load();
  }

  protected goPage(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.load();
  }

  protected setNota(id: string, v: string): void {
    this.notas.update((n) => ({ ...n, [id]: v }));
  }

  protected avanzar(e: Envio, destino: string): void {
    if (!destino) return;
    const nota = this.notas()[e.id]?.trim() || null;
    this.api.cambiarEstado(e.id, destino as EstadoEnvio, nota).subscribe({
      next: (f) => this.envios.update((l) => l.map((x) => (x.id === f.id ? f : x))),
      error: (err) => {
        const a = toApiError(err);
        const campos = Object.values(a.fieldErrors).flat();
        this.error.set(campos.length ? `${a.title}: ${campos.join(' · ')}` : a.title);
        this.load();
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
