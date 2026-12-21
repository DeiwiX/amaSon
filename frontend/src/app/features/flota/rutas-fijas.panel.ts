import { NgTemplateOutlet } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Observable } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { PuntoListado, PuntosApi } from '../puntos/puntos.api';
import { Base, DatosRutaFija, EstadoFlota, FlotaApi, RutaFija } from './flota.api';
import { errorFlota, fecha, tr } from './flota.textos';

const rutaVacia = (): DatosRutaFija => ({ codigo: '', nombre: '', base: '', descripcion: '', puntos: [] });

export function formularioDeRuta(r: RutaFija): DatosRutaFija {
  return { codigo: r.codigo, nombre: r.nombre, base: r.base, descripcion: r.descripcion ?? '', puntos: r.puntos.map((p) => p.punto_id) };
}

/** Mueve el elemento `i` de la lista un puesto arriba (-1) o abajo (+1). */
export function mover<T>(lista: T[], i: number, paso: -1 | 1): T[] {
  const j = i + paso;
  if (j < 0 || j >= lista.length) return lista;
  const copia = [...lista];
  [copia[i], copia[j]] = [copia[j], copia[i]];
  return copia;
}

/**
 * Pestaña «Rutas fijas» de Flota (bloque 2 de la hoja del cliente, ADR-0027): rutas habituales por
 * varios puntos de entrega, en orden (N:M: un punto puede estar en varias rutas). Alta, consulta,
 * edición, baja y borrado con permisos `flota.vehiculos_*`. No es el viaje de un día (pantalla
 * «Rutas»). La interfaz solo oculta: el servidor decide (RNF-05).
 */
@Component({
  selector: 'app-flota-rutas-fijas',
  imports: [Icon, NgTemplateOutlet],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', '../rrhh/rrhh.css', './flota.css'],
  styles: `
    :host { display: flex; flex-direction: column; gap: 16px; }
    .recorrido { list-style: none; margin: 6px 0 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
    .recorrido li { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; padding: 6px 10px; border: 1px solid var(--border); border-radius: 10px; background: #fbfcfe; }
    .recorrido .n { font-weight: 800; color: var(--navy); min-width: 1.5em; }
    .recorrido .que { flex: 1 1 160px; min-width: 0; overflow-wrap: anywhere; }
    fieldset.kind.recorrido-campo { display: flex; flex-direction: column; align-items: stretch; gap: 10px; min-width: 0; }
    .anadir { display: flex; gap: 8px; flex-wrap: wrap; align-items: flex-end; }
    fieldset.kind .anadir label.field { display: flex; flex-direction: column; align-items: stretch; flex: 1 1 200px; min-width: 0; }
    fieldset.kind .anadir select { width: 100%; box-sizing: border-box; min-width: 0; }
  `,
  template: `
    @if (error()) { <p class="error" role="alert">{{ error() }}</p> }
    @if (notice()) { <p class="notice" role="status">{{ notice() }}</p> }
    @if (abierta() === 'nueva') {
      <section class="card editor anim-fade-up" aria-labelledby="fr-nueva-h">
        <div class="ed-head">
          <h2 id="fr-nueva-h">{{ tr('flota.nueva_ruta') }}</h2>
          <button type="button" class="ghost icon-btn" (click)="abierta.set(null)" aria-label="Cerrar"><app-icon name="close" [size]="16" /></button>
        </div>
        <ng-container [ngTemplateOutlet]="formulario" [ngTemplateOutletContext]="{ $implicit: null }" />
      </section>
    }
    <section class="card anim-fade-up" aria-labelledby="fr-h">
      <div class="filters">
        <h2 id="fr-h">{{ rutas().length }} {{ rutas().length === 1 ? 'ruta fija' : 'rutas fijas' }}</h2>
        @if (puede.crear) {
          <button type="button" class="ghost" (click)="abrir('nueva')" [attr.aria-expanded]="abierta() === 'nueva'"><app-icon name="plus" [size]="14" /> {{ tr('flota.nueva_ruta') }}</button>
        }
      </div>
      <div class="filters">
        <span class="selects">
          <label class="sr-only" for="fr-estado">Estado</label>
          <select id="fr-estado" (change)="filtrar('estado', $any($event.target).value)">
            <option value="alta" [selected]="estado() === 'alta'">De alta</option>
            <option value="baja" [selected]="estado() === 'baja'">De baja</option>
            <option value="" [selected]="estado() === ''">Todas</option>
          </select>
          <label class="sr-only" for="fr-base">Base</label>
          <select id="fr-base" (change)="filtrar('base', $any($event.target).value)">
            <option value="" [selected]="!base()">Cualquier base</option>
            @for (b of bases(); track b.id) { <option [value]="b.codigo" [selected]="base() === b.codigo">{{ b.codigo }} · {{ b.nombre }}</option> }
          </select>
          <label class="sr-only" for="fr-punto">Punto</label>
          <select id="fr-punto" (change)="filtrar('punto', $any($event.target).value)">
            <option value="" [selected]="!punto()">Cualquier punto</option>
            @for (p of puntos(); track p.id) { <option [value]="p.id" [selected]="punto() === p.id">{{ p.codigo }} · {{ p.nombre_comercio }}</option> }
          </select>
        </span>
      </div>
      <p class="hint">{{ tr('flota.rutas_ayuda') }}</p>
      <div class="table-wrap">
        <table>
          <thead><tr><th>Código</th><th>Nombre</th><th>Base</th><th>Puntos, en orden</th><th>Vehículos</th><th><span class="sr-only">Acciones</span></th></tr></thead>
          <tbody>
            @for (r of rutas(); track r.id) {
              <tr [class.off]="r.estado === 'baja'" [class.sel]="r.id === abierta()">
                <td class="mono"><strong>{{ r.codigo }}</strong>@if (r.estado === 'baja') { <span class="st baja">de baja</span> }</td>
                <td>{{ r.nombre }}</td>
                <td class="mono">{{ r.base }}</td>
                <td><span class="chips">@for (p of r.puntos; track p.punto_id) { <span class="chip">{{ p.orden }}. {{ p.codigo }}</span> } @empty { — }</span></td>
                <td><span class="chips">@for (v of r.vehiculos; track v.id) { <span class="chip mono">{{ v.matricula }}</span> } @empty { — }</span></td>
                <td><button type="button" class="ghost sm" (click)="abrir(r)" [attr.aria-expanded]="abierta() === r.id" [attr.aria-label]="'Ficha de la ruta ' + r.codigo">Ficha</button></td>
              </tr>
              @if (abierta() === r.id) {
                <tr class="detail">
                  <td colspan="6">
                    @if (editando()) {
                      <ng-container [ngTemplateOutlet]="formulario" [ngTemplateOutletContext]="{ $implicit: r }" />
                    } @else {
                      <dl class="ficha">
                        <div class="wide"><dt>Descripción</dt><dd>{{ r.descripcion || '—' }}</dd></div>
                        <div><dt>Alta</dt><dd>{{ fecha(r.fecha_alta) }}</dd></div>
                        @if (r.estado === 'baja') {
                          <div><dt>Baja</dt><dd>{{ fecha(r.fecha_baja) }}</dd></div>
                          <div class="wide"><dt>Motivo de la baja</dt><dd>{{ r.motivo_baja || '—' }}</dd></div>
                        }
                      </dl>
                      <ol class="recorrido" aria-label="Recorrido">
                        @for (p of r.puntos; track p.punto_id) { <li><span class="n">{{ p.orden }}</span><span class="que"><strong class="mono">{{ p.codigo }}</strong> {{ p.nombre }} · {{ p.localidad }}</span></li> }
                      </ol>
                      <div class="actions acts" style="margin-top: 14px">
                        @if (r.estado === 'alta') {
                          @if (puede.modificar) { <button type="button" class="primary sm" (click)="editando.set(true)">Modificar</button> }
                        } @else {
                          @if (puede.baja) { <button type="button" class="ghost sm" [disabled]="busy()" (click)="reactivar(r)">Reactivar</button> }
                          @if (puede.eliminar) { <button type="button" class="ghost sm danger" [disabled]="busy()" (click)="eliminar(r)">Eliminar</button> }
                        }
                      </div>
                      @if (r.estado === 'alta' && puede.baja) {
                        <form class="baja-form" (submit)="$event.preventDefault(); darDeBaja(r)" novalidate aria-label="Dar de baja la ruta fija">
                          <label class="field grow" [class.bad]="bad('motivo')">Motivo de la baja
                            <input id="fr-motivo" type="text" maxlength="255" [value]="motivo()" (input)="motivo.set($any($event.target).value)">
                          </label>
                          <button type="submit" class="ghost danger" [disabled]="busy() || !motivo().trim()">Dar de baja</button>
                        </form>
                      }
                    }
                  </td>
                </tr>
              }
            }
          </tbody>
        </table>
        @if (cargando()) { <p class="hint">Cargando…</p> }
        @if (!cargando() && !rutas().length && !error()) { <p class="hint">{{ tr('flota.vacio_rutas') }}</p> }
      </div>
    </section>

    <ng-template #formulario let-r>
      @let d = form();
      <form class="grid-form" (submit)="$event.preventDefault(); guardar(r)" novalidate [attr.aria-label]="r ? 'Modificar la ruta ' + r.codigo : 'Alta de ruta fija'">
        <label class="field" [class.bad]="bad('codigo')">Código
          <input id="fr-codigo" type="text" maxlength="20" autocomplete="off" placeholder="MLG-R01" [value]="d.codigo" [disabled]="!!r" (input)="set('codigo', $any($event.target).value)">
        </label>
        <label class="field wide" [class.bad]="bad('nombre')">Nombre
          <input id="fr-nombre" type="text" maxlength="100" placeholder="Centro mañana" [value]="d.nombre" (input)="set('nombre', $any($event.target).value)">
        </label>
        <label class="field" [class.bad]="bad('base')">Base
          <select id="fr-base-f" (change)="set('base', $any($event.target).value)">
            <option value="" [selected]="!d.base">MLG (por defecto)</option>
            @for (b of basesAlta(); track b.id) { <option [value]="b.codigo" [selected]="d.base === b.codigo">{{ b.codigo }} · {{ b.nombre }}</option> }
          </select>
        </label>
        <label class="field full" [class.bad]="bad('descripcion')">Descripción (opcional)
          <input id="fr-desc" type="text" maxlength="255" [value]="d.descripcion" (input)="set('descripcion', $any($event.target).value)">
        </label>
        <fieldset class="kind full recorrido-campo" [class.bad]="bad('puntos')">
          <legend>Puntos de entrega, en orden</legend>
          <ol class="recorrido">
            @for (id of d.puntos; track id; let i = $index) {
              <li>
                <span class="n">{{ i + 1 }}</span>
                <span class="que">{{ nombrePunto(id) }}</span>
                <button type="button" class="ghost sm" [disabled]="i === 0" (click)="moverPunto(i, -1)" [attr.aria-label]="'Subir ' + nombrePunto(id)">Subir</button>
                <button type="button" class="ghost sm" [disabled]="i === d.puntos.length - 1" (click)="moverPunto(i, 1)" [attr.aria-label]="'Bajar ' + nombrePunto(id)">Bajar</button>
                <button type="button" class="ghost sm danger" (click)="quitarPunto(i)" [attr.aria-label]="'Quitar ' + nombrePunto(id)">Quitar</button>
              </li>
            }
          </ol>
          <div class="anadir">
            <label class="field">Añadir un punto
              <select id="fr-anadir" #sel>
                @for (p of puntosLibres(); track p.id) { <option [value]="p.id">{{ p.codigo }} · {{ p.nombre_comercio }}@if (p.localidad) { · {{ p.localidad }} }</option> }
              </select>
            </label>
            <button type="button" class="ghost" [disabled]="!puntosLibres().length" (click)="anadirPunto(sel.value)"><app-icon name="plus" [size]="14" /> Añadir</button>
          </div>
          <span class="hint">{{ tr('flota.puntos_ruta_ayuda') }}</span>
        </fieldset>
        <div class="full actions">
          <button type="submit" class="primary" [disabled]="busy()">{{ r ? 'Guardar cambios' : 'Dar de alta' }}</button>
          <button type="button" class="ghost" (click)="r ? editando.set(false) : abierta.set(null)">Cancelar</button>
        </div>
      </form>
    </ng-template>
  `,
})
export class RutasFijasPanel {
  private readonly api = inject(FlotaApi);
  private readonly puntosApi = inject(PuntosApi);
  private readonly auth = inject(AuthService);

  protected readonly tr = tr;
  protected readonly fecha = fecha;
  protected readonly puede = {
    crear: this.auth.hasPermission('flota.vehiculos_crear'),
    modificar: this.auth.hasPermission('flota.vehiculos_modificar'),
    baja: this.auth.hasPermission('flota.vehiculos_dar_baja'),
    eliminar: this.auth.hasPermission('flota.vehiculos_eliminar'),
  };

  protected readonly rutas = signal<RutaFija[]>([]);
  protected readonly bases = signal<Base[]>([]);
  protected readonly basesAlta = computed(() => this.bases().filter((b) => b.estado === 'alta'));
  /** Puntos de alta, para elegir y filtrar (hace falta `puntos.puntos_ver`). */
  protected readonly puntos = signal<PuntoListado[]>([]);
  protected readonly estado = signal<EstadoFlota | ''>('alta');
  protected readonly base = signal('');
  protected readonly punto = signal('');
  protected readonly abierta = signal<string | null>(null);
  protected readonly editando = signal(false);
  protected readonly form = signal<DatosRutaFija>(rutaVacia());
  protected readonly puntosLibres = computed(() => this.puntos().filter((p) => !this.form().puntos.includes(p.id)));
  protected readonly motivo = signal('');
  protected readonly cargando = signal(false);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  private readonly campoMal = signal<string | null>(null);

  constructor() {
    this.api.bases('').subscribe({ next: (b) => this.bases.set(b), error: () => this.bases.set([]) });
    this.puntosApi.puntos({ estado: 'alta', tam: 200 }).subscribe({ next: (p) => this.puntos.set(p.datos), error: () => this.puntos.set([]) });
    this.cargar();
  }

  protected cargar(): void {
    this.cargando.set(true);
    this.api.rutasFijas({ estado: this.estado(), base: this.base(), punto_id: this.punto() }).subscribe({
      next: (r) => {
        this.rutas.set(r);
        this.cargando.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected filtrar(campo: 'estado' | 'base' | 'punto', v: string): void {
    if (campo === 'estado') this.estado.set(v as EstadoFlota | '');
    else if (campo === 'base') this.base.set(v);
    else this.punto.set(v);
    this.cargar();
  }

  /** Nombre del punto para el recorrido del formulario; los de la ruta abierta se buscan también en ella. */
  protected nombrePunto(id: string): string {
    const p = this.puntos().find((x) => x.id === id);
    if (p) return `${p.codigo} · ${p.nombre_comercio}`;
    const enRuta = this.rutas().flatMap((r) => r.puntos).find((x) => x.punto_id === id);
    return enRuta ? `${enRuta.codigo} · ${enRuta.nombre}` : `Punto ${id}`;
  }

  protected abrir(r: RutaFija | 'nueva'): void {
    this.error.set(null);
    this.notice.set(null);
    this.campoMal.set(null);
    const id = r === 'nueva' ? 'nueva' : r.id;
    if (this.abierta() === id) {
      this.abierta.set(null);
      return;
    }
    this.abierta.set(id);
    this.motivo.set('');
    this.editando.set(r === 'nueva');
    this.form.set(r === 'nueva' ? rutaVacia() : formularioDeRuta(r));
  }

  protected set(campo: 'codigo' | 'nombre' | 'base' | 'descripcion', v: string): void {
    this.form.update((f) => ({ ...f, [campo]: v }));
  }

  protected anadirPunto(id: string): void {
    if (!id) return;
    this.form.update((f) => (f.puntos.includes(id) ? f : { ...f, puntos: [...f.puntos, id] }));
  }

  protected moverPunto(i: number, paso: -1 | 1): void {
    this.form.update((f) => ({ ...f, puntos: mover(f.puntos, i, paso) }));
  }

  protected quitarPunto(i: number): void {
    this.form.update((f) => ({ ...f, puntos: f.puntos.filter((_, j) => j !== i) }));
  }

  protected guardar(r: RutaFija | null): void {
    const d = this.form();
    const op = r ? this.api.modificarRutaFija(r.id, d) : this.api.crearRutaFija(d);
    this.hacer(op, r ? `Ruta ${r.codigo} guardada.` : `Ruta ${d.codigo.trim().toUpperCase()} dada de alta.`, () => {
      this.editando.set(false);
      if (!r) this.abierta.set(null);
    });
  }

  protected darDeBaja(r: RutaFija): void {
    this.hacer(this.api.darDeBajaRutaFija(r.id, this.motivo().trim()), `Ruta ${r.codigo} dada de baja.`, () => this.abierta.set(null));
  }

  protected reactivar(r: RutaFija): void {
    this.hacer(this.api.reactivarRutaFija(r.id), `Ruta ${r.codigo} reactivada.`, () => this.abierta.set(null));
  }

  protected eliminar(r: RutaFija): void {
    this.hacer(this.api.eliminarRutaFija(r.id), `Ruta ${r.codigo} eliminada.`, () => this.abierta.set(null));
  }

  private hacer(op: Observable<unknown>, mensaje: string, despues: () => void): void {
    if (this.busy()) return;
    this.busy.set(true);
    this.error.set(null);
    this.campoMal.set(null);
    op.subscribe({
      next: () => {
        this.busy.set(false);
        this.notice.set(mensaje);
        despues();
        this.cargar();
      },
      error: (e) => {
        this.busy.set(false);
        this.fallo(e);
      },
    });
  }

  private fallo(e: unknown): void {
    this.cargando.set(false);
    const { campo, texto } = errorFlota(e);
    this.campoMal.set(campo);
    this.error.set(texto);
  }

  protected bad(campo: string): boolean {
    return this.campoMal() === campo;
  }
}
