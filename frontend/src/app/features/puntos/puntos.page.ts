import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { Observable } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { UsuarioListado } from '../../core/auth/ident.models';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { HorarioEditor } from './horario-editor';
import { DatosPunto, EstadoPunto, PuntoFicha, PuntoListado, PuntosApi, Turno, cambiosDePunto, formularioDe } from './puntos.api';
import { DIAS, direccionEnLinea, errorHorario, errorPuntos, euros, fecha, tp, turnosDelDia } from './puntos.textos';

const TAM = 50;

/**
 * Puntos de recogida (RF-58, RN-13, PI-43 a PI-47): listado con filtros y ficha de cada punto con
 * sus datos, condiciones, horario y cuenta del comercio; activar o desactivar, baja, reactivación y
 * eliminación. El alta sale de una solicitud aceptada en «Solicitudes» (RN-13). Cada botón sale según
 * el permiso; la interfaz solo oculta: el servidor decide (RNF-05).
 */
@Component({
  selector: 'app-puntos-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, HorarioEditor],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './puntos.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', '../rrhh/rrhh.css', './puntos.css'],
})
export class PuntosPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(PuntosApi);

  protected readonly tp = tp;
  protected readonly fecha = fecha;
  protected readonly euros = euros;
  protected readonly DIAS = DIAS;
  protected readonly dias = [1, 2, 3, 4, 5, 6, 7];
  protected readonly turnosDelDia = turnosDelDia;
  protected readonly direccionEnLinea = direccionEnLinea;

  protected readonly puede = {
    crear: this.auth.hasPermission('puntos.puntos_crear'),
    modificar: this.auth.hasPermission('puntos.puntos_modificar'),
    baja: this.auth.hasPermission('puntos.puntos_dar_baja'),
    eliminar: this.auth.hasPermission('puntos.puntos_eliminar'),
    solicitudes: this.auth.hasPermission('terceros.solicitudes_ver') && this.auth.isModuleActive('terceros'),
    cuentas: this.auth.hasPermission('ident.usuarios_ver'),
  };

  protected readonly error = signal<string | null>(null);
  protected readonly badField = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly busy = signal(false);

  protected readonly puntos = signal<PuntoListado[]>([]);
  protected readonly total = signal(0);
  protected readonly pagina = signal(1);
  protected readonly paginas = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  protected readonly buscar = signal('');
  protected readonly estado = signal<EstadoPunto | ''>('alta');
  protected readonly activo = signal<'' | 'si' | 'no'>('');
  private timer: ReturnType<typeof setTimeout> | undefined;

  /** Punto abierto y su ficha completa. */
  protected readonly openId = signal<string | null>(null);
  protected readonly ficha = signal<PuntoFicha | null>(null);
  protected readonly editando = signal(false);
  protected readonly form = signal<DatosPunto | null>(null);
  protected readonly horario = signal<Turno[]>([]);
  protected readonly horarioMal = computed(() => errorHorario(this.horario()));
  protected readonly motivoBaja = signal('');
  protected readonly mostrarNuevo = signal(false);
  protected readonly confirmandoEliminar = signal<string | null>(null);

  // Cuenta del comercio
  protected readonly buscandoCuenta = signal(false);
  protected readonly textoCuenta = signal('');
  protected readonly cuentas = signal<UsuarioListado[] | null>(null);
  private timerCuenta: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    // Desde «Solicitudes», tras aceptar a un comercio como punto: /puntos?buscar=PUN-000012.
    const buscar = inject(ActivatedRoute).snapshot.queryParamMap.get('buscar');
    if (buscar) this.buscar.set(buscar);
    this.cargar(1);
  }

  protected cargar(pagina: number): void {
    this.loading.set(true);
    const activo = this.activo() === '' ? '' : this.activo() === 'si';
    this.api.puntos({ pagina, tam: TAM, buscar: this.buscar().trim(), estado: this.estado(), activo }).subscribe({
      next: (p) => {
        this.puntos.set(p.datos);
        this.total.set(p.total);
        this.pagina.set(p.pagina);
        this.loading.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected setBuscar(v: string): void {
    this.buscar.set(v);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.cargar(1), 300);
  }

  protected setEstado(v: string): void {
    this.estado.set(v as EstadoPunto | '');
    this.cargar(1);
  }

  protected setActivo(v: string): void {
    this.activo.set(v as '' | 'si' | 'no');
    this.cargar(1);
  }

  protected abrir(p: PuntoListado): void {
    this.notice.set(null);
    this.error.set(null);
    this.badField.set(null);
    if (this.openId() === p.id) {
      this.openId.set(null);
      return;
    }
    this.openId.set(p.id);
    this.ficha.set(null);
    this.editando.set(false);
    this.motivoBaja.set('');
    this.buscandoCuenta.set(false);
    this.confirmandoEliminar.set(null);
    this.recargarFicha(p.id);
  }

  private recargarFicha(id: string): void {
    this.api.ficha(id).subscribe({
      next: (f) => {
        if (this.openId() !== id) return;
        this.ficha.set(f);
        this.form.set(formularioDe(f));
        this.horario.set(f.horarios.map((t) => ({ ...t })));
      },
      error: (e) => this.fallo(e),
    });
  }

  protected editar(): void {
    const f = this.ficha();
    if (!f) return;
    this.form.set(formularioDe(f));
    this.horario.set(f.horarios.map((t) => ({ ...t })));
    this.editando.set(!this.editando());
  }

  protected setCampo(campo: keyof DatosPunto, v: string): void {
    this.form.update((f) => (f ? { ...f, [campo]: v } : f));
  }

  protected guardar(): void {
    const f = this.ficha();
    const d = this.form();
    if (!f || !d || this.horarioMal()) return;
    const cambios = cambiosDePunto(f, d, this.horario());
    if (!Object.keys(cambios).length) {
      this.editando.set(false);
      return;
    }
    this.hacer(this.api.modificar(f.id, cambios), `Punto ${f.codigo} guardado.`, () => {
      this.editando.set(false);
      this.despues(f.id);
    });
  }

  protected activar(f: PuntoFicha, activo: boolean): void {
    const texto = activo ? 'vuelve a ofrecerse a los clientes' : 'ya no se ofrece a los clientes';
    this.hacer(this.api.activar(f.id, activo), `El punto ${f.codigo} ${texto}.`, () => this.despues(f.id));
  }

  protected darDeBaja(f: PuntoFicha): void {
    this.hacer(this.api.darDeBaja(f.id, this.motivoBaja()), `Punto ${f.codigo} dado de baja.`, () => this.verTodos(f.id));
  }

  protected reactivar(f: PuntoFicha): void {
    this.hacer(this.api.reactivar(f.id), `Punto ${f.codigo} reactivado.`, () => this.verTodos(f.id));
  }

  protected eliminar(f: PuntoFicha): void {
    // Dos pasos, sin ventanas del navegador: el primer clic pide confirmación en la propia ficha.
    if (this.confirmandoEliminar() !== f.id) {
      this.confirmandoEliminar.set(f.id);
      return;
    }
    this.confirmandoEliminar.set(null);
    this.hacer(this.api.eliminar(f.id), `Punto ${f.codigo} eliminado.`, () => {
      this.openId.set(null);
      this.cargar(this.pagina());
    });
  }

  // ---- Cuenta del comercio (P-14) ----

  protected abrirCuenta(): void {
    this.buscandoCuenta.set(!this.buscandoCuenta());
    this.textoCuenta.set('');
    this.cuentas.set(null);
    if (this.buscandoCuenta()) this.buscarCuentas('');
  }

  protected setTextoCuenta(v: string): void {
    this.textoCuenta.set(v);
    clearTimeout(this.timerCuenta);
    this.timerCuenta = setTimeout(() => this.buscarCuentas(v), 300);
  }

  private buscarCuentas(texto: string): void {
    this.api.cuentasComercio(texto).subscribe({ next: (c) => this.cuentas.set(c), error: (e) => this.fallo(e) });
  }

  protected vincular(f: PuntoFicha, u: UsuarioListado): void {
    this.hacer(this.api.vincularCuenta(f.id, u.id), `Cuenta ${u.correo} vinculada al punto ${f.codigo}.`, () => {
      this.buscandoCuenta.set(false);
      this.despues(f.id);
    });
  }

  protected desvincular(f: PuntoFicha): void {
    this.hacer(this.api.desvincularCuenta(f.id), `Cuenta desvinculada del punto ${f.codigo}.`, () => this.despues(f.id));
  }

  // ---- Común ----

  /** Tras una baja o una reactivación: quita el filtro de estado para que la ficha siga a la vista. */
  private verTodos(id: string): void {
    this.estado.set('');
    this.despues(id);
  }

  /** Tras un cambio: vuelve a pedir la página y la ficha abierta. */
  private despues(id: string): void {
    this.cargar(this.pagina());
    this.recargarFicha(id);
  }

  private hacer(op: Observable<unknown>, mensaje: string, despues: () => void): void {
    if (this.busy()) return;
    this.busy.set(true);
    this.error.set(null);
    this.badField.set(null);
    op.subscribe({
      next: () => {
        this.busy.set(false);
        this.notice.set(mensaje);
        despues();
      },
      error: (e) => {
        this.busy.set(false);
        this.fallo(e);
      },
    });
  }

  private fallo(e: unknown): void {
    this.loading.set(false);
    const { campo, texto } = errorPuntos(e);
    this.badField.set(campo);
    this.error.set(texto);
  }

  protected bad(...campos: string[]): boolean {
    return campos.includes(this.badField() ?? '');
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
