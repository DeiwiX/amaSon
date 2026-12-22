import { DatePipe, DecimalPipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { ESTADO_ORDEN_TEXTOS } from '../logistica/logistica.textos';
import { PackageService } from '../package/package.service';
import { EnviosDirectosApi, FichaEnvioDirecto, importeTexto } from './envios-directos.api';
import { ClaveEnviosDirectos, TEXTOS_ENVIOS_DIRECTOS } from './envios-directos.textos';

/**
 * Ficha de un envío directo del cliente (RF-145): datos, código de seguimiento, pago ficticio
 * (PI-112), cancelación antes de la recogida e historial sin notas internas. [PROPUESTA · RL2]
 */
@Component({
  selector: 'app-mi-envio-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, DecimalPipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mi-envio.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', '../logistica/logistica.css', './envios-directos.css'],
})
export class MiEnvioPage {
  /** Parámetro de la ruta. */
  readonly id = input.required<string>();
  /** `?nuevo=1` al llegar desde «Enviar un paquete». */
  readonly nuevo = input<string | undefined>();

  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(EnviosDirectosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveEnviosDirectos) => TEXTOS_ENVIOS_DIRECTOS[k];
  protected readonly estadoTexto = ESTADO_ORDEN_TEXTOS;
  protected readonly importe = importeTexto;
  /** Nombre del tipo de paquete por su código (la lista es pública). */
  private readonly nombresTipo = signal<Record<string, string>>({});
  protected readonly nombreTipo = (codigo: string | null) => (codigo ? this.nombresTipo()[codigo] ?? codigo : '—');

  protected readonly envio = signal<FichaEnvioDirecto | null>(null);
  protected readonly error = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);
  protected readonly ocupado = signal(false);
  protected readonly motivo = signal('');

  /** Consultar no es contratar (QA-37): pagar pide contratar y cancelar su propio permiso (RN-10). */
  private readonly puedePagar = this.auth.hasPermission('envios.mis_envios_contratar');
  private readonly puedeCancelar = this.auth.hasPermission('envios.mis_envios_cancelar_devolver');
  protected readonly cancelable = computed(() => {
    const e = this.envio();
    return this.puedeCancelar && !!e && (e.estado === 'recibida' || e.estado === 'recogida_pendiente');
  });
  protected readonly pagable = computed(() => {
    const e = this.envio();
    return this.puedePagar && !!e && !e.pagado && e.estado !== 'cancelada';
  });
  protected readonly historial = computed(() => [...(this.envio()?.eventos ?? [])].reverse());

  constructor() {
    this.api.tiposPaquete().subscribe({ next: (t) => this.nombresTipo.set(Object.fromEntries(t.map((x) => [x.codigo, x.nombre]))) });
    effect(() => {
      const id = this.id();
      this.api.miEnvio(id).subscribe({
        next: (f) => {
          this.envio.set(f);
          if (this.nuevo()) this.aviso.set(this.t('nuevo.contratado'));
        },
        error: (e) => this.error.set(toApiError(e).title),
      });
    });
  }

  protected pagar(): void {
    const e = this.envio();
    if (!e || this.ocupado()) return;
    this.hacer(this.api.pagar(e.id), this.t('envio.pago_ok'));
  }

  protected cancelar(): void {
    const e = this.envio();
    if (!e || this.ocupado()) return;
    this.hacer(this.api.cancelar(e.id, this.motivo().trim() || null), this.t('envio.cancelado_ok'));
  }

  private hacer(peticion: ReturnType<EnviosDirectosApi['pagar']>, ok: string): void {
    this.ocupado.set(true);
    this.error.set(null);
    this.aviso.set(null);
    peticion.subscribe({
      next: (f) => {
        this.envio.set(f);
        this.aviso.set(ok);
        this.ocupado.set(false);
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
