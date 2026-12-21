import { ChangeDetectionStrategy, Component, computed, effect, inject, input, signal } from '@angular/core';
import { Observable } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { Department } from '../../core/auth/app-modules';
import { DocsApi, PrivilegioConRuta } from '../docs/docs.api';
import { Destinatario, NIVELES, NIVEL_TEXTO, Nivel } from '../docs/docs-permisos';

/**
 * Privilegios de documentos y FTP de una cuenta o de un rol, desde el panel de administración
 * (hoja del cliente, bloque 3; RF-149, RF-141). Son los mismos privilegios por carpeta de
 * «Documentos»: valen igual en la aplicación y en el SFTP y se heredan hacia abajo. Con «escribir»
 * se crean carpetas y se suben archivos, pero lo de otra persona solo lo renombra o lo borra su
 * propietario, quien gestiona la carpeta o la administración. Solo la administración lo ve.
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-privilegios-docs',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <h3>Documentos y FTP</h3>
    <p class="note">Privilegios por carpeta; se heredan hacia abajo y valen igual en «Documentos» y por SFTP.
      Con «Escribir» se crean carpetas y se suben archivos, pero lo de otra persona solo lo renombra o lo borra su propietario,
      quien gestiona la carpeta o administración.</p>
    @if (error()) { <p class="error" role="alert">{{ error() }}</p> }
    @if (cargando()) {
      <p class="note">Cargando privilegios…</p>
    } @else if (!disponible()) {
      <p class="note">La gestión documental no está activa en este servidor.</p>
    } @else {
      @if (asignaciones().length) {
        <ul class="grants">
          @for (p of asignaciones(); track p.id) {
            <li>
              <span class="g-main"><strong>{{ p.carpeta_ruta }}</strong>
                @if (p.departamento) { <span class="chip">solo {{ nombreDepto(p.departamento) }}</span> }</span>
              <label class="field"><span class="sr">Nivel en {{ p.carpeta_ruta }}</span>
                <select [disabled]="busy()" (change)="cambiar(p, $any($event.target).value)">
                  @for (n of niveles; track n) { <option [value]="n" [selected]="n === p.nivel">{{ nivelTexto[n].nombre }}</option> }
                </select>
              </label>
              <button type="button" class="ghost danger" [disabled]="busy()" (click)="retirar(p)" [attr.aria-label]="'Retirar el privilegio en ' + p.carpeta_ruta">Retirar</button>
            </li>
          }
        </ul>
      } @else {
        <p class="note">{{ esRol() ? 'Este rol' : 'Esta cuenta' }} no tiene privilegios propios en ninguna carpeta{{ esRol() ? '' : ' (puede tenerlos por sus roles)' }}.</p>
      }
      <form class="row grant" (submit)="$event.preventDefault(); dar()" novalidate>
        <label class="field grow">Carpeta
          <select (change)="carpeta.set($any($event.target).value)">
            <option value="" [selected]="!carpeta()">Elige una carpeta</option>
            @for (c of carpetas(); track c.id) { <option [value]="c.id" [selected]="c.id === carpeta()">{{ c.ruta }}</option> }
          </select>
        </label>
        @if (esRol()) {
          <label class="field">Departamento
            <select (change)="departamento.set($any($event.target).value)">
              <option value="" [selected]="!departamento()">Cualquiera</option>
              @for (d of departamentosActivos(); track d.code) { <option [value]="d.code" [selected]="d.code === departamento()">{{ d.name }}</option> }
            </select>
          </label>
        }
        <label class="field">Nivel
          <select (change)="nivel.set($any($event.target).value)">
            @for (n of niveles; track n) { <option [value]="n" [selected]="n === nivel()">{{ nivelTexto[n].nombre }}</option> }
          </select>
        </label>
        <button type="submit" class="primary" [disabled]="!carpeta() || busy()">Dar privilegio</button>
      </form>
      <p class="note">{{ nivelTexto[nivel()].nombre }}: {{ nivelTexto[nivel()].ayuda }}.</p>
    }
  `,
  styleUrls: ['../../shared/controles.css', './admin-panel.css'],
  styles: [`.sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
    .grants li .field { min-width: 0; }`],
})
export class PrivilegiosDocs {
  private readonly api = inject(DocsApi);

  /** Cuenta (`usuario_id`) o rol (`rol`) cuyos privilegios se enseñan. */
  readonly destinatario = input.required<Destinatario>();
  readonly departments = input<Department[]>([]);

  protected readonly niveles = NIVELES;
  protected readonly nivelTexto = NIVEL_TEXTO;
  protected readonly asignaciones = signal<PrivilegioConRuta[]>([]);
  protected readonly carpetas = signal<{ id: string; ruta: string }[]>([]);
  protected readonly cargando = signal(true);
  protected readonly disponible = signal(true);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly carpeta = signal('');
  protected readonly departamento = signal('');
  protected readonly nivel = signal<Nivel>('leer');

  protected readonly esRol = computed(() => 'rol' in this.destinatario());
  protected readonly departamentosActivos = computed(() => this.departments().filter((d) => d.active));

  constructor() {
    effect(() => {
      this.destinatario();
      this.cargar(true);
    });
  }

  protected nombreDepto(code: string): string {
    return this.departments().find((d) => d.code === code)?.name ?? code;
  }

  /** A quién va una asignación: la cuenta, o el rol con su departamento. */
  private destinoDe(departamento: string | null | undefined): Destinatario {
    const d = this.destinatario();
    return 'rol' in d ? { rol: d.rol, departamento: departamento || null } : d;
  }

  protected dar(): void {
    if (!this.carpeta() || this.busy()) return;
    this.hacer(this.api.asignarPrivilegio(this.carpeta(), this.destinoDe(this.departamento()), this.nivel()), () => this.carpeta.set(''));
  }

  protected cambiar(p: PrivilegioConRuta, nivel: Nivel): void {
    if (nivel === p.nivel || this.busy()) return;
    this.hacer(this.api.asignarPrivilegio(p.carpeta_id, this.destinoDe(p.departamento), nivel));
  }

  protected retirar(p: PrivilegioConRuta): void {
    if (this.busy()) return;
    this.hacer(this.api.retirarPrivilegio(p.carpeta_id, p.id));
  }

  private cargar(inicio = false): void {
    if (inicio) this.cargando.set(true);
    // Para el rol se piden todas sus asignaciones, con o sin departamento.
    const d = this.destinatario();
    this.api.privilegiosDe('rol' in d ? { rol: d.rol } : d).subscribe({
      next: (r) => {
        this.asignaciones.set(r.asignaciones);
        this.carpetas.set(r.carpetas);
        this.disponible.set(true);
        this.cargando.set(false);
      },
      error: (e) => {
        const err = toApiError(e);
        // Sin el módulo docs la ruta no existe: no hay nada que configurar.
        if (err.status === 404) this.disponible.set(false);
        else this.error.set(err.detail || err.title);
        this.cargando.set(false);
      },
    });
  }

  private hacer(op: Observable<unknown>, despues?: () => void): void {
    this.busy.set(true);
    this.error.set(null);
    op.subscribe({
      next: () => {
        this.busy.set(false);
        despues?.();
        this.cargar();
      },
      error: (e) => {
        this.busy.set(false);
        const err = toApiError(e);
        this.error.set(err.detail || err.title);
      },
    });
  }
}
