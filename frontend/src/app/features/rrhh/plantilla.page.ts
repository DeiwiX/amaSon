import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { Observable } from 'rxjs';
import { DEPARTMENT_NAMES } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { EmpleadoFichaPanel } from './empleado-ficha';
import {
  Ausencia,
  AusenciaCalendario,
  EmpleadoListado,
  EstadoAusencia,
  EstadoEmpleado,
  Horario,
  RrhhApi,
  TipoAusencia,
  Turno,
} from './rrhh.api';
import { DIAS, DIAS_CORTOS, ESTADOS_AUSENCIA, TIPOS_AUSENCIA, errorRrhh, fecha, horas, resumenHorario, tr } from './rrhh.textos';

export type Pestana = 'empleados' | 'horarios' | 'ausencias' | 'calendario';

const TAM = 50;

/** Una fila del editor de horario: un día con hasta dos tramos. */
export interface DiaEditor {
  dia: number;
  tramos: { inicio: string; fin: string }[];
}

/** Turnos → filas del editor (los 7 días, con sus tramos). */
export function editorDe(turnos: Turno[]): DiaEditor[] {
  return [1, 2, 3, 4, 5, 6, 7].map((dia) => ({
    dia,
    tramos: turnos.filter((t) => t.dia_semana === dia).map((t) => ({ inicio: t.hora_inicio, fin: t.hora_fin })),
  }));
}

/** Filas del editor → turnos para el servidor (los tramos vacíos no cuentan). */
export function turnosDe(dias: DiaEditor[]): Turno[] {
  return dias.flatMap((d) => d.tramos.filter((t) => t.inicio && t.fin).map((t) => ({ dia_semana: d.dia, hora_inicio: t.inicio, hora_fin: t.fin })));
}

/** Primer y último día (AAAA-MM-DD) del mes `mes` (AAAA-MM). */
export function limitesMes(mes: string): { desde: string; hasta: string; dias: number } {
  const [a, m] = mes.split('-').map(Number);
  const dias = new Date(Date.UTC(a, m, 0)).getUTCDate();
  return { desde: `${mes}-01`, hasta: `${mes}-${String(dias).padStart(2, '0')}`, dias };
}

/** Filas del calendario: una por empleado, con el tipo de cada día del mes (o null). */
export function filasCalendario(ausencias: AusenciaCalendario[], mes: string): { nombre: string; codigo: string; departamento: string; dias: ('vacaciones' | 'ausencia' | null)[] }[] {
  const { dias } = limitesMes(mes);
  const filas = new Map<string, { nombre: string; codigo: string; departamento: string; dias: ('vacaciones' | 'ausencia' | null)[] }>();
  for (const a of ausencias) {
    let f = filas.get(a.empleado_id);
    if (!f) {
      f = { nombre: `${a.apellidos}, ${a.nombre}`, codigo: a.codigo, departamento: a.departamento, dias: Array(dias).fill(null) };
      filas.set(a.empleado_id, f);
    }
    for (let d = 1; d <= dias; d++) {
      const iso = `${mes}-${String(d).padStart(2, '0')}`;
      if (iso >= a.desde && iso <= a.hasta) f.dias[d - 1] = a.tipo;
    }
  }
  return [...filas.values()].sort((x, y) => x.nombre.localeCompare(y.nombre, 'es'));
}

const hoy = (): string => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};

/**
 * Plantilla (RF-04, RF-118, PI-101, PI-03): empleados, horarios, ausencias y calendario.
 * Cada pestaña sale según el permiso: administración lo tiene todo; un jefe de departamento ve y
 * cambia los horarios de su departamento (§8.1). La interfaz solo oculta: el servidor decide (RNF-05).
 * [PROVISIONAL · PI-112] Datos de RR. HH. pendientes de validación legal; en la demo, ficticios.
 */
@Component({
  selector: 'app-plantilla-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, EmpleadoFichaPanel],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './plantilla.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../panel/users.page.css', './rrhh.css'],
})
export class PlantillaPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly packages = inject(PackageService);
  private readonly api = inject(RrhhApi);

  protected readonly tr = tr;
  protected readonly fecha = fecha;
  protected readonly horas = horas;
  protected readonly resumenHorario = resumenHorario;
  protected readonly DIAS = DIAS;
  protected readonly DIAS_CORTOS = DIAS_CORTOS;
  protected readonly TIPOS = TIPOS_AUSENCIA;
  protected readonly ESTADOS = ESTADOS_AUSENCIA;
  protected readonly tipos = Object.entries(TIPOS_AUSENCIA) as [TipoAusencia, string][];
  protected readonly departamentos = Object.entries(DEPARTMENT_NAMES);
  protected readonly nombreDep = DEPARTMENT_NAMES;

  protected readonly puede = {
    empleados: this.auth.hasPermission('rrhh.empleados_ver'),
    crear: this.auth.hasPermission('rrhh.empleados_crear'),
    horarios: this.auth.hasPermission('rrhh.horarios_ver'),
    cambiarHorario: this.auth.hasPermission('rrhh.horarios_gestionar'),
    ausencias: this.auth.hasPermission('rrhh.ausencias_ver'),
    gestionarAusencias: this.auth.hasPermission('rrhh.ausencias_gestionar'),
  };
  protected readonly pestanas = (
    [
      ['empleados', this.puede.empleados],
      ['horarios', this.puede.horarios],
      ['ausencias', this.puede.ausencias],
      ['calendario', this.puede.horarios],
    ] as [Pestana, boolean][]
  ).filter(([, ok]) => ok).map(([p]) => p);
  protected readonly pestana = signal<Pestana>(this.pestanaInicial());

  protected readonly error = signal<string | null>(null);
  protected readonly badField = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly busy = signal(false);

  // ---- Empleados ----
  protected readonly empleados = signal<EmpleadoListado[]>([]);
  protected readonly totalEmpleados = signal(0);
  protected readonly paginaEmpleados = signal(1);
  protected readonly buscar = signal('');
  protected readonly estado = signal<EstadoEmpleado | ''>('alta');
  protected readonly departamento = signal('');
  protected readonly soloRepartidores = signal(false);
  protected readonly openId = signal<string | null>(null);
  /** Cuenta de la que se copian los datos al abrir una ficha nueva desde «Gestión de cuentas» o «Mi ficha». */
  protected readonly cuentaNueva = signal<string | null>(null);
  protected readonly paginasEmpleados = computed(() => Math.max(1, Math.ceil(this.totalEmpleados() / TAM)));
  private timer: ReturnType<typeof setTimeout> | undefined;

  // ---- Horarios ----
  protected readonly horariosLista = signal<Horario[]>([]);
  protected readonly editando = signal<Horario | null>(null);
  protected readonly editor = signal<DiaEditor[]>([]);
  protected readonly vigenteDesde = signal(hoy());

  // ---- Ausencias ----
  protected readonly ausenciasLista = signal<Ausencia[]>([]);
  protected readonly totalAusencias = signal(0);
  protected readonly estadoAusencia = signal<EstadoAusencia | ''>('solicitada');
  protected readonly registrando = signal(false);
  /** Empleados de alta para el desplegable del registro. */
  protected readonly elegibles = signal<EmpleadoListado[]>([]);
  protected readonly nueva = signal<{ empleado_id: string; tipo: TipoAusencia; desde: string; hasta: string }>({ empleado_id: '', tipo: 'vacaciones', desde: hoy(), hasta: hoy() });

  // ---- Calendario ----
  protected readonly mes = signal(hoy().slice(0, 7));
  protected readonly calendario = signal<AusenciaCalendario[]>([]);
  protected readonly filas = computed(() => filasCalendario(this.calendario(), this.mes()));
  protected readonly diasMes = computed(() => {
    const { dias } = limitesMes(this.mes());
    const [a, m] = this.mes().split('-').map(Number);
    return Array.from({ length: dias }, (_, i) => {
      const dow = new Date(Date.UTC(a, m - 1, i + 1)).getUTCDay();
      return { n: i + 1, letra: DIAS_CORTOS[(dow + 6) % 7], finde: dow === 0 || dow === 6 };
    });
  });
  protected readonly nombreMes = computed(() => {
    const [a, m] = this.mes().split('-').map(Number);
    const t = new Date(Date.UTC(a, m - 1, 1)).toLocaleDateString('es-ES', { month: 'long', year: 'numeric', timeZone: 'UTC' });
    return t.charAt(0).toUpperCase() + t.slice(1);
  });

  constructor() {
    this.abrirDesdeEnlace();
    this.cargar();
  }

  /**
   * `?ficha=<id>` abre esa ficha para verla y editarla; `?ficha=nuevo&cuenta=<id>` abre el alta ya
   * rellena con los datos de esa cuenta. Se usa desde «Gestión de cuentas» y desde «Mi ficha».
   */
  private abrirDesdeEnlace(): void {
    const q = this.route.snapshot.queryParamMap;
    const ficha = q.get('ficha');
    if (!ficha || !this.puede.empleados || (ficha === 'nuevo' && !this.puede.crear)) return;
    this.pestana.set('empleados');
    this.openId.set(ficha);
    this.cuentaNueva.set(ficha === 'nuevo' ? q.get('cuenta') : null);
  }

  private pestanaInicial(): Pestana {
    const pedida = this.route.snapshot.queryParamMap.get('pestana') as Pestana | null;
    const disponibles = this.pestanas;
    return pedida && disponibles.includes(pedida) ? pedida : (disponibles[0] ?? 'horarios');
  }

  protected nombrePestana(p: Pestana): string {
    return tr(`plantilla.pestana_${p}`);
  }

  protected cambiarPestana(p: Pestana): void {
    if (p === this.pestana()) return;
    this.pestana.set(p);
    this.error.set(null);
    this.notice.set(null);
    this.router.navigate([], { relativeTo: this.route, queryParams: { pestana: p }, replaceUrl: true });
    this.cargar();
  }

  protected cargar(): void {
    this.error.set(null);
    this.badField.set(null);
    switch (this.pestana()) {
      case 'empleados': return this.cargarEmpleados(1);
      case 'horarios': return this.cargarHorarios();
      case 'ausencias': return this.cargarAusencias();
      case 'calendario': return this.cargarCalendario();
    }
  }

  // ---------- Empleados ----------

  protected cargarEmpleados(pagina: number): void {
    this.loading.set(true);
    this.api.empleados({
      pagina, tam: TAM, buscar: this.buscar().trim(), estado: this.estado(), departamento: this.departamento(),
      es_repartidor: this.soloRepartidores() ? true : null,
    }).subscribe({
      next: (p) => {
        this.empleados.set(p.datos);
        this.totalEmpleados.set(p.total);
        this.paginaEmpleados.set(p.pagina);
        this.loading.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected setBuscar(v: string): void {
    this.buscar.set(v);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.cargarEmpleados(1), 300);
  }

  protected setFiltro(campo: 'estado' | 'departamento', v: string): void {
    if (campo === 'estado') this.estado.set(v as EstadoEmpleado | '');
    else this.departamento.set(v);
    this.cargar();
  }

  protected setRepartidores(v: boolean): void {
    this.soloRepartidores.set(v);
    this.cargarEmpleados(1);
  }

  protected abrir(id: string): void {
    this.notice.set(null);
    this.cuentaNueva.set(null);
    this.openId.set(this.openId() === id ? null : id);
  }

  protected trasCambio(e: { message: string; id?: string }): void {
    this.notice.set(e.message);
    if (e.id) this.openId.set(e.id);
    this.cargarEmpleados(this.paginaEmpleados());
  }

  // ---------- Horarios ----------

  protected cargarHorarios(): void {
    this.loading.set(true);
    this.api.horarios({ departamento: this.departamento() || undefined, tam: 200 }).subscribe({
      next: (p) => {
        this.horariosLista.set(p.datos);
        this.loading.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected editarHorario(h: Horario): void {
    this.notice.set(null);
    this.error.set(null);
    this.badField.set(null);
    if (this.editando()?.empleado_id === h.empleado_id) {
      this.editando.set(null);
      return;
    }
    this.editando.set(h);
    this.editor.set(editorDe(h.turnos));
    this.vigenteDesde.set(hoy());
  }

  protected setTramo(dia: number, i: number, campo: 'inicio' | 'fin', v: string): void {
    this.editor.update((ds) => ds.map((d) => (d.dia !== dia ? d : { ...d, tramos: d.tramos.map((t, j) => (j === i ? { ...t, [campo]: v } : t)) })));
  }

  protected anadirTramo(dia: number): void {
    this.editor.update((ds) => ds.map((d) => (d.dia !== dia ? d : { ...d, tramos: [...d.tramos, { inicio: '', fin: '' }] })));
  }

  protected quitarTramo(dia: number, i: number): void {
    this.editor.update((ds) => ds.map((d) => (d.dia !== dia ? d : { ...d, tramos: d.tramos.filter((_, j) => j !== i) })));
  }

  /** Copia el horario del lunes al resto de días laborables. */
  protected copiarLunes(): void {
    this.editor.update((ds) => {
      const lunes = ds[0].tramos;
      return ds.map((d) => (d.dia >= 2 && d.dia <= 5 ? { ...d, tramos: lunes.map((t) => ({ ...t })) } : d));
    });
  }

  protected guardarHorario(): void {
    const h = this.editando();
    if (!h) return;
    this.hacer(this.api.cambiarHorario(h.empleado_id, this.vigenteDesde(), turnosDe(this.editor())), `Horario de ${h.nombre} ${h.apellidos} guardado desde el ${fecha(this.vigenteDesde())}.`, () => {
      this.editando.set(null);
      this.cargarHorarios();
    });
  }

  // ---------- Ausencias ----------

  protected cargarAusencias(): void {
    this.loading.set(true);
    this.api.ausencias({ estado: this.estadoAusencia(), departamento: this.departamento(), tam: 200 }).subscribe({
      next: (p) => {
        this.ausenciasLista.set(p.datos);
        this.totalAusencias.set(p.total);
        this.loading.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected setEstadoAusencia(v: string): void {
    this.estadoAusencia.set(v as EstadoAusencia | '');
    this.cargarAusencias();
  }

  protected abrirRegistro(): void {
    this.registrando.set(!this.registrando());
    this.badField.set(null);
    if (this.registrando() && !this.elegibles().length && this.puede.empleados) {
      this.api.empleados({ estado: 'alta', tam: 200 }).subscribe({ next: (p) => this.elegibles.set(p.datos), error: () => this.elegibles.set([]) });
    }
  }

  protected setNueva(campo: 'empleado_id' | 'tipo' | 'desde' | 'hasta', v: string): void {
    this.nueva.update((n) => ({ ...n, [campo]: v }));
  }

  protected registrar(): void {
    const n = this.nueva();
    this.hacer(this.api.registrarAusencia(n.empleado_id, n.tipo, n.desde, n.hasta), `${TIPOS_AUSENCIA[n.tipo]} registrada y aprobada.`, () => {
      this.registrando.set(false);
      this.cargarAusencias();
    });
  }

  protected resolver(a: Ausencia, aprobar: boolean): void {
    const op = aprobar ? this.api.aprobar(a.id) : this.api.rechazar(a.id);
    this.hacer(op, `${aprobar ? 'Aprobada' : 'Rechazada'} la solicitud de ${a.empleado_nombre} ${a.empleado_apellidos}. Le llega un aviso.`, () => this.cargarAusencias());
  }

  protected anular(a: Ausencia): void {
    this.hacer(this.api.anular(a.id), `Anulada la ausencia de ${a.empleado_nombre} ${a.empleado_apellidos}.`, () => this.cargarAusencias());
  }

  // ---------- Calendario ----------

  protected cargarCalendario(): void {
    const { desde, hasta } = limitesMes(this.mes());
    this.loading.set(true);
    this.api.calendario(desde, hasta, this.departamento() || undefined).subscribe({
      next: (r) => {
        this.calendario.set(r.datos);
        this.loading.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected moverMes(delta: number): void {
    const [a, m] = this.mes().split('-').map(Number);
    const d = new Date(Date.UTC(a, m - 1 + delta, 1));
    this.mes.set(`${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, '0')}`);
    this.cargarCalendario();
  }

  // ---------- Común ----------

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
    const { campo, texto } = errorRrhh(e);
    this.badField.set(campo);
    this.error.set(texto);
  }

  protected bad(campo: string): boolean {
    return this.badField() === campo;
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
