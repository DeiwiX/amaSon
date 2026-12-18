import { HttpClient } from '@angular/common/http';
import {
  ChangeDetectionStrategy, Component, DestroyRef, ElementRef, HostListener, inject, signal,
} from '@angular/core';
import { DatePipe } from '@angular/common';
import { API_CONFIG, apiUrl } from '../core/api/api-config';
import { tb } from './barra-superior.textos';
import { Icon } from './icon';

/** Aviso tal como lo devuelve el servidor (AvisoApi en backend/openapi/openapi.json). */
export interface AvisoApi {
  id: string;
  evento: string;
  prioridad: 'normal' | 'critica';
  titulo: string;
  cuerpo?: string | null;
  requiere_confirmacion: boolean;
  creado_en: string;
  leido_en?: string | null;
  confirmado_en?: string | null;
  referencia?: { id: string; codigo: string } | null;
}

interface ResumenAvisos { no_leidos: number; criticos_no_leidos: number; sin_confirmar: number; ultimo_id?: string | null }
interface PaginaAvisos { datos: AvisoApi[]; pagina: number; tam: number; total: number }

/**
 * [PROVISIONAL · RNF-12] Cada cuánto se pregunta por avisos nuevos. El servidor también los anuncia por
 * WebSocket (/api/v1/eventos); de momento basta con el sondeo de /resumen, que es muy ligero (RNF-03).
 */
export const SONDEO_AVISOS_MS = 30_000;

/**
 * Campana de avisos del ERP (módulo notif, RF-55, RNF-12): enseña cuántos hay sin leer y, al pulsarla,
 * la lista de los últimos. Pulsar un aviso lo marca como leído; los que piden confirmación (PI-107) se
 * confirman con su botón. Solo se pinta si el usuario tiene `notif.mis_avisos_ver` y el módulo está activo.
 */
@Component({
  selector: 'app-campana-avisos',
  imports: [Icon, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <button type="button" class="enlace campana" (click)="alternar()" [attr.aria-expanded]="abierta()"
            aria-haspopup="dialog" [attr.aria-label]="etiqueta()" [title]="etiqueta()">
      <app-icon name="bell" [size]="16" />
      @if (resumen().no_leidos) {
        <span class="cuenta" [class.critica]="resumen().criticos_no_leidos > 0">{{ resumen().no_leidos > 99 ? '99+' : resumen().no_leidos }}</span>
      }
    </button>
    @if (abierta()) {
      <section class="panel" role="dialog" [attr.aria-label]="t('barra.avisos')">
        <header>
          <strong>{{ t('barra.avisos') }}</strong>
          @if (resumen().no_leidos) {
            <button type="button" class="mini" (click)="leerTodos()">{{ t('barra.avisos_leer_todos') }}</button>
          }
        </header>
        @if (cargando() && !avisos().length) {
          <p class="vacio">{{ t('barra.avisos_cargando') }}</p>
        } @else if (error()) {
          <p class="vacio error" role="alert">{{ t('barra.avisos_error') }}</p>
        } @else if (!avisos().length) {
          <p class="vacio">{{ t('barra.avisos_vacio') }}</p>
        } @else {
          <ul>
            @for (a of avisos(); track a.id) {
              <li [class.nuevo]="!a.leido_en" [class.critica]="a.prioridad === 'critica'">
                <button type="button" class="aviso" (click)="leer(a)">
                  <span class="titulo">{{ a.titulo }}</span>
                  @if (a.cuerpo) { <span class="cuerpo">{{ a.cuerpo }}</span> }
                  <small>{{ a.creado_en | date: 'd/M/yy HH:mm' }}@if (a.referencia) { · {{ a.referencia.codigo }} }</small>
                </button>
                @if (a.requiere_confirmacion && !a.confirmado_en) {
                  <button type="button" class="mini" (click)="confirmar(a)">{{ t('barra.avisos_confirmar') }}</button>
                }
              </li>
            }
          </ul>
        }
      </section>
    }
  `,
  styles: `
    :host { position: relative; display: inline-flex; }
    .enlace { display: inline-flex; align-items: center; height: 34px; padding: 0 10px; border-radius: 10px; color: var(--on-navy);
      border: 0; background: transparent; cursor: pointer; font-family: inherit; position: relative; }
    .enlace:hover, .enlace[aria-expanded="true"] { color: #fff; background: rgba(255, 255, 255, 0.1); }
    .cuenta { position: absolute; top: 2px; right: 0; min-width: 16px; height: 16px; padding: 0 4px; border-radius: 8px; background: var(--orange);
      color: #fff; font-size: 10px; font-weight: 800; line-height: 16px; text-align: center; }
    .cuenta.critica { background: #d93636; }
    .panel { position: absolute; top: 42px; right: 0; width: min(360px, 90vw); max-height: 70vh; overflow: auto; background: #fff; color: var(--text-1, #1b2340);
      border-radius: 12px; box-shadow: 0 12px 32px rgba(0, 0, 0, 0.25); z-index: 10; text-align: left; }
    header { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 12px 14px; border-bottom: 1px solid #e6e8ef; }
    ul { list-style: none; margin: 0; padding: 0; }
    li { display: flex; align-items: flex-start; gap: 6px; padding: 8px 10px; border-bottom: 1px solid #f0f1f5; }
    li.nuevo { background: #fff6ee; }
    li.critica .titulo { color: #b42323; }
    .aviso { flex: 1; display: flex; flex-direction: column; gap: 2px; text-align: left; border: 0; background: transparent; cursor: pointer;
      font-family: inherit; color: inherit; padding: 2px 4px; border-radius: 8px; }
    .aviso:hover { background: rgba(0, 0, 0, 0.04); }
    .titulo { font-weight: 700; font-size: 13px; }
    li.nuevo .titulo::before { content: '● '; color: var(--orange); }
    .cuerpo { font-size: 12px; color: var(--text-2, #4a5170); }
    small { font-size: 11px; color: var(--text-3, #7a809a); }
    .mini { border: 1px solid #d5d8e3; background: #fff; border-radius: 8px; padding: 4px 8px; font-size: 12px; font-weight: 600; cursor: pointer; font-family: inherit; white-space: nowrap; }
    .vacio { margin: 0; padding: 16px 14px; font-size: 13px; color: var(--text-2, #4a5170); }
    .vacio.error { color: #b42323; }
  `,
})
export class CampanaAvisos {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private readonly host = inject(ElementRef<HTMLElement>);
  protected readonly t = tb;

  protected readonly abierta = signal(false);
  protected readonly cargando = signal(false);
  protected readonly error = signal(false);
  protected readonly avisos = signal<AvisoApi[]>([]);
  protected readonly resumen = signal<ResumenAvisos>({ no_leidos: 0, criticos_no_leidos: 0, sin_confirmar: 0 });

  constructor() {
    this.actualizarResumen();
    const id = setInterval(() => this.actualizarResumen(), SONDEO_AVISOS_MS);
    inject(DestroyRef).onDestroy(() => clearInterval(id));
  }

  protected etiqueta(): string {
    const n = this.resumen().no_leidos;
    return n ? `${tb('barra.avisos')}: ${n} ${tb('barra.avisos_sin_leer')}` : tb('barra.avisos');
  }

  protected alternar(): void {
    this.abierta.update((v) => !v);
    if (this.abierta()) this.cargar();
  }

  /** Cierra el panel al pulsar fuera o con Escape. */
  @HostListener('document:click', ['$event'])
  protected fuera(e: MouseEvent): void {
    if (this.abierta() && !this.host.nativeElement.contains(e.target as Node)) this.abierta.set(false);
  }

  @HostListener('document:keydown.escape')
  protected escape(): void { this.abierta.set(false); }

  protected leer(a: AvisoApi): void {
    if (a.leido_en) return;
    this.http.post<AvisoApi>(this.url(`/notif/avisos/${encodeURIComponent(a.id)}/leer`), null)
      .subscribe({ next: (n) => this.sustituir(n), error: () => this.error.set(true) });
  }

  protected confirmar(a: AvisoApi): void {
    this.http.post<AvisoApi>(this.url(`/notif/avisos/${encodeURIComponent(a.id)}/confirmar`), null)
      .subscribe({ next: (n) => this.sustituir(n), error: () => this.error.set(true) });
  }

  protected leerTodos(): void {
    this.http.post(this.url('/notif/avisos/leer-todos'), null).subscribe({
      next: () => this.cargar(),
      error: () => this.error.set(true),
    });
  }

  private sustituir(n: AvisoApi): void {
    this.avisos.update((l) => l.map((x) => (x.id === n.id ? n : x)));
    this.actualizarResumen();
  }

  private cargar(): void {
    this.cargando.set(true);
    this.error.set(false);
    this.http.get<PaginaAvisos>(this.url('/notif/avisos'), { params: { tam: 20 } }).subscribe({
      next: (p) => { this.avisos.set(p.datos); this.cargando.set(false); },
      error: () => { this.error.set(true); this.cargando.set(false); },
    });
    this.actualizarResumen();
  }

  private actualizarResumen(): void {
    this.http.get<ResumenAvisos>(this.url('/notif/avisos/resumen')).subscribe({
      next: (r) => this.resumen.set(r),
      error: () => { /* Sin red o sin sesión: se deja el último recuento; el sondeo lo reintenta. */ },
    });
  }

  private url(ruta: string): string { return apiUrl(this.config, ruta); }
}
