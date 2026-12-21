import { ChangeDetectionStrategy, Component, computed, inject, input, OnInit, output, signal } from '@angular/core';
import { toApiError } from '../../core/api/api-error';
import { PuntoListado, PuntosApi } from '../puntos/puntos.api';
import { DatosPedidoPuntos, EnviosApi, OrdenFicha, OrdenListado, cambiosDePedido } from './envios.api';
import { TEXTOS_LOGISTICA } from './logistica.textos';

const NOMBRES_CAMPO: Record<string, string> = {
  punto_origen_id: 'Punto de origen', punto_destino_id: 'Punto de destino', unidades: 'Unidades', plazo_entrega: 'Plazo',
  destinatario: 'Destinatario', peso_g: 'Peso', referencia: 'Punto', datos: 'Datos', cambios: 'Cambios',
};

const vacio = (): DatosPedidoPuntos => ({ punto_origen_id: '', punto_destino_id: '', unidades: '1', plazo_entrega: '', destinatario: '' });

/**
 * Alta y edición de un pedido entre dos puntos de entrega (bloque 2 de la hoja del cliente,
 * ADR-0027): punto de origen, punto de destino (distintos), unidades, plazo y destinatario. Sin
 * `orden`, da de alta; con ella, guarda solo lo que cambia. El servidor valida (RNF-05).
 */
@Component({
  selector: 'app-pedido-puntos',
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './logistica.css'],
  styles: `
    :host { display: block; }
    .pp { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 12px; align-items: end; }
    .pp .ancho { grid-column: 1 / -1; }
    .pp label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; font-weight: 600; color: var(--text-2); min-width: 0; }
    .pp input, .pp select { height: 38px; border: 1px solid var(--field-border); border-radius: 10px; padding: 0 10px; background: #f6f8fb; font: inherit; font-size: 13px; color: var(--text); max-width: 100%; }
    .pp label.mal input, .pp label.mal select { border-color: #c0392b; background: #fdecec; }
    .pp .botones { display: flex; gap: 8px; flex-wrap: wrap; }
    .pp .ayuda { font-size: 12px; color: var(--text-2); }
  `,
  template: `
    @let d = form();
    <form class="pp" (submit)="$event.preventDefault(); guardar()" novalidate [attr.aria-label]="orden() ? 'Modificar el pedido' : 'Nuevo pedido entre puntos'">
      @if (error()) { <p class="error ancho" role="alert">{{ error() }}</p> }
      <label [class.mal]="mal('punto_origen_id')">Punto de origen
        <select id="pp-origen" (change)="set('punto_origen_id', $any($event.target).value)">
          <option value="" [selected]="!d.punto_origen_id">Elige dónde se recoge</option>
          @for (p of puntos(); track p.id) { <option [value]="p.id" [selected]="d.punto_origen_id === p.id">{{ p.codigo }} · {{ p.nombre_comercio }}@if (p.localidad) { · {{ p.localidad }} }</option> }
        </select>
      </label>
      <label [class.mal]="mal('punto_destino_id')">Punto de destino
        <select id="pp-destino" (change)="set('punto_destino_id', $any($event.target).value)">
          <option value="" [selected]="!d.punto_destino_id">Elige adónde va</option>
          @for (p of destinos(); track p.id) { <option [value]="p.id" [selected]="d.punto_destino_id === p.id">{{ p.codigo }} · {{ p.nombre_comercio }}@if (p.localidad) { · {{ p.localidad }} }</option> }
        </select>
      </label>
      <label [class.mal]="mal('unidades')">Unidades
        <input id="pp-unidades" type="text" inputmode="numeric" maxlength="4" [value]="d.unidades" (input)="set('unidades', $any($event.target).value)">
      </label>
      <label [class.mal]="mal('plazo_entrega')">Plazo de entrega
        <input id="pp-plazo" type="date" [value]="d.plazo_entrega" (change)="set('plazo_entrega', $any($event.target).value)">
      </label>
      <label class="ancho" [class.mal]="mal('destinatario')">Destinatario (opcional)
        <input id="pp-destinatario" type="text" maxlength="150" placeholder="El comercio del punto de destino" [value]="d.destinatario" (input)="set('destinatario', $any($event.target).value)">
      </label>
      <p class="ayuda ancho">{{ ayuda }}</p>
      <div class="botones ancho">
        <button type="submit" class="primary" [disabled]="busy()">{{ orden() ? 'Guardar cambios' : 'Dar de alta' }}</button>
        <button type="button" class="ghost" (click)="cancelado.emit()">Cancelar</button>
      </div>
    </form>
  `,
})
export class PedidoPuntosForm implements OnInit {
  /** Pedido que se edita; sin él, alta. */
  readonly orden = input<OrdenListado | null>(null);
  readonly guardado = output<OrdenFicha>();
  readonly cancelado = output<void>();

  private readonly api = inject(EnviosApi);
  private readonly puntosApi = inject(PuntosApi);

  protected readonly ayuda = TEXTOS_LOGISTICA['ordenes.pedido_puntos_ayuda'];
  protected readonly puntos = signal<PuntoListado[]>([]);
  protected readonly destinos = computed(() => this.puntos().filter((p) => p.id !== this.form().punto_origen_id));
  protected readonly form = signal<DatosPedidoPuntos>(vacio());
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  private readonly campoMal = signal<string | null>(null);

  ngOnInit(): void {
    const o = this.orden();
    if (o) {
      this.form.set({
        punto_origen_id: o.punto_origen_id ?? '', punto_destino_id: o.punto_destino_id ?? '', unidades: String(o.unidades ?? 1),
        plazo_entrega: o.plazo_entrega.slice(0, 10), destinatario: o.destino.destinatario ?? '',
      });
    }
    this.puntosApi.puntos({ estado: 'alta', tam: 200 }).subscribe({ next: (p) => this.puntos.set(p.datos), error: () => this.puntos.set([]) });
  }

  protected set(campo: keyof DatosPedidoPuntos, v: string): void {
    this.form.update((f) => ({ ...f, [campo]: v }));
  }

  protected mal(campo: string): boolean {
    return this.campoMal() === campo;
  }

  protected guardar(): void {
    if (this.busy()) return;
    const o = this.orden();
    const d = this.form();
    let op;
    if (o) {
      const cambios = cambiosDePedido(o, d);
      if (!Object.keys(cambios).length) {
        this.cancelado.emit();
        return;
      }
      op = this.api.modificarPedido(o.id, cambios);
    } else {
      op = this.api.crearPedido(d);
    }
    this.busy.set(true);
    this.error.set(null);
    this.campoMal.set(null);
    op.subscribe({
      next: (r) => {
        this.busy.set(false);
        this.guardado.emit(r);
      },
      error: (e) => {
        this.busy.set(false);
        const err = toApiError(e);
        const campo = Object.keys(err.fieldErrors)[0] ?? null;
        this.campoMal.set(campo);
        this.error.set(campo ? `${NOMBRES_CAMPO[campo] ?? campo}: ${err.fieldErrors[campo][0].replace(/^dato no válido en «[^»]*»:\s*/, '')}` : err.detail || err.title);
      },
    });
  }
}
