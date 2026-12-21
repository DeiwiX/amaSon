import { NgTemplateOutlet } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Observable } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { PuntoListado, PuntosApi } from '../puntos/puntos.api';
import { FlotaApi, RutaFija, Vehiculo } from './flota.api';
import { errorFlota, fecha, tr, TIPOS_VEHICULO } from './flota.textos';
import { DatosServicio, Servicio, ServiciosApi, TIPOS_SERVICIO, TipoServicio, cambiosDeServicio } from './servicios.api';

const TAM = 50;

const hoy = (): string => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};

const servicioVacio = (): DatosServicio => ({
  punto_id: '', codigo: '', fecha: hoy(), tipo: 'entrega_y_recogida', vehiculo_id: '', ruta_fija_id: '', observaciones: '',
});

export function formularioDeServicio(s: Servicio): DatosServicio {
  return {
    punto_id: s.punto_id, codigo: String(s.codigo), fecha: s.fecha, tipo: s.tipo, vehiculo_id: s.vehiculo_id,
    ruta_fija_id: s.ruta_fija_id ?? '', observaciones: s.observaciones ?? '',
  };
}

/** Clave del servicio en la pantalla: punto y número. */
const clave = (s: Servicio): string => `${s.punto_id}/${s.codigo}`;

/**
 * Pestaña «Servicios» de Flota (bloque 2 de la hoja del cliente, ADR-0027): cada pasada de un
 * vehículo por un punto de entrega, numerada dentro del punto (el 1 del punto A y el 1 del punto B
 * son distintos). Alta, consulta, edición y borrado con permisos `reparto.rutas_*`. Al iniciar una
 * ruta del día el servidor apunta solo un servicio de entrega en cada punto. La interfaz solo
 * oculta: el servidor decide (RNF-05).
 */
@Component({
  selector: 'app-flota-servicios',
  imports: [Icon, NgTemplateOutlet],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', '../rrhh/rrhh.css', './flota.css'],
  styles: ':host { display: flex; flex-direction: column; gap: 16px; } .filters input[type=date] { height: 38px; }',
  template: `
    @if (error()) { <p class="error" role="alert">{{ error() }}</p> }
    @if (notice()) { <p class="notice" role="status">{{ notice() }}</p> }
    @if (abierto() === 'nuevo') {
      <section class="card editor anim-fade-up" aria-labelledby="fs-nuevo-h">
        <div class="ed-head">
          <h2 id="fs-nuevo-h">{{ tr('flota.nuevo_servicio') }}</h2>
          <button type="button" class="ghost icon-btn" (click)="abierto.set(null)" aria-label="Cerrar"><app-icon name="close" [size]="16" /></button>
        </div>
        <ng-container [ngTemplateOutlet]="formulario" [ngTemplateOutletContext]="{ $implicit: null }" />
      </section>
    }
    <section class="card anim-fade-up" aria-labelledby="fs-h">
      <div class="filters">
        <h2 id="fs-h">{{ total() }} {{ total() === 1 ? 'servicio' : 'servicios' }}</h2>
        @if (puede.crear) {
          <button type="button" class="ghost" (click)="abrir('nuevo')" [attr.aria-expanded]="abierto() === 'nuevo'"><app-icon name="plus" [size]="14" /> {{ tr('flota.nuevo_servicio') }}</button>
        }
      </div>
      <div class="filters">
        <span class="selects">
          <label class="sr-only" for="fs-punto">Punto</label>
          <select id="fs-punto" (change)="filtrar('punto_id', $any($event.target).value)">
            <option value="" [selected]="!filtro().punto_id">Cualquier punto</option>
            @for (p of puntos(); track p.id) { <option [value]="p.id" [selected]="filtro().punto_id === p.id">{{ p.codigo }} · {{ p.nombre_comercio }}</option> }
          </select>
          <label class="sr-only" for="fs-vehiculo">Vehículo</label>
          <select id="fs-vehiculo" (change)="filtrar('vehiculo_id', $any($event.target).value)">
            <option value="" [selected]="!filtro().vehiculo_id">Cualquier vehículo</option>
            @for (v of vehiculos(); track v.id) { <option [value]="v.id" [selected]="filtro().vehiculo_id === v.id">{{ v.matricula }} · {{ TIPOS_VEHICULO[v.tipo] }}</option> }
          </select>
        </span>
        <label class="field">Desde <input id="fs-desde" type="date" [value]="filtro().desde" (change)="filtrar('desde', $any($event.target).value)"></label>
        <label class="field">Hasta <input id="fs-hasta" type="date" [value]="filtro().hasta" (change)="filtrar('hasta', $any($event.target).value)"></label>
      </div>
      <p class="hint">{{ tr('flota.servicios_ayuda') }}</p>
      <div class="table-wrap">
        <table>
          <thead><tr><th>Punto</th><th>Nº</th><th>Fecha</th><th>Tipo</th><th>Vehículo</th><th>Ruta fija</th><th>Viaje</th><th><span class="sr-only">Acciones</span></th></tr></thead>
          <tbody>
            @for (s of servicios(); track clave(s)) {
              <tr [class.sel]="clave(s) === abierto()">
                <td><strong class="mono">{{ s.punto_codigo }}</strong><span class="sub">{{ s.punto_nombre }}</span></td>
                <td class="mono"><strong>{{ s.codigo }}</strong></td>
                <td class="nowrap">{{ fecha(s.fecha) }}</td>
                <td>{{ TIPOS[s.tipo] }}</td>
                <td class="mono nowrap">{{ s.matricula }} <span class="chip tipo">{{ TIPOS_VEHICULO[s.tipo_vehiculo] }}</span></td>
                <td class="mono">{{ s.ruta_fija_codigo || '—' }}</td>
                <td class="mono">{{ s.ruta_codigo || '—' }}</td>
                <td><button type="button" class="ghost sm" (click)="abrir(s)" [attr.aria-expanded]="abierto() === clave(s)" [attr.aria-label]="'Servicio ' + s.codigo + ' de ' + s.punto_codigo">Ficha</button></td>
              </tr>
              @if (abierto() === clave(s)) {
                <tr class="detail">
                  <td colspan="8">
                    @if (editando()) {
                      <ng-container [ngTemplateOutlet]="formulario" [ngTemplateOutletContext]="{ $implicit: s }" />
                    } @else {
                      <dl class="ficha">
                        <div class="wide"><dt>Observaciones</dt><dd>{{ s.observaciones || '—' }}</dd></div>
                      </dl>
                      <div class="actions acts" style="margin-top: 14px">
                        @if (puede.modificar) { <button type="button" class="primary sm" (click)="editando.set(true)">Modificar</button> }
                        @if (puede.eliminar) { <button type="button" class="ghost sm danger" [disabled]="busy()" (click)="eliminar(s)">Eliminar</button> }
                      </div>
                    }
                  </td>
                </tr>
              }
            }
          </tbody>
        </table>
        @if (cargando()) { <p class="hint">Cargando…</p> }
        @if (!cargando() && !servicios().length && !error()) { <p class="hint">{{ tr('flota.vacio_servicios') }}</p> }
      </div>
      @if (paginas() > 1) {
        <nav class="pager" aria-label="Páginas">
          <button type="button" class="ghost sm" [disabled]="pagina() <= 1 || cargando()" (click)="cargar(pagina() - 1)">Anterior</button>
          <span>Página {{ pagina() }} de {{ paginas() }}</span>
          <button type="button" class="ghost sm" [disabled]="pagina() >= paginas() || cargando()" (click)="cargar(pagina() + 1)">Siguiente</button>
        </nav>
      }
    </section>

    <ng-template #formulario let-s>
      @let d = form();
      <form class="grid-form" (submit)="$event.preventDefault(); guardar(s)" novalidate [attr.aria-label]="s ? 'Modificar el servicio ' + s.codigo + ' de ' + s.punto_codigo : 'Alta de servicio'">
        <label class="field wide" [class.bad]="bad('punto_id')">Punto de entrega
          <select id="fs-f-punto" [disabled]="!!s" (change)="setPunto($any($event.target).value)">
            <option value="" [selected]="!d.punto_id">Elige un punto</option>
            @for (p of puntos(); track p.id) { <option [value]="p.id" [selected]="d.punto_id === p.id">{{ p.codigo }} · {{ p.nombre_comercio }}</option> }
            @if (s && !conocido(s.punto_id)) { <option [value]="s.punto_id" selected>{{ s.punto_codigo }} · {{ s.punto_nombre }}</option> }
          </select>
        </label>
        <label class="field" [class.bad]="bad('codigo')">Número
          <input id="fs-f-codigo" type="text" inputmode="numeric" maxlength="9" placeholder="El siguiente libre" [disabled]="!!s" [value]="d.codigo" (input)="set('codigo', $any($event.target).value)">
        </label>
        <label class="field" [class.bad]="bad('fecha')">Fecha
          <input id="fs-f-fecha" type="date" [value]="d.fecha" (change)="set('fecha', $any($event.target).value)">
        </label>
        <label class="field" [class.bad]="bad('tipo')">Tipo
          <select id="fs-f-tipo" (change)="set('tipo', $any($event.target).value)">
            @for (t of tipos; track t[0]) { <option [value]="t[0]" [selected]="d.tipo === t[0]">{{ t[1] }}</option> }
          </select>
        </label>
        <label class="field" [class.bad]="bad('vehiculo_id')">Vehículo
          <select id="fs-f-vehiculo" (change)="set('vehiculo_id', $any($event.target).value)">
            <option value="" [selected]="!d.vehiculo_id">Elige un vehículo</option>
            @for (v of vehiculos(); track v.id) { <option [value]="v.id" [selected]="d.vehiculo_id === v.id">{{ v.matricula }} · {{ TIPOS_VEHICULO[v.tipo] }} · {{ v.base }}</option> }
          </select>
        </label>
        <label class="field" [class.bad]="bad('ruta_fija_id')">Ruta fija
          <select id="fs-f-ruta" (change)="set('ruta_fija_id', $any($event.target).value)">
            <option value="" [selected]="!d.ruta_fija_id">La del vehículo, si pasa por el punto</option>
            @for (r of rutasDelPunto(); track r.id) { <option [value]="r.id" [selected]="d.ruta_fija_id === r.id">{{ r.codigo }} · {{ r.nombre }}</option> }
          </select>
        </label>
        <label class="field full" [class.bad]="bad('observaciones')">Observaciones (opcional)
          <input id="fs-f-obs" type="text" maxlength="255" [value]="d.observaciones" (input)="set('observaciones', $any($event.target).value)">
        </label>
        <div class="full actions">
          <button type="submit" class="primary" [disabled]="busy()">{{ s ? 'Guardar cambios' : 'Dar de alta' }}</button>
          <button type="button" class="ghost" (click)="s ? editando.set(false) : abierto.set(null)">Cancelar</button>
        </div>
      </form>
    </ng-template>
  `,
})
export class ServiciosPanel {
  private readonly api = inject(ServiciosApi);
  private readonly flota = inject(FlotaApi);
  private readonly puntosApi = inject(PuntosApi);
  private readonly auth = inject(AuthService);

  protected readonly tr = tr;
  protected readonly fecha = fecha;
  protected readonly clave = clave;
  protected readonly TIPOS = TIPOS_SERVICIO;
  protected readonly TIPOS_VEHICULO = TIPOS_VEHICULO;
  protected readonly tipos = Object.entries(TIPOS_SERVICIO) as [TipoServicio, string][];
  protected readonly puede = {
    crear: this.auth.hasPermission('reparto.rutas_crear'),
    modificar: this.auth.hasPermission('reparto.rutas_modificar'),
    eliminar: this.auth.hasPermission('reparto.rutas_eliminar'),
  };

  protected readonly servicios = signal<Servicio[]>([]);
  protected readonly total = signal(0);
  protected readonly pagina = signal(1);
  protected readonly paginas = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  protected readonly filtro = signal({ punto_id: '', vehiculo_id: '', desde: '', hasta: '' });
  protected readonly puntos = signal<PuntoListado[]>([]);
  protected readonly vehiculos = signal<Vehiculo[]>([]);
  /** Rutas fijas de alta que pasan por el punto elegido en el formulario. */
  protected readonly rutasDelPunto = signal<RutaFija[]>([]);
  protected readonly abierto = signal<string | null>(null);
  protected readonly editando = signal(false);
  protected readonly form = signal<DatosServicio>(servicioVacio());
  protected readonly cargando = signal(false);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  private readonly campoMal = signal<string | null>(null);

  constructor() {
    this.puntosApi.puntos({ estado: 'alta', tam: 200 }).subscribe({ next: (p) => this.puntos.set(p.datos), error: () => this.puntos.set([]) });
    this.flota.vehiculos({ estado: 'alta', tam: 200 }).subscribe({ next: (p) => this.vehiculos.set(p.datos), error: () => this.vehiculos.set([]) });
    this.cargar(1);
  }

  protected cargar(pagina: number): void {
    this.cargando.set(true);
    this.api.servicios({ ...this.filtro(), pagina, tam: TAM }).subscribe({
      next: (p) => {
        this.servicios.set(p.datos);
        this.total.set(p.total);
        this.pagina.set(p.pagina);
        this.cargando.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected filtrar(campo: 'punto_id' | 'vehiculo_id' | 'desde' | 'hasta', v: string): void {
    this.filtro.update((f) => ({ ...f, [campo]: v }));
    this.cargar(1);
  }

  protected conocido(puntoId: string): boolean {
    return this.puntos().some((p) => p.id === puntoId);
  }

  protected abrir(s: Servicio | 'nuevo'): void {
    this.error.set(null);
    this.notice.set(null);
    this.campoMal.set(null);
    const id = s === 'nuevo' ? 'nuevo' : clave(s);
    if (this.abierto() === id) {
      this.abierto.set(null);
      return;
    }
    this.abierto.set(id);
    this.editando.set(s === 'nuevo');
    const d = s === 'nuevo' ? { ...servicioVacio(), punto_id: this.filtro().punto_id, vehiculo_id: this.filtro().vehiculo_id } : formularioDeServicio(s);
    this.form.set(d);
    this.cargarRutas(d.punto_id);
  }

  protected setPunto(id: string): void {
    this.form.update((f) => ({ ...f, punto_id: id, ruta_fija_id: '' }));
    this.cargarRutas(id);
  }

  private cargarRutas(puntoId: string): void {
    if (!puntoId) {
      this.rutasDelPunto.set([]);
      return;
    }
    this.flota.rutasFijas({ estado: 'alta', punto_id: puntoId }).subscribe({ next: (r) => this.rutasDelPunto.set(r), error: () => this.rutasDelPunto.set([]) });
  }

  protected set(campo: Exclude<keyof DatosServicio, 'punto_id'>, v: string): void {
    this.form.update((f) => ({ ...f, [campo]: v }));
  }

  protected guardar(s: Servicio | null): void {
    const d = this.form();
    if (!s) {
      this.hacer(this.api.crear(d), (n) => `Servicio ${n?.codigo ?? ''} de ${n?.punto_codigo ?? ''} dado de alta.`, () => this.abierto.set(null));
      return;
    }
    const cambios = cambiosDeServicio(s, d);
    if (!Object.keys(cambios).length) {
      this.editando.set(false);
      return;
    }
    this.hacer(this.api.modificar(s, cambios), () => `Servicio ${s.codigo} de ${s.punto_codigo} guardado.`, () => this.editando.set(false));
  }

  protected eliminar(s: Servicio): void {
    this.hacer(this.api.eliminar(s), () => `Servicio ${s.codigo} de ${s.punto_codigo} eliminado.`, () => this.abierto.set(null));
  }

  private hacer<T>(op: Observable<T>, mensaje: (r: T | undefined) => string, despues: () => void): void {
    if (this.busy()) return;
    this.busy.set(true);
    this.error.set(null);
    this.campoMal.set(null);
    op.subscribe({
      next: (r) => {
        this.busy.set(false);
        this.notice.set(mensaje(r ?? undefined));
        despues();
        this.cargar(this.pagina());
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
