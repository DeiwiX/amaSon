import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { MarketplaceBarra } from '../marketplace/marketplace-barra';
import { formatImporte } from '../pedidos/pedidos.api';
import { Cotizacion, FichaEnvio, ParticularesApi, TipoPaquete } from './particulares.api';
import { te } from './particulares.textos';

/** Error de la API en una línea, con los campos que fallan. */
function mensaje(e: unknown): string {
  const err = toApiError(e);
  const campos = Object.values(err.fieldErrors).flat();
  return campos.length ? `${err.title}: ${campos.join(' · ')}` : err.title;
}

/**
 * Enviar un paquete (HU-87; RF-19, RF-24, RF-28; RL2 §3). Cualquiera cotiza sin cuenta; para contratar
 * hace falta la cuenta de cliente (envios.mis_envios_contratar). Recogida y entrega a domicilio. Precio
 * y fecha estimada [PROVISIONAL · PI-15, PI-31]; pago simulado [PROVISIONAL · PI-112, RNF-18].
 * [PROPUESTA · RL2]
 */
@Component({
  selector: 'app-enviar-page',
  imports: [RouterLink, Icon, MarketplaceBarra, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './enviar.page.html',
  styleUrl: './envios.css',
})
export class EnviarPage {
  private readonly api = inject(ParticularesApi);
  protected readonly auth = inject(AuthService);
  protected readonly t = te;
  protected readonly importe = formatImporte;

  protected readonly tipos = signal<TipoPaquete[]>([]);
  protected readonly tipo = signal('PAQ_PEQ');
  protected readonly peso = signal(1000);
  protected readonly cpOrigen = signal('');
  protected readonly cpDestino = signal('');
  protected readonly cotizacion = signal<Cotizacion | null>(null);
  protected readonly calculando = signal(false);
  protected readonly error = signal<string | null>(null);

  protected readonly destinatario = signal({ nombre: '', telefono: '', email: '' });
  protected readonly destino = signal({ linea1: '', linea2: '', localidad: '', provincia: '' });
  protected readonly recogida = signal({ linea1: '', linea2: '', localidad: '', provincia: '' });
  protected readonly contratando = signal(false);
  protected readonly hecho = signal<FichaEnvio | null>(null);

  protected readonly puedeContratar = computed(() => this.auth.hasPermission('envios.mis_envios_contratar'));
  protected readonly tipoActual = computed(() => this.tipos().find((x) => x.codigo === this.tipo()) ?? null);

  constructor() {
    this.api.tiposPaquete().subscribe({
      next: (t) => {
        this.tipos.set(t);
        if (t.length && !t.some((x) => x.codigo === this.tipo())) this.tipo.set(t[0].codigo);
      },
      error: (e) => this.error.set(mensaje(e)),
    });
  }

  protected cambio<T extends object>(s: { update(fn: (v: T) => T): void }, campo: keyof T, valor: string): void {
    s.update((v) => ({ ...v, [campo]: valor }));
  }

  protected setTipo(v: string): void {
    this.tipo.set(v);
    this.cotizacion.set(null);
  }

  protected setPeso(v: string): void {
    this.peso.set(Number(v) || 0);
    this.cotizacion.set(null);
  }

  protected setCp(cual: 'origen' | 'destino', v: string): void {
    (cual === 'origen' ? this.cpOrigen : this.cpDestino).set(v.trim());
    this.cotizacion.set(null);
  }

  protected cotizar(e?: Event): void {
    e?.preventDefault();
    if (this.calculando()) return;
    this.calculando.set(true);
    this.error.set(null);
    this.api
      .cotizar({ tipo_paquete: this.tipo(), peso_g: this.peso(), codigo_postal_origen: this.cpOrigen(), codigo_postal_destino: this.cpDestino() })
      .subscribe({
        next: (c) => {
          this.cotizacion.set(c);
          this.calculando.set(false);
        },
        error: (err) => {
          this.error.set(mensaje(err));
          this.calculando.set(false);
        },
      });
  }

  protected contratar(e: Event): void {
    e.preventDefault();
    if (this.contratando()) return;
    const r = this.recogida();
    const d = this.destino();
    const p = this.destinatario();
    this.contratando.set(true);
    this.error.set(null);
    this.api
      .contratar({
        tipo_paquete: this.tipo(),
        peso_g: this.peso(),
        recogida: r.linea1.trim()
          ? { linea1: r.linea1, linea2: r.linea2 || null, codigo_postal: this.cpOrigen(), localidad: r.localidad, provincia: r.provincia }
          : null,
        destinatario: { nombre: p.nombre, telefono: p.telefono || null, email: p.email || null },
        destino: { linea1: d.linea1, linea2: d.linea2 || null, codigo_postal: this.cpDestino(), localidad: d.localidad, provincia: d.provincia },
      })
      .subscribe({
        next: (f) => {
          this.hecho.set(f);
          this.contratando.set(false);
        },
        error: (err) => {
          this.error.set(mensaje(err));
          this.contratando.set(false);
        },
      });
  }

  protected pagar(): void {
    const h = this.hecho();
    if (!h) return;
    this.api.pagar(h.id).subscribe({ next: (f) => this.hecho.set(f), error: (err) => this.error.set(mensaje(err)) });
  }

  protected otro(): void {
    this.hecho.set(null);
    this.cotizacion.set(null);
  }
}
