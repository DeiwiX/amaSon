import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, DestroyRef, ElementRef, computed, inject, signal, viewChild } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { prepararFoto } from './foto-justificante';
import { HojaEntrega, ResultadoHoja } from './hoja-entrega';
import { RepartoApi } from './reparto.api';
import {
  AccionEscaneo,
  AccionPantalla,
  LecturaHecha,
  MiRuta,
  NOMBRE_ACCION,
  NOMBRE_ESTADO,
  NOMBRE_RESULTADO,
  PATRON_QR,
  PeticionLectura,
  ResultadoFallido,
  fichaDeBulto,
  normalizarCodigo,
  accionesPosibles,
} from './reparto.models';

/** API de lectura de códigos del navegador; no existe en Safari ni en la app de macOS (WKWebView). */
interface DetectorCodigos {
  detect(fuente: HTMLVideoElement): Promise<{ rawValue: string }[]>;
}
type ConstructorDetector = new (opciones: { formats: string[] }) => DetectorCodigos;
/** Lee un código del fotograma actual del vídeo; `null` si no hay ninguno. */
type Lector = (v: HTMLVideoElement) => Promise<string | null>;

/** Ancho máximo del fotograma que se pasa a jsQR: basta para una etiqueta y no castiga portátiles modestos (RNF-03). */
const ANCHO_MAX_FOTOGRAMA = 640;

/**
 * Escaneo de bultos del repartidor (RF-21, RF-25, RF-49). Lo que se escanea es la etiqueta de
 * cada bulto (su QR, envios_paquete.codigo_qr), no el albarán (RF-18, RN-22).
 * Se puede leer con un lector de mano (teclea el código y pulsa Intro), con la cámara o escribiéndolo
 * a mano. La cámara usa BarcodeDetector si el navegador lo tiene y, si no (Safari, app de macOS),
 * jsQR, que solo se descarga al abrir la cámara.
 * «Consultar» solo enseña la ficha del bulto con los datos de la hoja de ruta: no registra nada.
 * [PROPUESTA] El backend aún no tiene `envios` ni `reparto`: responde el simulado.
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 * Entregar abre la hoja de entrega: quién recibe, documento y firma (como «Mi reparto» de feature/frontend).
 * [PROVISIONAL, PI-112] DNI y firma están pendientes de validación legal.
 */
@Component({
  selector: 'app-escaneo-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, HojaEntrega],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './escaneo.page.html',
  styleUrl: './escaneo.page.css',
})
export class EscaneoPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(RepartoApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly nombreAccion: Record<AccionPantalla, string> = { consultar: 'Consultar', ...NOMBRE_ACCION };
  protected readonly acciones = Object.keys(this.nombreAccion) as AccionPantalla[];
  protected readonly resultados = Object.keys(NOMBRE_RESULTADO) as ResultadoFallido[];
  protected readonly nombreResultado = NOMBRE_RESULTADO;
  protected readonly nombreEstado = NOMBRE_ESTADO;

  protected readonly ruta = signal<MiRuta | null>(null);
  protected readonly errorRuta = signal<string | null>(null);
  protected readonly accion = signal<AccionPantalla>('consultar');
  protected readonly codigo = signal('');
  protected readonly motivo = signal<ResultadoFallido>('ausente');
  protected readonly enviando = signal(false);
  protected readonly ultima = signal<LecturaHecha | null>(null);
  protected readonly lecturas = signal<LecturaHecha[]>([]);
  protected readonly camaraActiva = signal(false);
  protected readonly camaraDisponible = typeof navigator !== 'undefined' && !!navigator.mediaDevices?.getUserMedia;
  /** Código del último bulto leído; su ficha se recalcula sola cuando se recarga la ruta. */
  protected readonly codigoFicha = signal<string | null>(null);
  protected readonly ficha = computed(() => {
    const c = this.codigoFicha();
    return c ? fichaDeBulto(this.ruta(), c) : null;
  });
  /** Acciones que se pueden hacer con el bulto de la ficha; la primera es la que toca ahora. */
  protected readonly accionesFicha = computed(() => {
    const f = this.ficha();
    return f ? accionesPosibles(f.bulto) : [];
  });
  /** Acción de la ficha que espera datos antes de registrarse: la hoja de entrega o el motivo del fallo. */
  protected readonly pendiente = signal<'entregar' | 'no_entregado' | null>(null);
  /** Error del servidor al confirmar desde la hoja de entrega (se enseña dentro de la hoja). */
  protected readonly errorHoja = signal<string | null>(null);
  /**
   * Foto del justificante de la entrega fallida, ya reducida (RF-136): va con el siguiente
   * «no entregado» y el servidor avisa a Flota.
   */
  protected readonly foto = signal<string | null>(null);
  protected readonly errorFoto = signal<string | null>(null);
  protected readonly preparandoFoto = signal(false);

  private readonly campo = viewChild<ElementRef<HTMLInputElement>>('campo');
  /** Última etiqueta vista por la cámara, para no leerla dos veces mientras sigue delante. */
  private vistaCamara = { codigo: '', visto: 0 };
  private readonly video = viewChild<ElementRef<HTMLVideoElement>>('video');
  private flujo: MediaStream | null = null;
  private temporizador: ReturnType<typeof setTimeout> | null = null;

  /** Bultos que salen a entregar hoy y cuántos están ya en la furgoneta. */
  protected readonly carga = computed(() => {
    const bultos = (this.ruta()?.paradas ?? []).flatMap((p) => p.bultos).filter((b) => b.accion === 'entregar');
    const fuera = ['preparado', 'enviado'];
    return { total: bultos.length, cargados: bultos.filter((b) => !fuera.includes(b.estado)).length, faltan: bultos.filter((b) => fuera.includes(b.estado)) };
  });

  constructor() {
    this.cargarRuta();
    inject(DestroyRef).onDestroy(() => this.pararCamara());
  }

  protected elegirAccion(a: AccionPantalla): void {
    this.accion.set(a);
    this.pendiente.set(null);
    // Al cambiar de modo, la etiqueta que sigue delante de la cámara se vuelve a leer en el modo nuevo.
    this.vistaCamara = { codigo: '', visto: 0 };
    this.enfocar();
  }

  protected usarCodigo(c: string): void {
    this.codigo.set(c);
    this.enfocar();
  }

  /** Un lector de mano escribe el código y pulsa Intro: el formulario se envía solo. */
  protected enviar(e?: Event): void {
    e?.preventDefault();
    const codigo = normalizarCodigo(this.codigo());
    if (!codigo || this.enviando()) return;
    const accion = this.accion();
    if (!PATRON_QR.test(codigo)) {
      this.codigoFicha.set(null);
      return this.apuntar(codigo, accion, false, 'El código no tiene el formato de una etiqueta de amaSón. Ejemplo: AMS-2038-01.');
    }
    if (codigo !== this.codigoFicha()) this.pendiente.set(null);
    this.codigoFicha.set(codigo);

    const f = fichaDeBulto(this.ruta(), codigo);
    if (accion === 'consultar') {
      return this.apuntar(codigo, accion, !!f, f ? `${this.nombreEstado[f.bulto.estado]} · parada ${f.parada.orden}` : 'Este bulto no está en tu hoja de ruta de hoy.');
    }
    // Entregar no se registra al escanear: se abre la hoja para el receptor, su documento y su firma.
    if (accion === 'entregar' && f && accionesPosibles(f.bulto).includes('entregar')) {
      this.codigo.set('');
      return this.abrirHoja();
    }
    this.registrar(codigo, accion);
  }

  /**
   * Botón de acción de la ficha. Cargar, recoger y vuelta al almacén se registran ya; entregar abre la
   * hoja de entrega y «no entregado» pide antes el motivo dentro de la propia ficha.
   */
  protected accionFicha(a: AccionEscaneo): void {
    const f = this.ficha();
    if (!f || this.enviando()) return;
    if (a === 'entregar') return this.abrirHoja();
    if (a === 'no_entregado') return this.pendiente.set(a);
    this.registrar(f.bulto.codigo_qr, a);
  }

  /** «Confirmar intento fallido» desde la ficha, con el motivo elegido. */
  protected confirmarFicha(e?: Event): void {
    e?.preventDefault();
    const f = this.ficha();
    if (f && this.pendiente() === 'no_entregado') this.registrar(f.bulto.codigo_qr, 'no_entregado', { resultado: this.motivo() });
  }

  protected cancelarFicha(): void {
    this.olvidarHasta(this.codigoFicha());
    this.pendiente.set(null);
    this.errorHoja.set(null);
    this.quitarFoto();
  }

  /** Foto elegida o hecha con la cámara del móvil para el intento fallido. */
  protected async elegirFoto(campo: HTMLInputElement): Promise<void> {
    const fichero = campo.files?.[0];
    campo.value = '';
    if (!fichero) return;
    this.errorFoto.set(null);
    this.preparandoFoto.set(true);
    try {
      this.foto.set(await prepararFoto(fichero));
    } catch (e) {
      this.foto.set(null);
      this.errorFoto.set(e instanceof Error ? e.message : 'No se ha podido leer la foto.');
    } finally {
      this.preparandoFoto.set(false);
    }
  }

  protected quitarFoto(): void {
    this.foto.set(null);
    this.errorFoto.set(null);
  }

  /**
   * Al cerrar la hoja o registrar, la etiqueta que sigue delante de la cámara cuenta como ya leída:
   * mientras la hoja estaba abierta no se miraba la cámara, y si no se volvería a abrir sola.
   */
  private olvidarHasta(codigo: string | null): void {
    if (codigo) this.vistaCamara = { codigo, visto: Date.now() };
  }

  /** Lo que devuelve la hoja: entrega con documento y firma, o intento fallido porque no firma (PI-53). */
  protected confirmarHoja(r: ResultadoHoja): void {
    const f = this.ficha();
    if (!f) return;
    this.errorHoja.set(null);
    if (r.tipo === 'entregar') this.registrar(f.bulto.codigo_qr, 'entregar', { receptor: r.receptor, ...(r.observaciones ? { observaciones: r.observaciones } : {}) });
    else this.registrar(f.bulto.codigo_qr, 'no_entregado', { resultado: 'sin_firma', observaciones: r.observaciones });
  }

  private abrirHoja(): void {
    this.errorHoja.set(null);
    this.pendiente.set('entregar');
  }

  /** Envía la lectura al servidor (RF-21, RF-25). Quien decide si se puede es el servidor. */
  private registrar(codigo: string, accion: AccionEscaneo, extra: Partial<PeticionLectura> = {}): void {
    if (this.enviando()) return;
    const peticion: PeticionLectura = { ...extra, codigo_qr: codigo, accion };
    if (accion === 'no_entregado' && !peticion.resultado) peticion.resultado = this.motivo();
    // La foto solo vale para una entrega fallida, no para una recogida (el servidor la rechazaría).
    const foto = accion === 'no_entregado' && fichaDeBulto(this.ruta(), codigo)?.parada.tipo === 'entrega' ? this.foto() : null;
    if (foto && !peticion.justificante) peticion.justificante = foto;
    const desdeHoja = this.pendiente() === 'entregar';

    this.enviando.set(true);
    this.api.registrarLectura(peticion).subscribe({
      next: (r) => {
        this.olvidarHasta(codigo);
        const intento = r.intento ? ` · intento ${r.intento} de 2` : '';
        const doc = r.documento ? ` · ${r.documento}` : '';
        const conFoto = peticion.justificante ? '. Foto del justificante guardada y Flota avisada' : '';
        this.apuntar(codigo, accion, true, `${this.nombreEstado[r.estado]}${intento}${doc}${r.aviso ? '. ' + r.aviso : ''}${conFoto}`);
        if (peticion.justificante) this.quitarFoto();
        this.pendiente.set(null);
        this.errorHoja.set(null);
        this.codigoFicha.set(codigo);
        this.cargarRuta();
      },
      error: (err: unknown) => {
        const mensaje = toApiError(err).title;
        this.apuntar(codigo, accion, false, mensaje);
        // Con la hoja abierta el error se enseña dentro; los datos escritos y la firma se conservan.
        if (desdeHoja) this.errorHoja.set(mensaje);
      },
    });
  }

  protected async alternarCamara(): Promise<void> {
    if (this.camaraActiva()) return this.pararCamara();
    try {
      // Un portátil no suele tener cámara trasera: se pide como preferencia y, si falla, cualquiera.
      this.flujo = await navigator.mediaDevices
        .getUserMedia({ video: { facingMode: { ideal: 'environment' } } })
        .catch(() => navigator.mediaDevices.getUserMedia({ video: true }));
      this.camaraActiva.set(true);
      await this.leerCamara();
    } catch {
      this.pararCamara();
      this.apuntar('—', this.accion(), false, 'No se ha podido abrir la cámara. Revisa el permiso o usa el lector de mano.');
    }
  }

  protected logout(): void {
    this.pararCamara();
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }

  private async leerCamara(): Promise<void> {
    const v = this.video()?.nativeElement;
    if (!v || !this.flujo) return;
    v.srcObject = this.flujo;
    await v.play().catch(() => undefined);
    const leer = await crearLector();
    // La misma etiqueta no se vuelve a leer mientras siga delante de la cámara (hasta 2 s sin verla).
    const paso = async () => {
      if (!this.camaraActiva()) return;
      // Con la hoja de entrega abierta no se lee nada: el repartidor está rellenando la entrega.
      const bruto = this.enviando() || this.pendiente() === 'entregar' ? null : await leer(v).catch(() => null);
      if (!this.camaraActiva()) return;
      const ahora = Date.now();
      const leidoAhora = bruto ? normalizarCodigo(bruto) : '';
      const repetido = !!leidoAhora && leidoAhora === this.vistaCamara.codigo && ahora - this.vistaCamara.visto < 2000;
      if (leidoAhora) this.vistaCamara = { codigo: leidoAhora, visto: ahora };
      const leido = repetido ? null : bruto;
      // Tras una lectura se espera un poco para no leer la misma etiqueta dos veces.
      if (leido) {
        this.codigo.set(leido);
        this.enviar();
        this.temporizador = setTimeout(paso, 1500);
      } else {
        this.temporizador = setTimeout(paso, 200);
      }
    };
    paso();
  }

  private pararCamara(): void {
    if (this.temporizador) clearTimeout(this.temporizador);
    this.flujo?.getTracks().forEach((t) => t.stop());
    const v = this.video()?.nativeElement;
    if (v) v.srcObject = null;
    this.flujo = null;
    this.camaraActiva.set(false);
  }

  private cargarRuta(): void {
    this.api.miRuta().subscribe({
      next: (r) => {
        this.ruta.set(r);
        this.errorRuta.set(null);
      },
      error: (err: unknown) => this.errorRuta.set(toApiError(err).title),
    });
  }

  private apuntar(codigo: string, accion: AccionPantalla, ok: boolean, mensaje: string): void {
    const lectura: LecturaHecha = { codigo, accion, ok, mensaje, momento: new Date() };
    this.ultima.set(lectura);
    this.lecturas.update((l) => [lectura, ...l].slice(0, 50));
    this.enviando.set(false);
    this.codigo.set('');
    pitido(ok);
    this.enfocar();
  }

  /** Deja el cursor en el código para el lector de mano. En el móvil o con la cámara no, para no sacar el teclado. */
  private enfocar(): void {
    if (this.viewport.mobile() || this.camaraActiva()) return;
    queueMicrotask(() => this.campo()?.nativeElement.focus());
  }
}

/** BarcodeDetector si existe; si no, jsQR sobre un canvas oculto (se carga solo aquí, con import dinámico). */
async function crearLector(): Promise<Lector> {
  const Detector = (window as unknown as { BarcodeDetector?: ConstructorDetector }).BarcodeDetector;
  if (Detector) {
    const detector = new Detector({ formats: ['qr_code', 'code_128'] });
    return async (v) => (await detector.detect(v))[0]?.rawValue ?? null;
  }
  const mod = await import('jsqr');
  const jsQR = (mod.default ?? mod) as unknown as typeof mod.default;
  const lienzo = document.createElement('canvas');
  const ctx = lienzo.getContext('2d', { willReadFrequently: true });
  return async (v) => {
    if (!ctx || !v.videoWidth || !v.videoHeight) return null;
    const escala = Math.min(1, ANCHO_MAX_FOTOGRAMA / v.videoWidth);
    const w = Math.round(v.videoWidth * escala);
    const h = Math.round(v.videoHeight * escala);
    if (lienzo.width !== w) lienzo.width = w;
    if (lienzo.height !== h) lienzo.height = h;
    ctx.drawImage(v, 0, 0, w, h);
    return jsQR(ctx.getImageData(0, 0, w, h).data, w, h, { inversionAttempts: 'dontInvert' })?.data || null;
  };
}

/** Pitido corto, como el de un lector: agudo si va bien, grave si no. Sin sonido si el navegador no deja. */
function pitido(ok: boolean): void {
  try {
    const Ctx = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!Ctx) return;
    const ctx = new Ctx();
    const osc = ctx.createOscillator();
    const vol = ctx.createGain();
    osc.frequency.value = ok ? 1320 : 220;
    vol.gain.value = 0.08;
    osc.connect(vol).connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + (ok ? 0.09 : 0.25));
    osc.onended = () => ctx.close();
  } catch {
    /* sin audio */
  }
}
