import { ChangeDetectionStrategy, Component, inject, input, output, signal } from '@angular/core';
import { Icon } from '../../shared/icon';
import { PuntoDisponible, PuntosApi } from './puntos.api';
import { DIAS, diaDeHoy, direccionEnLinea, enlaceMapa, errorPuntos, tp, turnosDelDia } from './puntos.textos';

/**
 * Buscador de puntos de recogida disponibles (RF-63) por código postal o localidad, con el horario de
 * hoy y de la semana. Lo usa la pantalla pública «Puntos de recogida» y, con `elegible`, sirve para
 * elegir el punto de entrega de un envío: emite el código del punto. [PROPUESTA · RF-63] Todavía no
 * está conectado a ningún flujo; lo conectará `envios` (modalidad `punto_recogida`, RF-64) cuando lo
 * admita (decisión D-02 del 17 dic 2026).
 */
@Component({
  selector: 'app-selector-punto',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <form class="buscador" (submit)="$event.preventDefault(); buscar(1)" role="search">
      <label class="field">{{ tp('puntos_disponibles.buscar') }}
        <input type="search" [value]="texto()" (input)="texto.set($any($event.target).value)" [placeholder]="'29010, Málaga…'">
      </label>
      <button type="submit" class="primary" [disabled]="cargando()"><app-icon name="search" [size]="16" /> Buscar</button>
      <span class="ayuda">{{ tp('puntos_disponibles.buscar_ayuda') }}</span>
    </form>
    @if (error()) { <p class="error" role="alert">{{ error() }}</p> }
    <ul class="puntos" [attr.aria-busy]="cargando()">
      @for (p of puntos(); track p.codigo) {
        <li class="punto" [class.elegido]="p.codigo === elegido()">
          <div class="cabeza">
            <span class="ic" aria-hidden="true"><app-icon name="pin" [size]="20" /></span>
            <div>
              <strong>{{ p.nombre_comercio }}</strong>
              <span class="dir">{{ direccionEnLinea(p.direccion) }}</span>
            </div>
          </div>
          @let deHoy = turnosDelDia(p.horarios, hoy);
          <span class="hoy" [class.cerrado]="deHoy === cerrado">{{ deHoy === cerrado ? tp('puntos_disponibles.cerrado_hoy') : tp('puntos_disponibles.hoy') + ': ' + deHoy }}</span>
          <details>
            <summary>{{ tp('puntos_disponibles.semana') }}</summary>
            <dl>@for (d of dias; track d) { <div [class.es-hoy]="d === hoy"><dt>{{ DIAS[d] }}</dt><dd>{{ turnosDelDia(p.horarios, d) }}</dd></div> }</dl>
          </details>
          <div class="acciones">
            <a class="ghost" [href]="enlaceMapa(p.direccion)" target="_blank" rel="noopener noreferrer">{{ tp('puntos_disponibles.como_llegar') }}</a>
            @if (elegible()) {
              <button type="button" class="primary" (click)="elegir(p)" [attr.aria-pressed]="p.codigo === elegido()">
                {{ p.codigo === elegido() ? tp('puntos_disponibles.elegido') : tp('puntos_disponibles.elegir') }}
              </button>
            }
          </div>
        </li>
      } @empty {
        @if (!cargando() && !error()) { <li class="vacio">{{ tp('puntos_disponibles.vacio') }}</li> }
      }
    </ul>
    @if (cargando()) { <p class="vacio">Cargando…</p> }
    @if (total() > puntos().length) {
      <button type="button" class="ghost mas" [disabled]="cargando()" (click)="buscar(pagina() + 1)">Ver más ({{ puntos().length }} de {{ total() }})</button>
    }
  `,
  styles: `
    :host { display: flex; flex-direction: column; gap: 14px; }
    .field { display: flex; flex-direction: column; gap: 4px; font-size: 12px; font-weight: 600; color: var(--text-2); }
    .field input { height: 38px; border: 1px solid var(--field-border); border-radius: 10px; padding: 0 10px; background: #f6f8fb; box-shadow: var(--sh-inset-field); font: inherit; font-size: 14px; color: var(--text); }
    .primary, .ghost { display: inline-flex; align-items: center; justify-content: center; gap: 6px; height: 38px; padding: 0 14px; border-radius: 10px; font: inherit; font-weight: 700; font-size: 13px; text-decoration: none; cursor: pointer; }
    .primary { border: 0; background: var(--grad-orange); color: var(--navy); box-shadow: var(--sh-orange); }
    .ghost { border: 1px solid var(--border); background: var(--grad-raised); color: var(--navy); }
    .primary:disabled { opacity: 0.55; cursor: default; }
    .buscador { display: flex; flex-wrap: wrap; align-items: flex-end; gap: 10px; }
    .buscador .field { flex: 1 1 260px; }
    .ayuda { flex: 1 1 100%; font-size: 12px; color: var(--text-2); }
    .puntos { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 14px; }
    .punto { display: flex; flex-direction: column; gap: 8px; padding: 14px 16px; border: 1px solid var(--border); border-radius: 14px; background: var(--grad-surface); box-shadow: var(--sh-card); }
    .punto.elegido { border-color: var(--orange, #ff9c55); box-shadow: 0 0 0 2px #ffe1c9; }
    .cabeza { display: flex; gap: 10px; align-items: flex-start; }
    .ic { color: var(--orange-ink, #b4570f); }
    .cabeza strong { display: block; color: var(--navy); }
    .dir { display: block; font-size: 13px; color: var(--text-2); }
    .hoy { align-self: flex-start; font-size: 12px; font-weight: 700; padding: 3px 9px; border-radius: 999px; background: #e3f5e9; color: #1d6b3a; }
    .hoy.cerrado { background: #eef0f4; color: #4a5568; }
    details summary { cursor: pointer; font-size: 12px; color: var(--navy); font-weight: 600; }
    details dl { display: grid; grid-template-columns: max-content 1fr; gap: 2px 12px; margin: 6px 0 0; font-size: 12px; }
    details dl div { display: contents; }
    details dt { color: var(--text-2); }
    details dd { margin: 0; }
    details .es-hoy dt, details .es-hoy dd { font-weight: 700; color: var(--navy); }
    .acciones { display: flex; gap: 8px; flex-wrap: wrap; margin-top: auto; }
    .vacio { padding: 20px 0; text-align: center; color: var(--text-2); list-style: none; }
    .mas { align-self: center; }
    .error { margin: 0; padding: 10px 14px; border-radius: 10px; background: #fdecec; color: #8a1f1f; }
  `,
})
export class SelectorPunto {
  private readonly api = inject(PuntosApi);

  /** Con `true`, cada punto lleva el botón «Elegir este punto». */
  readonly elegible = input(false);
  /** Código del punto ya elegido, si lo hay. */
  readonly elegido = input<string | null>(null);
  readonly eleccion = output<PuntoDisponible>();

  protected readonly tp = tp;
  protected readonly DIAS = DIAS;
  protected readonly dias = [1, 2, 3, 4, 5, 6, 7];
  protected readonly hoy = diaDeHoy();
  protected readonly cerrado = tp('horario.sin_turnos');
  protected readonly turnosDelDia = turnosDelDia;
  protected readonly direccionEnLinea = direccionEnLinea;
  protected readonly enlaceMapa = enlaceMapa;

  protected readonly texto = signal('');
  protected readonly puntos = signal<PuntoDisponible[]>([]);
  protected readonly total = signal(0);
  protected readonly pagina = signal(1);
  protected readonly cargando = signal(false);
  protected readonly error = signal<string | null>(null);

  constructor() {
    this.buscar(1);
  }

  /** Solo cifras y letras: código postal (o su comienzo); si no, localidad. */
  protected buscar(pagina: number): void {
    const t = this.texto().trim();
    const filtro = /^[0-9]{1,5}$/.test(t) ? { codigo_postal: t } : t ? { localidad: t } : {};
    this.cargando.set(true);
    this.error.set(null);
    this.api.disponibles({ ...filtro, pagina, tam: 24 }).subscribe({
      next: (p) => {
        this.puntos.set(pagina === 1 ? p.datos : [...this.puntos(), ...p.datos]);
        this.total.set(p.total);
        this.pagina.set(p.pagina);
        this.cargando.set(false);
      },
      error: (e) => {
        this.cargando.set(false);
        this.error.set(errorPuntos(e).texto);
      },
    });
  }

  protected elegir(p: PuntoDisponible): void {
    this.eleccion.emit(p);
  }
}
