import { ChangeDetectionStrategy, Component, OnDestroy, computed, effect, inject, input, output, signal, untracked } from '@angular/core';
import { DomSanitizer, SafeResourceUrl } from '@angular/platform-browser';
import { Observable, firstValueFrom } from 'rxjs';
import { toApiError } from '../../../core/api/api-error';
import { NgTemplateOutlet } from '@angular/common';
import { Icon } from '../../../shared/icon';
import { DocsApi, formatTamano } from '../docs.api';
import { ClaseVista, EDITABLES, claseDe, tipoSeguro } from './clase';
import { HojaExcel, LibroExcel, calculadora, deSerie, guardarExcel, leerExcel, letraColumna, numeroATexto, ref } from './excel';
import { escribirCsv, escribirTexto, leerCsv, leerTexto, separadorCsv } from './texto';
import { DocumentoWord, ParrafoWord, guardarWord, leerWord, sePuedeQuitar } from './word';
import { VisorPdf } from './visor-pdf';

/** Lo que el visor necesita del documento. */
export interface DocVisor {
  id: string;
  nombre: string;
  tipo_mime: string;
  version_actual: number;
  tamano_bytes: number;
}

/** Hasta aquí se abren dentro de la app Word, Excel y texto (RNF-03); lo más grande, se descarga. */
const MAX_ANALIZAR = 30 * 1024 * 1024;
const MAX_EDITAR_TEXTO = 5 * 1024 * 1024;
/** Filas que se pintan de golpe; «Ver más filas» añade otras tantas (RNF-03). */
const FILAS_PASO = 200;

/**
 * Visor y editor de documentos dentro de la aplicación (PI-92, RF-02, RF-102). Enseña imágenes,
 * PDF, audio, vídeo y texto; Word y Excel se ven y se editan con un editor sencillo (decisión del
 * Product Owner del 16 dic 2026): Excel como tabla, celda a celda; Word, párrafo a párrafo; texto
 * y CSV, igual. Guardar nunca sobrescribe: sube una versión nueva y las anteriores se conservan
 * (RNF-08, RF-106). Solo edita quien puede modificar en el departamento de la carpeta (RF-108);
 * el servidor vuelve a comprobarlo (RNF-05).
 *
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-docs-visor',
  imports: [Icon, NgTemplateOutlet, VisorPdf],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './docs-visor.html',
  styleUrl: './docs-visor.css',
  host: { '(document:keydown.escape)': 'intentarCerrar()' },
})
export class DocsVisor implements OnDestroy {
  private readonly api = inject(DocsApi);
  private readonly sanitizer = inject(DomSanitizer);

  readonly doc = input.required<DocVisor>();
  /** Versión que se ve; sin ella, la actual. Las anteriores no se editan. */
  readonly version = input<number | undefined>(undefined);
  /** Quien mira puede modificar en el departamento de la carpeta. */
  readonly puedeEditar = input(false);
  /** Empieza ya en modo edición. */
  readonly editarAlAbrir = input(false);
  /**
   * De dónde se lee el fichero. Sin él, de la gestión documental (`/docs/documentos/{id}/contenido`);
   * «Mis documentos» del cliente lo lee de su zona (`/docs/mi-zona/archivos/{id}/contenido`, RF-150).
   */
  readonly origen = input<((id: string, version?: number) => Observable<Blob>) | null>(null);

  readonly cerrar = output<void>();
  readonly descargar = output<void>();
  /** Se ha guardado una versión nueva con este número. */
  readonly guardado = output<number>();

  protected readonly tamano = formatTamano;
  protected readonly letra = letraColumna;

  protected readonly clase = computed<ClaseVista>(() => claseDe(this.doc().tipo_mime, this.doc().nombre));
  protected readonly cargando = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);
  protected readonly guardando = signal(false);
  protected readonly editando = signal(false);
  protected readonly cambiado = signal(false);
  protected readonly preguntarSalir = signal(false);
  protected readonly comentario = signal('');
  /** Se ha subido una versión desde el visor: ya se ve la nueva. */
  private readonly versionVista = signal<number | undefined>(undefined);
  /** Contador que cambia con cada edición de Word, Excel o CSV (sus datos no son señales). */
  protected readonly rev = signal(0);

  protected readonly url = signal<string | null>(null);
  protected readonly urlSegura = signal<SafeResourceUrl | null>(null);
  /** Contenido del PDF, que se pinta con pdf.js; si falla, se prueba con el lector del sistema. */
  protected readonly pdf = signal<Uint8Array | null>(null);
  protected readonly pdfFallo = signal<string | null>(null);
  protected readonly texto = signal('');
  private bom = false;
  protected readonly csv = signal<string[][]>([]);
  private sep = ';';
  protected readonly word = signal<DocumentoWord | null>(null);
  private quitados: Element[] = [];
  protected readonly excel = signal<LibroExcel | null>(null);
  protected readonly hoja = signal(0);
  protected readonly sel = signal<{ f: number; c: number }>({ f: 1, c: 1 });
  protected readonly filasVisibles = signal(FILAS_PASO);
  protected readonly textoDemasiadoGrande = signal(false);

  protected readonly esVersionAnterior = computed(() => {
    const v = this.versionVista() ?? this.version();
    return v !== undefined && v !== this.doc().version_actual && !this.versionVista();
  });
  protected readonly versionMostrada = computed(() => this.versionVista() ?? this.version() ?? this.doc().version_actual);
  protected readonly sePuedeEditar = computed(
    () => this.puedeEditar() && EDITABLES.includes(this.clase()) && !this.esVersionAnterior() && !this.error() && !this.textoDemasiadoGrande(),
  );
  protected readonly hojaActual = computed<HojaExcel | null>(() => this.excel()?.hojas[this.hoja()] ?? null);
  /** Valores de la hoja con las fórmulas recalculadas; se rehace con cada cambio. */
  private readonly valores = computed(() => {
    this.rev();
    const h = this.hojaActual();
    return h ? calculadora(h) : null;
  });

  constructor() {
    effect(() => {
      const d = this.doc();
      const v = this.version();
      untracked(() => this.cargar(d, v));
    });
  }

  ngOnDestroy(): void {
    this.soltarUrl();
  }

  // ---------------------------------------------------------------- Carga

  private async cargar(d: DocVisor, version: number | undefined): Promise<void> {
    this.cargando.set(true);
    this.error.set(null);
    this.editando.set(false);
    this.cambiado.set(false);
    this.soltarUrl();
    this.pdf.set(null);
    this.pdfFallo.set(null);
    const clase = this.clase();
    if (clase === 'otro') {
      this.cargando.set(false);
      return;
    }
    if (['word', 'excel', 'texto', 'csv'].includes(clase) && d.tamano_bytes > MAX_ANALIZAR) {
      this.error.set(`Es demasiado grande para abrirlo aquí (${formatTamano(d.tamano_bytes)}). Descárgalo para verlo.`);
      this.cargando.set(false);
      return;
    }
    try {
      const leer = this.origen() ?? ((id: string, v?: number) => this.api.descargar(id, v));
      const blob = await firstValueFrom(leer(d.id, version));
      if (clase === 'imagen' || clase === 'pdf' || clase === 'audio' || clase === 'video') {
        const url = URL.createObjectURL(new Blob([blob], { type: tipoSeguro(clase, d.tipo_mime, d.nombre) }));
        this.url.set(url);
        this.urlSegura.set(this.sanitizer.bypassSecurityTrustResourceUrl(url));
        if (clase === 'pdf') this.pdf.set(new Uint8Array(await blob.arrayBuffer()));
      } else {
        await this.analizar(clase, new Uint8Array(await blob.arrayBuffer()));
      }
      if (this.editarAlAbrir() && this.sePuedeEditar()) this.editando.set(true);
    } catch (e) {
      this.error.set(mensaje(e, clase));
    } finally {
      this.cargando.set(false);
    }
  }

  private async analizar(clase: ClaseVista, datos: Uint8Array): Promise<void> {
    if (clase === 'word') {
      this.word.set(await leerWord(datos));
      this.quitados = [];
    } else if (clase === 'excel') {
      this.excel.set(await leerExcel(datos));
      this.hoja.set(0);
      this.sel.set({ f: 1, c: 1 });
    } else {
      const t = leerTexto(datos);
      this.bom = t.bom;
      this.textoDemasiadoGrande.set(datos.length > MAX_EDITAR_TEXTO);
      if (clase === 'csv') {
        this.sep = separadorCsv(t.texto);
        const filas = leerCsv(t.texto, this.sep);
        this.csv.set(filas.length ? filas : [['']]);
        this.sel.set({ f: 1, c: 1 });
      } else this.texto.set(t.texto);
    }
    this.filasVisibles.set(FILAS_PASO);
    this.rev.update((n) => n + 1);
  }

  private soltarUrl(): void {
    const u = this.url();
    if (u) URL.revokeObjectURL(u);
    this.url.set(null);
    this.urlSegura.set(null);
  }

  // ---------------------------------------------------------------- Edición

  protected empezarEdicion(): void {
    if (this.sePuedeEditar()) this.editando.set(true);
  }

  protected cancelarEdicion(): void {
    this.preguntarSalir.set(false);
    // Se vuelve a leer la versión guardada para descartar lo cambiado.
    this.cargar(this.doc(), this.versionVista() ?? this.version());
  }

  protected cambiarTexto(v: string): void {
    this.texto.set(v);
    this.cambiado.set(true);
  }

  // Word
  protected parrafos(): ParrafoWord[] {
    this.rev();
    return this.word()?.parrafos ?? [];
  }

  protected cambiarParrafo(p: ParrafoWord, v: string): void {
    p.texto = v;
    this.cambiado.set(true);
  }

  protected anadirParrafo(i: number): void {
    const w = this.word();
    if (!w) return;
    const base = w.parrafos[i];
    w.parrafos.splice(i + 1, 0, { texto: '', original: '', estilo: '', titulo: 0, enTabla: base?.enTabla ?? false, conObjetos: false, nodo: null, tras: base?.nodo ?? base?.tras ?? null });
    this.cambiado.set(true);
    this.rev.update((n) => n + 1);
  }

  protected puedeQuitar(p: ParrafoWord): boolean {
    const w = this.word();
    return !!w && sePuedeQuitar(w, p);
  }

  protected quitarParrafo(i: number): void {
    const w = this.word();
    if (!w) return;
    const [p] = w.parrafos.splice(i, 1);
    if (p.nodo) this.quitados.push(p.nodo);
    // Los nuevos que colgaban de este pasan a colgar del anterior.
    for (const q of w.parrafos) if (q.tras && q.tras === p.nodo) q.tras = w.parrafos[i - 1]?.nodo ?? null;
    this.cambiado.set(true);
    this.rev.update((n) => n + 1);
  }

  // Tabla (Excel y CSV)
  protected numFilas(): number {
    this.rev();
    const h = this.hojaActual();
    if (h) return Math.max(h.filas, this.sel().f);
    return this.csv().length;
  }

  protected numColumnas(): number {
    this.rev();
    const h = this.hojaActual();
    if (h) return h.columnas;
    return Math.max(1, ...this.csv().map((f) => f.length));
  }

  protected rango(n: number): number[] {
    return Array.from({ length: n }, (_, i) => i + 1);
  }

  /** Lo que se ve en la celda: el resultado si es una fórmula. */
  protected celda(f: number, c: number): string {
    this.rev();
    const h = this.hojaActual();
    if (h) {
      const r = ref(f, c);
      const contenido = this.contenidoCelda(f, c);
      if (!contenido.startsWith('=')) return contenido;
      let v: number | string | null = null;
      try {
        v = this.valores()!(r);
      } catch {
        return '#¡REF!';
      }
      if (typeof v === 'number') return h.celdas.get(r)?.esFecha ? deSerie(v) : numeroATexto(String(v));
      return v ?? contenido;
    }
    return this.csv()[f - 1]?.[c - 1] ?? '';
  }

  /** Lo que sale en la barra de fórmulas: la fórmula si la tiene. */
  protected contenidoCelda(f: number, c: number): string {
    this.rev();
    const h = this.hojaActual();
    if (h) {
      const r = ref(f, c);
      const cambio = h.cambios.get(r);
      if (cambio !== undefined) return cambio;
      const x = h.celdas.get(r);
      return x?.formula ? `=${x.formula}` : (x?.texto ?? '');
    }
    return this.celda(f, c);
  }

  protected esFormula(f: number, c: number): boolean {
    this.rev();
    const h = this.hojaActual();
    if (!h) return false;
    const r = ref(f, c);
    const cambio = h.cambios.get(r);
    return cambio !== undefined ? cambio.startsWith('=') : !!h.celdas.get(r)?.formula;
  }

  protected cambiada(f: number, c: number): boolean {
    this.rev();
    return !!this.hojaActual()?.cambios.has(ref(f, c));
  }

  protected seleccionar(f: number, c: number): void {
    this.sel.set({ f, c });
  }

  protected escribirCelda(v: string): void {
    const { f, c } = this.sel();
    const h = this.hojaActual();
    if (h) h.cambios.set(ref(f, c), v);
    else {
      const filas = this.csv();
      while (filas.length < f) filas.push([]);
      const fila = filas[f - 1];
      while (fila.length < c) fila.push('');
      fila[c - 1] = v;
    }
    this.cambiado.set(true);
    this.rev.update((n) => n + 1);
  }

  /** Enter baja, Tab va a la derecha, como en Excel. */
  protected teclaBarra(e: KeyboardEvent): void {
    const { f, c } = this.sel();
    if (e.key === 'Enter') {
      e.preventDefault();
      this.moverA(f + (e.shiftKey ? -1 : 1), c);
    } else if (e.key === 'Tab') {
      e.preventDefault();
      this.moverA(f, c + (e.shiftKey ? -1 : 1));
    }
  }

  private moverA(f: number, c: number): void {
    this.sel.set({ f: Math.max(1, f), c: Math.min(Math.max(1, c), this.numColumnas()) });
    if (f > this.numFilas()) this.anadirFila();
  }

  protected anadirFila(): void {
    const h = this.hojaActual();
    if (h) h.filas++;
    else this.csv().push(Array(this.numColumnas()).fill(''));
    this.rev.update((n) => n + 1);
  }

  protected anadirColumna(): void {
    const h = this.hojaActual();
    if (h) h.columnas++;
    else for (const fila of this.csv()) fila.push('');
    this.rev.update((n) => n + 1);
  }

  protected verMasFilas(): void {
    this.filasVisibles.update((n) => n + FILAS_PASO);
  }

  protected cambiarHoja(i: number): void {
    this.hoja.set(i);
    this.sel.set({ f: 1, c: 1 });
    this.filasVisibles.set(FILAS_PASO);
  }

  // ---------------------------------------------------------------- Guardar

  protected async guardar(): Promise<void> {
    const d = this.doc();
    this.guardando.set(true);
    this.error.set(null);
    try {
      let datos: Uint8Array;
      const clase = this.clase();
      if (clase === 'word') datos = await guardarWord(this.word()!, this.quitados);
      else if (clase === 'excel') datos = await guardarExcel(this.excel()!);
      else if (clase === 'csv') datos = escribirTexto(escribirCsv(this.csv(), this.sep), this.bom);
      else datos = escribirTexto(this.texto(), this.bom);
      const fichero = new File([datos as BlobPart], d.nombre, { type: d.tipo_mime || 'application/octet-stream' });
      const r = await firstValueFrom(this.api.subirVersion(d.id, fichero, this.comentario().trim() || 'Editado en la aplicación'));
      this.quitados = [];
      this.versionVista.set(r.numero);
      this.editando.set(false);
      this.cambiado.set(false);
      this.comentario.set('');
      this.aviso.set(`Guardado como versión ${r.numero}. Las anteriores se conservan.`);
      setTimeout(() => this.aviso.set(null), 5000);
      this.rev.update((n) => n + 1);
      this.guardado.emit(r.numero);
    } catch (e) {
      const err = toApiError(e);
      this.error.set(err.detail && err.detail !== err.title ? `${err.title}: ${err.detail}` : err.title || 'No se ha podido guardar');
    } finally {
      this.guardando.set(false);
    }
  }

  // ---------------------------------------------------------------- Cerrar

  protected intentarCerrar(): void {
    if (this.editando() && this.cambiado()) this.preguntarSalir.set(true);
    else this.cerrar.emit();
  }

  protected salirSinGuardar(): void {
    this.preguntarSalir.set(false);
    this.cerrar.emit();
  }
}

function mensaje(e: unknown, clase: ClaseVista): string {
  if (e instanceof Error && !('status' in e)) {
    const tipo = clase === 'word' ? 'Word' : clase === 'excel' ? 'Excel' : 'el fichero';
    return `No se ha podido abrir ${tipo} aquí: ${e.message}. Descárgalo para verlo.`;
  }
  const err = toApiError(e);
  return err.detail && err.detail !== err.title ? `${err.title}: ${err.detail}` : err.title;
}
