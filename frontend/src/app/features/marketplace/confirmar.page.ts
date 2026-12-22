import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, OnDestroy, OnInit, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { Icon } from '../../shared/icon';
import { PuntoDisponible } from '../puntos/puntos.api';
import { SelectorPunto } from '../puntos/selector-punto';
import { PackageService } from '../package/package.service';
import { formatImporte } from '../pedidos/pedidos.api';
import { CarritoService } from './carrito.service';
import { conIva } from './disponibilidad';
import { MarketplaceMarco } from './marketplace-marco';
import { CompraConfirmada, DireccionNueva, DireccionPostal, MarketplaceApi, MiDireccion, PagoIniciado, PeticionCompra } from './marketplace.api';
import { ClaveMarketplace, tm } from './marketplace.textos';

/**
 * Confirmar la compra (RF-142, RF-143; marketplace.comprar). Al confirmar, el servidor crea en la misma
 * operación el pedido comercial (canal «marketplace») y la orden de envío de Logística, y devuelve sus
 * números. Pago ficticio, sin pasarela ni datos de tarjeta (PI-112). [PROPUESTA · RL2]
 * El comprador elige entre su dirección y un punto de recogida (RF-63, RF-64), con el buscador de puntos
 * disponibles. [PROPUESTA]
 * A domicilio, elige una de sus direcciones guardadas o escribe una nueva, que el servidor guarda entre
 * las suyas (RF-142). El pago es simulado: elige el método y la pantalla muestra el cobro, sin pedir
 * ningún dato de tarjeta ni cobrar nada (PI-112). [PROVISIONAL · PI-112]
 * Con las pruebas de Redsys encendidas (PI-59), la tarjeta se paga en su página, en otra ventana, y esta
 * pregunta al servidor hasta que termina. Tampoco se cobra nada. [PROVISIONAL · PI-112]
 */

/** Métodos del pago simulado. Ninguno pide datos ni cobra nada (PI-112). */
export type MetodoPago = 'tarjeta' | 'bizum' | 'transferencia';

const TEXTO_METODO = {
  tarjeta: 'confirmar.metodo_tarjeta',
  bizum: 'confirmar.metodo_bizum',
  transferencia: 'confirmar.metodo_transferencia',
} as const satisfies Record<MetodoPago, ClaveMarketplace>;

/** Elección de dirección: el id de una guardada o «nueva». */
const NUEVA = 'nueva';
@Component({
  selector: 'app-confirmar-page',
  imports: [RouterLink, Icon, MarketplaceMarco, DatePipe, SelectorPunto],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './confirmar.page.html',
  styleUrls: ['../../shared/controles.css', './marketplace.css'],
})
export class ConfirmarPage implements OnInit, OnDestroy {
  private readonly api = inject(MarketplaceApi);
  private readonly packages = inject(PackageService);
  protected readonly carrito = inject(CarritoService);
  protected readonly t = tm;
  protected readonly importe = formatImporte;
  protected readonly unidad = (centimos: number) => formatImporte({ centimos, moneda: 'EUR' });
  protected readonly conIva = conIva;
  protected readonly total = computed(() => formatImporte({ centimos: this.carrito.totalCentimos(), moneda: 'EUR' }));

  protected readonly enviando = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly hecho = signal<CompraConfirmada | null>(null);
  /** A su dirección o a un punto de recogida (RF-64). */
  protected readonly modo = signal<'domicilio' | 'punto'>('domicilio');
  protected readonly punto = signal<PuntoDisponible | null>(null);
  protected readonly puntoConfirmado = signal<PuntoDisponible | null>(null);

  /** Direcciones guardadas del comprador (RF-142). */
  protected readonly direcciones = signal<MiDireccion[]>([]);
  protected readonly cargandoDirecciones = signal(true);
  /** Id de la dirección elegida, o «nueva». */
  protected readonly eleccion = signal<string>(NUEVA);
  protected readonly NUEVA = NUEVA;
  protected readonly nueva = signal<DireccionNueva>({ linea1: '', linea2: '', codigo_postal: '', localidad: '', provincia: '', pais: 'ES', predeterminada: false });
  protected readonly destinoConfirmado = signal<DireccionPostal | null>(null);

  /** Pago simulado (PI-112). */
  protected readonly metodo = signal<MetodoPago>('tarjeta');
  protected readonly metodos: MetodoPago[] = ['tarjeta', 'bizum', 'transferencia'];
  protected readonly pagando = signal(false);
  protected readonly metodoConfirmado = signal<MetodoPago | null>(null);
  /** Si la tarjeta pasa por las pruebas de Redsys (PI-59). */
  protected readonly redsys = signal(false);
  /** Pago abierto en Redsys, mientras se espera el resultado. */
  protected readonly pagoRedsys = signal<PagoIniciado | null>(null);
  private temporizador: ReturnType<typeof setTimeout> | null = null;

  ngOnInit(): void {
    // Sin respuesta (servidor antiguo), la tarjeta sigue siendo simulada.
    this.api.pasarela().subscribe({ next: (p) => this.redsys.set(p.redsys), error: () => undefined });
    this.api.misDirecciones().subscribe({
      next: (lista) => {
        this.direcciones.set(lista);
        this.eleccion.set((lista.find((d) => d.predeterminada) ?? lista[0])?.id ?? NUEVA);
        this.cargandoDirecciones.set(false);
      },
      // Sin lista (servidor antiguo o sin ficha): se puede escribir una nueva.
      error: () => this.cargandoDirecciones.set(false),
    });
  }

  ngOnDestroy(): void {
    this.dejarDeEsperar();
  }

  protected metodoTexto(m: MetodoPago): string {
    return this.t(m === 'tarjeta' && this.redsys() ? 'confirmar.metodo_redsys' : TEXTO_METODO[m]);
  }

  protected linea(d: DireccionPostal): string {
    return [d.linea1, d.linea2, `${d.codigo_postal} ${d.localidad}`, d.provincia].filter((x) => !!x && String(x).trim()).join(', ');
  }

  protected cambiarNueva(campo: keyof DireccionNueva, valor: string | boolean): void {
    this.nueva.update((n) => ({ ...n, [campo]: valor }));
  }

  /** Datos de la dirección nueva, o el aviso de lo que falta. */
  private direccionNueva(): DireccionNueva | string {
    const n = this.nueva();
    const limpio = (x: string | null | undefined) => (x ?? '').trim();
    if (!limpio(n.linea1) || !limpio(n.codigo_postal) || !limpio(n.localidad) || !limpio(n.provincia)) return this.t('confirmar.falta_direccion');
    if ((limpio(n.pais) || 'ES').toUpperCase() === 'ES' && !/^[0-9]{5}$/.test(limpio(n.codigo_postal))) return this.t('confirmar.cp_no_valido');
    return { linea1: limpio(n.linea1), linea2: limpio(n.linea2) || null, codigo_postal: limpio(n.codigo_postal), localidad: limpio(n.localidad), provincia: limpio(n.provincia), pais: (limpio(n.pais) || 'ES').toUpperCase(), predeterminada: !!n.predeterminada };
  }

  protected confirmar(): void {
    const lineas = this.carrito.lineas().map((l) => ({ articulo_id: l.articulo.id, cantidad: l.cantidad }));
    if (!lineas.length || this.enviando() || this.pagoRedsys()) return;
    const punto = this.modo() === 'punto' ? this.punto() : null;
    if (this.modo() === 'punto' && !punto) {
      this.error.set(this.t('confirmar.falta_punto'));
      return;
    }
    // A domicilio: una dirección guardada o una nueva. En un punto, la del pedido es la predeterminada.
    let direccion_entrega_id: string | null = null;
    let direccion_nueva: DireccionNueva | null = null;
    let destino: DireccionPostal | null = null;
    if (this.modo() === 'domicilio') {
      if (this.eleccion() === NUEVA) {
        const n = this.direccionNueva();
        if (typeof n === 'string') {
          this.error.set(n);
          return;
        }
        direccion_nueva = n;
        destino = n;
      } else {
        const d = this.direcciones().find((x) => x.id === this.eleccion());
        direccion_entrega_id = d?.id ?? null;
        destino = d?.direccion ?? null;
      }
    }
    this.enviando.set(true);
    this.error.set(null);
    const metodo = this.metodo();
    const peticion: PeticionCompra = { lineas, direccion_entrega_id, direccion_nueva, punto_recogida: punto?.codigo ?? null };
    const terminar = (r: CompraConfirmada) => {
      this.puntoConfirmado.set(punto);
      this.destinoConfirmado.set(destino);
      this.metodoConfirmado.set(metodo);
      this.hecho.set(r);
      this.carrito.vaciar();
      // Para que «Seguir un pedido» lo ofrezca sin tener que escribirlo.
      this.packages.remember(r.pedido_codigo);
      this.enviando.set(false);
    };
    if (metodo === 'tarjeta' && this.redsys()) {
      this.pagarConRedsys(peticion, terminar);
      return;
    }
    this.pagando.set(true);
    // Pago simulado: un instante de «procesando» y la compra se confirma (PI-112). No se cobra nada.
    this.temporizador = setTimeout(() => {
      this.temporizador = null;
      this.pagando.set(false);
      this.api.comprar(peticion).subscribe({ next: terminar, error: (e) => this.fallo(e) });
    }, PAUSA_PAGO_MS);
  }

  private fallo(e: unknown): void {
    const err = toApiError(e);
    const campos = Object.values(err.fieldErrors).flat();
    this.error.set(campos.length ? `${err.title}: ${campos.join(' · ')}` : err.title);
    this.enviando.set(false);
  }

  /** Abre la página de pago de Redsys en otra ventana y espera el resultado (PI-59). */
  private pagarConRedsys(peticion: PeticionCompra, terminar: (r: CompraConfirmada) => void): void {
    // La ventana se abre ya, dentro del clic: después, el navegador la bloquearía.
    const ventana = window.open('', '_blank');
    this.api.iniciarPago(peticion).subscribe({
      next: (pago) => {
        if (ventana) ventana.location.href = pago.url;
        this.pagoRedsys.set(pago);
        this.enviando.set(false);
        this.esperarPago(pago, terminar);
      },
      error: (e) => {
        ventana?.close();
        this.fallo(e);
      },
    });
  }

  private esperarPago(pago: PagoIniciado, terminar: (r: CompraConfirmada) => void): void {
    this.temporizador = setTimeout(() => {
      this.api.estadoPago(pago.referencia).subscribe({
        next: (r) => {
          if (this.pagoRedsys() !== pago) return;
          if (r.estado === 'pendiente') {
            this.esperarPago(pago, terminar);
            return;
          }
          this.pagoRedsys.set(null);
          if (r.compra) terminar(r.compra);
          else if (r.estado === 'denegado') this.error.set(this.t('confirmar.redsys_denegado'));
          else this.error.set([this.t('confirmar.redsys_sin_pedido'), r.motivo].filter(Boolean).join(' '));
        },
        // Un corte de red no anula el pago: se sigue preguntando.
        error: () => {
          if (this.pagoRedsys() === pago) this.esperarPago(pago, terminar);
        },
      });
    }, ESPERA_PAGO_MS);
  }

  protected dejarDeEsperar(): void {
    if (this.temporizador) clearTimeout(this.temporizador);
    this.pagoRedsys.set(null);
  }
}

/** Cada cuánto se pregunta por un pago abierto en Redsys. */
export const ESPERA_PAGO_MS = 3000;

/** Lo que tarda el pago simulado en «procesarse». */
export const PAUSA_PAGO_MS = 900;
