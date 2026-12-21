import { ChangeDetectionStrategy, Component, ElementRef, OnDestroy, effect, input, output, signal, untracked, viewChild } from '@angular/core';
import { Icon } from '../../../shared/icon';

/** Lo que se usa de pdf.js; se carga solo al abrir un PDF, para no pesar al arrancar (RNF-03). */
type PdfJs = typeof import('pdfjs-dist');
type DocumentoPdf = Awaited<ReturnType<PdfJs['getDocument']>['promise']>;

/** Páginas que se pintan de golpe; «Ver más páginas» añade otras tantas (RNF-03). */
const PAGINAS_PASO = 20;
const ZOOM_MIN = 0.5;
const ZOOM_MAX = 3;
/** Al ajustar al ancho no se pasa de aquí, para que una página pequeña no salga enorme. */
const ZOOM_AJUSTE_MAX = 2;

let pdfjs: Promise<PdfJs> | null = null;

/** Carga pdf.js una sola vez. El worker va en los recursos de la app: nada sale a internet (RNF-18). */
function cargarPdfJs(): Promise<PdfJs> {
  pdfjs ??= import('pdfjs-dist').then((m) => {
    m.GlobalWorkerOptions.workerSrc = new URL('pdfjs/pdf.worker.min.mjs', document.baseURI).href;
    return m;
  });
  return pdfjs;
}

/**
 * Pinta un PDF dentro de la aplicación, página a página, con pdf.js (PI-92). Antes se metía en un
 * marco y dependía del lector de PDF del sistema: en Android, en algunos iPhone y en el WebView de
 * la app de escritorio salía en blanco. Si pdf.js no puede abrirlo, avisa y el visor ofrece
 * descargarlo. Solo lee: un PDF no se edita en la app.
 */
@Component({
  selector: 'app-visor-pdf',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="p-barra">
      <span class="p-info">{{ paginas() ? paginas() + (paginas() === 1 ? ' página' : ' páginas') : '' }}</span>
      <button type="button" class="icon-btn" title="Alejar" aria-label="Alejar" [disabled]="zoom() <= minZoom" (click)="cambiarZoom(-0.25)"><app-icon name="minus" [size]="16" /></button>
      <span class="p-zoom">{{ (zoom() * 100).toFixed(0) }} %</span>
      <button type="button" class="icon-btn" title="Acercar" aria-label="Acercar" [disabled]="zoom() >= maxZoom" (click)="cambiarZoom(0.25)"><app-icon name="plus" [size]="16" /></button>
      <button type="button" class="ghost" (click)="ajustar()">Ajustar al ancho</button>
    </div>
    <div class="p-hojas" #hojas aria-label="Páginas del PDF"></div>
    @if (paginas() > mostradas()) {
      <button type="button" class="ghost p-mas" (click)="verMas()">Ver más páginas ({{ paginas() - mostradas() }} más)</button>
    }
  `,
  styles: `
    :host { display: flex; flex-direction: column; gap: 8px; flex: 1 1 auto; min-height: 0; }
    .p-barra { display: flex; align-items: center; gap: 6px; justify-content: flex-end; flex-wrap: wrap; }
    .p-info { margin-right: auto; font-size: 12px; color: var(--text-2); }
    .p-zoom { min-width: 48px; text-align: center; font-size: 13px; font-variant-numeric: tabular-nums; }
    .p-hojas { flex: 1 1 auto; min-height: 0; overflow: auto; background: #e6e9ef; border-radius: 8px; padding: 12px; display: flex; flex-direction: column; align-items: center; gap: 12px; }
    .p-hojas ::ng-deep canvas { background: #fff; box-shadow: 0 1px 4px rgba(16, 32, 64, 0.18); max-width: none; }
    .p-mas { align-self: center; }
    .ghost { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border: 1px solid var(--border); border-radius: 10px; background: #fff; color: var(--navy); font-weight: 600; font-size: 13px; cursor: pointer; white-space: nowrap; }
    .icon-btn { width: 30px; height: 30px; flex: none; display: inline-flex; align-items: center; justify-content: center; border: 1px solid var(--border); border-radius: 8px; background: #fff; color: var(--navy); cursor: pointer; }
    .icon-btn:disabled { opacity: 0.4; cursor: default; }
  `,
})
export class VisorPdf implements OnDestroy {
  /** Contenido del PDF. */
  readonly datos = input.required<Uint8Array>();
  /** pdf.js no ha podido abrirlo. */
  readonly fallo = output<string>();
  /** Ya se ve la primera página. */
  readonly listo = output<void>();

  protected readonly minZoom = ZOOM_MIN;
  protected readonly maxZoom = ZOOM_MAX;
  protected readonly paginas = signal(0);
  protected readonly mostradas = signal(0);
  protected readonly zoom = signal(1);

  private readonly hojas = viewChild.required<ElementRef<HTMLElement>>('hojas');
  private documento: DocumentoPdf | null = null;
  /** Cambia con cada carga o zoom: lo que se estaba pintando antes se abandona. */
  private turno = 0;
  /** Las páginas se pintan en orden, una tanda detrás de otra. */
  private cola: Promise<void> = Promise.resolve();

  constructor() {
    effect(() => {
      const d = this.datos();
      untracked(() => this.abrir(d));
    });
  }

  ngOnDestroy(): void {
    this.turno++;
    void this.documento?.destroy();
    this.documento = null;
  }

  private async abrir(datos: Uint8Array): Promise<void> {
    const turno = ++this.turno;
    void this.documento?.destroy();
    this.documento = null;
    try {
      const pdf = await cargarPdfJs();
      // Se pasa una copia: pdf.js se queda con el buffer y lo vacía al mandarlo al worker.
      const doc = await pdf.getDocument({ data: datos.slice() }).promise;
      if (turno !== this.turno) {
        void doc.destroy();
        return;
      }
      this.documento = doc;
      this.paginas.set(doc.numPages);
      this.mostradas.set(Math.min(doc.numPages, PAGINAS_PASO));
      this.zoom.set(await this.zoomAjustado());
      await this.encolar(turno);
      this.listo.emit();
    } catch (e) {
      if (turno !== this.turno) return;
      this.fallo.emit(e instanceof Error && e.name === 'PasswordException' ? 'El PDF tiene contraseña: descárgalo para abrirlo.' : 'No se ha podido abrir el PDF aquí. Descárgalo para verlo.');
    }
  }

  /** Zoom con el que la primera página ocupa el ancho del visor. */
  private async zoomAjustado(): Promise<number> {
    const doc = this.documento;
    if (!doc) return 1;
    const pagina = await doc.getPage(1);
    const ancho = pagina.getViewport({ scale: 1 }).width;
    const disponible = this.hojas().nativeElement.clientWidth - 24;
    if (!ancho || disponible <= 0) return 1;
    return Math.min(ZOOM_AJUSTE_MAX, Math.max(ZOOM_MIN, disponible / ancho));
  }

  /** Pinta desde la página `desde + 1` hasta las que toca enseñar, cuando acabe lo anterior. */
  private encolar(turno: number, desde = 0): Promise<void> {
    const hasta = this.mostradas();
    this.cola = this.cola.then(() => this.pintar(turno, desde, hasta)).catch(() => undefined);
    return this.cola;
  }

  private async pintar(turno: number, desde: number, hasta: number): Promise<void> {
    const doc = this.documento;
    if (!doc || turno !== this.turno) return;
    const cont = this.hojas().nativeElement;
    if (desde === 0) cont.replaceChildren();
    const ppp = Math.min(window.devicePixelRatio || 1, 2);
    for (let n = desde + 1; n <= hasta; n++) {
      const pagina = await doc.getPage(n);
      if (turno !== this.turno) return;
      const vista = pagina.getViewport({ scale: this.zoom() });
      const lienzo = document.createElement('canvas');
      lienzo.width = Math.floor(vista.width * ppp);
      lienzo.height = Math.floor(vista.height * ppp);
      lienzo.style.width = `${Math.floor(vista.width)}px`;
      lienzo.style.height = `${Math.floor(vista.height)}px`;
      lienzo.setAttribute('role', 'img');
      lienzo.setAttribute('aria-label', `Página ${n}`);
      cont.appendChild(lienzo);
      await pagina.render({ canvas: lienzo, viewport: vista, transform: ppp !== 1 ? [ppp, 0, 0, ppp, 0, 0] : undefined }).promise;
      if (turno !== this.turno) return;
    }
  }

  protected cambiarZoom(paso: number): void {
    this.zoom.set(Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round((this.zoom() + paso) * 4) / 4)));
    void this.encolar(++this.turno);
  }

  protected async ajustar(): Promise<void> {
    this.zoom.set(await this.zoomAjustado());
    void this.encolar(++this.turno);
  }

  protected verMas(): void {
    const antes = this.mostradas();
    this.mostradas.set(Math.min(this.paginas(), antes + PAGINAS_PASO));
    void this.encolar(this.turno, antes);
  }
}
