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
import { Cotizacion, DireccionEnvio, EnviosDirectosApi, TipoPaquete, importeTexto } from './envios-directos.api';
import { ClaveEnviosDirectos, TEXTOS_ENVIOS_DIRECTOS } from './envios-directos.textos';

type CampoDireccion = keyof DireccionEnvio;

function direccionVacia(): DireccionEnvio {
  return { destinatario: '', linea1: '', linea2: '', codigo_postal: '', localidad: '', provincia: '', pais: 'ES' };
}

/**
 * «Enviar un paquete» (RF-145, PI-124): el cliente elige el tipo de paquete, el peso y las dimensiones, dice dónde
 * recogerlo y a quién va, ve el precio del tramo vigente y la fecha estimada y lo contrata. El envío
 * queda pendiente de pago y no se recoge hasta pagarlo (pago ficticio, PI-112). [PROPUESTA · RL2]
 */
@Component({
  selector: 'app-nuevo-envio-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './nuevo-envio.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', '../pedidos/pedido-nuevo.page.css', './envios-directos.css'],
})
export class NuevoEnvioPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(EnviosDirectosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveEnviosDirectos) => TEXTOS_ENVIOS_DIRECTOS[k];
  protected readonly importe = importeTexto;

  protected readonly tipos = signal<TipoPaquete[]>([]);
  protected readonly tipo = signal('');
  protected readonly peso = signal('');
  /** En centímetros, como se escriben; al servidor van en milímetros. */
  protected readonly largo = signal('');
  protected readonly ancho = signal('');
  protected readonly alto = signal('');
  /** Sin otra dirección, se recoge en la preferida de la ficha del cliente. */
  protected readonly otraRecogida = signal(false);
  protected readonly recogida = signal<DireccionEnvio>(direccionVacia());
  protected readonly recogidaTelefono = signal('');
  protected readonly destino = signal<DireccionEnvio>(direccionVacia());
  protected readonly destinoTelefono = signal('');
  protected readonly destinoEmail = signal('');
  /** Código postal de recogida solo para calcular el precio cuando se recoge en la ficha. */
  protected readonly cpFicha = signal('');

  protected readonly cotizacion = signal<Cotizacion | null>(null);
  protected readonly error = signal<string | null>(null);
  protected readonly erroresCampo = signal<Record<string, string[]>>({});
  protected readonly enviando = signal(false);

  protected readonly cpOrigen = computed(() => (this.otraRecogida() ? this.recogida().codigo_postal : this.cpFicha()).trim());
  protected readonly pesoG = computed(() => Number(this.peso()));
  protected readonly medidas = computed(() => {
    const mm = (cm: string) => Math.round(Number(cm) * 10);
    return { largo_mm: mm(this.largo()), ancho_mm: mm(this.ancho()), alto_mm: mm(this.alto()) };
  });
  protected readonly listoParaCotizar = computed(() => !!this.tipo() && this.pesoG() > 0 && Object.values(this.medidas()).every((m) => m > 0) && !!this.cpOrigen() && !!this.destino().codigo_postal.trim());

  constructor() {
    this.api.tiposPaquete().subscribe({
      next: (t) => this.tipos.set(t.filter((x) => x.estado === 'alta')),
      error: (e) => this.error.set(toApiError(e).title),
    });
  }

  protected err(campo: string): string | null {
    return this.erroresCampo()[campo]?.[0] ?? null;
  }

  protected setRecogida(campo: CampoDireccion, valor: string): void {
    this.recogida.update((d) => ({ ...d, [campo]: valor }));
    this.cotizacion.set(null);
  }

  protected setDestino(campo: CampoDireccion, valor: string): void {
    this.destino.update((d) => ({ ...d, [campo]: valor }));
    if (campo === 'codigo_postal' || campo === 'pais') this.cotizacion.set(null);
  }

  protected cambio(): void {
    this.cotizacion.set(null);
  }

  protected cotizar(): void {
    this.error.set(null);
    this.erroresCampo.set({});
    if (!this.cpOrigen()) {
      this.error.set(this.t('nuevo.cp_origen_falta'));
      return;
    }
    this.api.cotizar({
      tipo_paquete: this.tipo(), peso_g: this.pesoG(), ...this.medidas(), codigo_postal_origen: this.cpOrigen(),
      codigo_postal_destino: this.destino().codigo_postal.trim(), pais_destino: this.destino().pais || 'ES',
    }).subscribe({
      next: (c) => this.cotizacion.set(c),
      error: (e) => this.fallo(e),
    });
  }

  protected contratar(): void {
    if (this.enviando()) return;
    this.enviando.set(true);
    this.error.set(null);
    this.erroresCampo.set({});
    const limpia = (d: DireccionEnvio): DireccionEnvio => ({ ...d, linea2: d.linea2?.trim() || null, pais: d.pais?.trim() || 'ES' });
    this.api.contratar({
      tipo_paquete: this.tipo(), peso_g: this.pesoG(), ...this.medidas(),
      recogida: this.otraRecogida() ? limpia(this.recogida()) : null,
      recogida_telefono: this.otraRecogida() ? this.recogidaTelefono().trim() || null : null,
      destino: limpia(this.destino()),
      destinatario_telefono: this.destinoTelefono().trim() || null,
      destinatario_email: this.destinoEmail().trim() || null,
    }).subscribe({
      next: (f) => this.router.navigate(['/mis-envios', f.id], { queryParams: { nuevo: 1 } }),
      error: (e) => {
        this.enviando.set(false);
        this.fallo(e);
      },
    });
  }

  private fallo(e: unknown): void {
    const err = toApiError(e);
    this.erroresCampo.set(err.fieldErrors);
    this.error.set(err.detail ?? err.title);
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
