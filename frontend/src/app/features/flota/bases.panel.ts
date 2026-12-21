import { NgTemplateOutlet } from '@angular/common';
import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { Observable } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { Base, DatosBase, EstadoFlota, FlotaApi } from './flota.api';
import { errorFlota, fecha, tr } from './flota.textos';

const baseVacia = (): DatosBase => ({ codigo: '', nombre: '', linea1: '', codigo_postal: '', localidad: '', provincia: '' });

export function formularioDeBase(b: Base): DatosBase {
  return {
    codigo: b.codigo, nombre: b.nombre, linea1: b.direccion?.linea1 ?? '', codigo_postal: b.direccion?.codigo_postal ?? '',
    localidad: b.direccion?.localidad ?? '', provincia: b.direccion?.provincia ?? '',
  };
}

/**
 * Pestaña «Bases» de Flota (bloque 2 de la hoja del cliente, ADR-0027): alta, consulta, edición,
 * baja y borrado de las bases de las que salen los vehículos y las rutas fijas. Permisos
 * `flota.vehiculos_*`; la interfaz solo oculta, el servidor decide (RNF-05).
 */
@Component({
  selector: 'app-flota-bases',
  imports: [Icon, NgTemplateOutlet],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', '../rrhh/rrhh.css', './flota.css'],
  styles: ':host { display: flex; flex-direction: column; gap: 16px; }',
  template: `
    @if (error()) { <p class="error" role="alert">{{ error() }}</p> }
    @if (notice()) { <p class="notice" role="status">{{ notice() }}</p> }
    @if (abierta() === 'nueva') {
      <section class="card editor anim-fade-up" aria-labelledby="fb-nueva-h">
        <div class="ed-head">
          <h2 id="fb-nueva-h">{{ tr('flota.nueva_base') }}</h2>
          <button type="button" class="ghost icon-btn" (click)="abierta.set(null)" aria-label="Cerrar"><app-icon name="close" [size]="16" /></button>
        </div>
        <ng-container [ngTemplateOutlet]="formulario" [ngTemplateOutletContext]="{ $implicit: null }" />
      </section>
    }
    <section class="card anim-fade-up" aria-labelledby="fb-h">
      <div class="filters">
        <h2 id="fb-h">{{ bases().length }} {{ bases().length === 1 ? 'base' : 'bases' }}</h2>
        @if (puede.crear) {
          <button type="button" class="ghost" (click)="abrir('nueva')" [attr.aria-expanded]="abierta() === 'nueva'"><app-icon name="plus" [size]="14" /> {{ tr('flota.nueva_base') }}</button>
        }
      </div>
      <div class="filters">
        <label class="sr-only" for="fb-estado">Estado</label>
        <select id="fb-estado" (change)="setEstado($any($event.target).value)">
          <option value="alta" [selected]="estado() === 'alta'">De alta</option>
          <option value="baja" [selected]="estado() === 'baja'">De baja</option>
          <option value="" [selected]="estado() === ''">Todas</option>
        </select>
      </div>
      <p class="hint">{{ tr('flota.bases_ayuda') }}</p>
      <div class="table-wrap">
        <table>
          <thead><tr><th>Código</th><th>Nombre</th><th>Dirección</th><th>Vehículos</th><th>Rutas fijas</th><th><span class="sr-only">Acciones</span></th></tr></thead>
          <tbody>
            @for (b of bases(); track b.id) {
              <tr [class.off]="b.estado === 'baja'" [class.sel]="b.id === abierta()">
                <td class="mono"><strong>{{ b.codigo }}</strong>@if (b.estado === 'baja') { <span class="st baja">de baja</span> }</td>
                <td>{{ b.nombre }}</td>
                <td>{{ direccion(b) || '—' }}</td>
                <td class="mono">{{ b.vehiculos }}</td>
                <td class="mono">{{ b.rutas }}</td>
                <td><button type="button" class="ghost sm" (click)="abrir(b)" [attr.aria-expanded]="abierta() === b.id" [attr.aria-label]="'Ficha de la base ' + b.codigo">Ficha</button></td>
              </tr>
              @if (abierta() === b.id) {
                <tr class="detail">
                  <td colspan="6">
                    @if (editando()) {
                      <ng-container [ngTemplateOutlet]="formulario" [ngTemplateOutletContext]="{ $implicit: b }" />
                    } @else {
                      <dl class="ficha">
                        <div><dt>Alta</dt><dd>{{ fecha(b.fecha_alta) }}</dd></div>
                        @if (b.estado === 'baja') {
                          <div><dt>Baja</dt><dd>{{ fecha(b.fecha_baja) }}</dd></div>
                          <div class="wide"><dt>Motivo de la baja</dt><dd>{{ b.motivo_baja || '—' }}</dd></div>
                        }
                      </dl>
                      <div class="actions acts" style="margin-top: 14px">
                        @if (b.estado === 'alta') {
                          @if (puede.modificar) { <button type="button" class="primary sm" (click)="editando.set(true)">Modificar</button> }
                        } @else {
                          @if (puede.baja) { <button type="button" class="ghost sm" [disabled]="busy()" (click)="reactivar(b)">Reactivar</button> }
                          @if (puede.eliminar) { <button type="button" class="ghost sm danger" [disabled]="busy()" (click)="eliminar(b)">Eliminar</button> }
                        }
                      </div>
                      @if (b.estado === 'alta' && puede.baja) {
                        <form class="baja-form" (submit)="$event.preventDefault(); darDeBaja(b)" novalidate aria-label="Dar de baja la base">
                          <label class="field grow" [class.bad]="bad('motivo')">Motivo de la baja
                            <input id="fb-motivo" type="text" maxlength="255" [value]="motivo()" (input)="motivo.set($any($event.target).value)">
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
        @if (!cargando() && !bases().length && !error()) { <p class="hint">{{ tr('flota.vacio_bases') }}</p> }
      </div>
    </section>

    <ng-template #formulario let-b>
      @let d = form();
      <form class="grid-form" (submit)="$event.preventDefault(); guardar(b)" novalidate [attr.aria-label]="b ? 'Modificar la base ' + b.codigo : 'Alta de base'">
        <label class="field" [class.bad]="bad('codigo')">Código
          <input id="fb-codigo" type="text" maxlength="10" autocomplete="off" placeholder="MLG" [value]="d.codigo" [disabled]="!!b" (input)="set('codigo', $any($event.target).value)">
        </label>
        <label class="field wide" [class.bad]="bad('nombre')">Nombre
          <input id="fb-nombre" type="text" maxlength="100" placeholder="Málaga centro" [value]="d.nombre" (input)="set('nombre', $any($event.target).value)">
        </label>
        <label class="field wide" [class.bad]="bad('direccion') || bad('linea1')">Dirección (opcional)
          <input id="fb-linea1" type="text" maxlength="200" placeholder="Calle y número" [value]="d.linea1" (input)="set('linea1', $any($event.target).value)">
        </label>
        <label class="field" [class.bad]="bad('codigo_postal')">Código postal
          <input id="fb-cp" type="text" inputmode="numeric" maxlength="5" [value]="d.codigo_postal" (input)="set('codigo_postal', $any($event.target).value)">
        </label>
        <label class="field" [class.bad]="bad('localidad')">Localidad
          <input id="fb-localidad" type="text" maxlength="100" [value]="d.localidad" (input)="set('localidad', $any($event.target).value)">
        </label>
        <label class="field" [class.bad]="bad('provincia')">Provincia
          <input id="fb-provincia" type="text" maxlength="100" [value]="d.provincia" (input)="set('provincia', $any($event.target).value)">
        </label>
        <div class="full actions">
          <button type="submit" class="primary" [disabled]="busy()">{{ b ? 'Guardar cambios' : 'Dar de alta' }}</button>
          <button type="button" class="ghost" (click)="b ? editando.set(false) : abierta.set(null)">Cancelar</button>
        </div>
      </form>
    </ng-template>
  `,
})
export class BasesPanel {
  private readonly api = inject(FlotaApi);
  private readonly auth = inject(AuthService);

  protected readonly tr = tr;
  protected readonly fecha = fecha;
  protected readonly puede = {
    crear: this.auth.hasPermission('flota.vehiculos_crear'),
    modificar: this.auth.hasPermission('flota.vehiculos_modificar'),
    baja: this.auth.hasPermission('flota.vehiculos_dar_baja'),
    eliminar: this.auth.hasPermission('flota.vehiculos_eliminar'),
  };

  protected readonly bases = signal<Base[]>([]);
  protected readonly estado = signal<EstadoFlota | ''>('alta');
  protected readonly abierta = signal<string | null>(null);
  protected readonly editando = signal(false);
  protected readonly form = signal<DatosBase>(baseVacia());
  protected readonly motivo = signal('');
  protected readonly cargando = signal(false);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  private readonly campoMal = signal<string | null>(null);

  constructor() {
    this.cargar();
  }

  protected cargar(): void {
    this.cargando.set(true);
    this.api.bases(this.estado()).subscribe({
      next: (b) => {
        this.bases.set(b);
        this.cargando.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected setEstado(v: string): void {
    this.estado.set(v as EstadoFlota | '');
    this.cargar();
  }

  protected direccion(b: Base): string {
    const d = b.direccion;
    return d ? [d.linea1, [d.codigo_postal, d.localidad].filter(Boolean).join(' ')].filter(Boolean).join(', ') : '';
  }

  protected abrir(b: Base | 'nueva'): void {
    this.error.set(null);
    this.notice.set(null);
    this.campoMal.set(null);
    const id = b === 'nueva' ? 'nueva' : b.id;
    if (this.abierta() === id) {
      this.abierta.set(null);
      return;
    }
    this.abierta.set(id);
    this.motivo.set('');
    this.editando.set(b === 'nueva');
    this.form.set(b === 'nueva' ? baseVacia() : formularioDeBase(b));
  }

  protected set(campo: keyof DatosBase, v: string): void {
    this.form.update((f) => ({ ...f, [campo]: v }));
  }

  protected guardar(b: Base | null): void {
    const d = this.form();
    const op = b ? this.api.modificarBase(b.id, d) : this.api.crearBase(d);
    this.hacer(op, b ? `Base ${b.codigo} guardada.` : `Base ${d.codigo.trim().toUpperCase()} dada de alta.`, () => {
      this.editando.set(false);
      if (!b) this.abierta.set(null);
    });
  }

  protected darDeBaja(b: Base): void {
    this.hacer(this.api.darDeBajaBase(b.id, this.motivo().trim()), `Base ${b.codigo} dada de baja.`, () => this.abierta.set(null));
  }

  protected reactivar(b: Base): void {
    this.hacer(this.api.reactivarBase(b.id), `Base ${b.codigo} reactivada.`, () => this.abierta.set(null));
  }

  protected eliminar(b: Base): void {
    this.hacer(this.api.eliminarBase(b.id), `Base ${b.codigo} eliminada.`, () => this.abierta.set(null));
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
