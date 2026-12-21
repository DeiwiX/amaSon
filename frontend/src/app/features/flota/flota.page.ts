import { NgTemplateOutlet } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { Observable } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { BasesPanel } from './bases.panel';
import { RutasFijasPanel } from './rutas-fijas.panel';
import { ServiciosPanel } from './servicios.panel';
import {
  Asignacion,
  Base,
  Caracteristica,
  DatosMantenimiento,
  DatosVehiculo,
  EstadoFlota,
  FlotaApi,
  Mantenimiento,
  Repartidor,
  RutaFija,
  Situacion,
  Taller,
  TipoMantenimiento,
  TipoVehiculo,
  Vehiculo,
  cambiosDeVehiculo,
  centimos,
} from './flota.api';
import {
  CARACTERISTICAS,
  SITUACIONES,
  TIPOS_VEHICULO,
  SITUACIONES_ASIGNACION,
  TIPOS_MANTENIMIENTO,
  aUtc,
  errorFlota,
  euros,
  fecha,
  fechaHora,
  km,
  tr,
  urgencia,
} from './flota.textos';

export type PestanaFlota = 'vehiculos' | 'bases' | 'rutas' | 'servicios' | 'mantenimiento' | 'asignaciones' | 'talleres';

const PESTANAS: PestanaFlota[] = ['vehiculos', 'bases', 'rutas', 'servicios', 'mantenimiento', 'asignaciones', 'talleres'];

const TAM = 50;

const hoy = (): string => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};

export const vehiculoVacio = (): DatosVehiculo => ({
  matricula: '', marca: '', modelo: '', carga_max_kg: '', volumen_max_m3: '', caracteristicas: [], tipo: 'furgoneta', base: '', ruta_fija_id: '',
  kilometros: '', taller_id: '', proxima_revision: '', proxima_itv: '',
});

/** Datos del vehículo → formulario. */
export function formularioDe(v: Vehiculo): DatosVehiculo {
  return {
    matricula: v.matricula, marca: v.marca ?? '', modelo: v.modelo ?? '', carga_max_kg: String(v.carga_max_kg),
    volumen_max_m3: v.volumen_max_m3 === null || v.volumen_max_m3 === undefined ? '' : String(v.volumen_max_m3),
    caracteristicas: [...v.caracteristicas], tipo: v.tipo, base: v.base, ruta_fija_id: v.ruta_fija_id ?? '', kilometros: String(v.kilometros), taller_id: v.taller_id ?? '',
    proxima_revision: v.proxima_revision ?? '', proxima_itv: v.proxima_itv ?? '',
  };
}

const entradaVacia = (): DatosMantenimiento => ({
  vehiculo_id: '', taller_id: '', tipo: 'revision', entrada: hoy(), salida: '', kilometros: '', coste: '', descripcion: '',
  proxima_revision: '', proxima_itv: '',
});

/** Datos para apuntar la salida del taller. */
interface Salida {
  salida: string;
  kilometros: string;
  coste: string;
  proxima_revision: string;
  proxima_itv: string;
}

const tallerVacio = () => ({ nombre: '', documento_fiscal: '', telefono: '', email: '' });

/**
 * Flota (PI-24 a PI-26, RF-36, RF-137, RN-01): vehículos, entradas en el taller con su factura,
 * asignaciones a repartidores y talleres. Cada pestaña y cada botón salen según el permiso; la
 * interfaz solo oculta: el servidor decide (RNF-05). Cuando falten pocos días para la revisión o la
 * ITV, el servidor avisa a Logística (decisión del Product Owner del 16 dic 2026).
 */
@Component({
  selector: 'app-flota-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, NgTemplateOutlet, BasesPanel, RutasFijasPanel, ServiciosPanel],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './flota.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', '../rrhh/rrhh.css', './flota.css'],
})
export class FlotaPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly packages = inject(PackageService);
  private readonly api = inject(FlotaApi);

  protected readonly tr = tr;
  protected readonly fecha = fecha;
  protected readonly fechaHora = fechaHora;
  protected readonly euros = euros;
  protected readonly km = km;
  protected readonly urgencia = urgencia;
  protected readonly SITUACIONES = SITUACIONES;
  protected readonly TIPOS = TIPOS_MANTENIMIENTO;
  protected readonly CARACTERISTICAS = CARACTERISTICAS;
  protected readonly TIPOS_VEHICULO = TIPOS_VEHICULO;
  protected readonly tiposVehiculo = Object.entries(TIPOS_VEHICULO) as [TipoVehiculo, string][];
  protected readonly SIT_ASIG = SITUACIONES_ASIGNACION;
  protected readonly situaciones = Object.entries(SITUACIONES) as [Situacion, string][];
  protected readonly tipos = Object.entries(TIPOS_MANTENIMIENTO) as [TipoMantenimiento, string][];
  protected readonly caracteristicas = Object.entries(CARACTERISTICAS) as [Caracteristica, string][];

  protected readonly puede = {
    crear: this.auth.hasPermission('flota.vehiculos_crear'),
    modificar: this.auth.hasPermission('flota.vehiculos_modificar'),
    baja: this.auth.hasPermission('flota.vehiculos_dar_baja'),
    eliminar: this.auth.hasPermission('flota.vehiculos_eliminar'),
    taller: this.auth.hasPermission('flota.mantenimientos_gestionar'),
    asignar: this.auth.hasPermission('flota.asignaciones_gestionar'),
  };
  /** «Servicios» usa los permisos del reparto (`reparto.rutas_ver`). */
  protected readonly pestanas: PestanaFlota[] = PESTANAS.filter((p) => p !== 'servicios' || this.auth.hasPermission('reparto.rutas_ver'));
  protected readonly pestana = signal<PestanaFlota>(this.pestanaInicial());

  protected readonly error = signal<string | null>(null);
  protected readonly badField = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly busy = signal(false);

  /** Bases y rutas fijas de alta, para los desplegables del vehículo. */
  protected readonly bases = signal<Base[]>([]);
  protected readonly rutasFijas = signal<RutaFija[]>([]);
  /** Rutas fijas de la base elegida en el formulario (sin base, MLG). */
  protected readonly rutasDeLaBase = computed(() => {
    const base = (this.form().base.trim() || 'MLG').toUpperCase();
    return this.rutasFijas().filter((r) => r.base === base);
  });

  /** Talleres de alta, para los desplegables (y todos, para la pestaña). */
  protected readonly talleres = signal<Taller[]>([]);
  protected readonly talleresAlta = computed(() => this.talleres().filter((t) => t.estado === 'alta'));

  // ---- Vehículos ----
  protected readonly vehiculos = signal<Vehiculo[]>([]);
  protected readonly total = signal(0);
  protected readonly pagina = signal(1);
  protected readonly paginas = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  protected readonly buscar = signal('');
  protected readonly estado = signal<EstadoFlota | ''>('alta');
  protected readonly situacion = signal<Situacion | ''>('');
  /** Vehículo abierto ('nuevo' para el alta). */
  protected readonly openId = signal<string | null>(null);
  protected readonly editando = signal(false);
  protected readonly form = signal<DatosVehiculo>(vehiculoVacio());
  protected readonly motivoBaja = signal('');
  protected readonly historial = signal<Mantenimiento[]>([]);
  private timer: ReturnType<typeof setTimeout> | undefined;

  // ---- Mantenimiento ----
  protected readonly mantenimientos = signal<Mantenimiento[]>([]);
  protected readonly soloAbiertos = signal(false);
  protected readonly registrando = signal(false);
  protected readonly entrada = signal<DatosMantenimiento>(entradaVacia());
  /** Vehículos de alta para los desplegables. */
  protected readonly elegibles = signal<Vehiculo[]>([]);
  protected readonly saliendo = signal<string | null>(null);
  protected readonly salida = signal<Salida>({ salida: hoy(), kilometros: '', coste: '', proxima_revision: '', proxima_itv: '' });

  // ---- Asignaciones ----
  protected readonly asignaciones = signal<Asignacion[]>([]);
  protected readonly sinTerminar = signal(true);
  protected readonly asignando = signal(false);
  protected readonly repartidores = signal<Repartidor[]>([]);
  protected readonly nuevaAsig = signal({ vehiculo_id: '', empleado_id: '', desde: '', hasta: '' });
  protected readonly asignables = computed(() => this.elegibles().filter((v) => v.situacion !== 'en_taller'));
  protected readonly repartidorElegido = computed(() => this.repartidores().find((r) => r.empleado_id === this.nuevaAsig().empleado_id) ?? null);

  // ---- Talleres ----
  protected readonly tallerAbierto = signal<string | null>(null);
  protected readonly tallerForm = signal(tallerVacio());

  constructor() {
    this.cargarTalleres();
    this.cargar();
  }

  private pestanaInicial(): PestanaFlota {
    const pedida = this.route.snapshot.queryParamMap.get('pestana') as PestanaFlota | null;
    return pedida && this.pestanas.includes(pedida) ? pedida : 'vehiculos';
  }

  protected nombrePestana(p: PestanaFlota): string {
    return tr(`flota.pestana_${p}`);
  }

  protected cambiarPestana(p: PestanaFlota): void {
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
      case 'vehiculos': return this.cargarVehiculos(1);
      case 'mantenimiento': return this.cargarMantenimientos();
      case 'asignaciones': return this.cargarAsignaciones();
      case 'talleres': return this.cargarTalleres();
      // Bases, rutas fijas y servicios se cargan solos al mostrarse.
      default: return;
    }
  }

  private cargarBasesYRutas(): void {
    this.api.bases('alta').subscribe({ next: (b) => this.bases.set(b), error: () => this.bases.set([]) });
    this.api.rutasFijas({ estado: 'alta' }).subscribe({ next: (r) => this.rutasFijas.set(r), error: () => this.rutasFijas.set([]) });
  }

  private cargarTalleres(): void {
    this.api.talleres().subscribe({ next: (t) => this.talleres.set(t), error: (e) => this.fallo(e) });
  }

  private cargarElegibles(): void {
    this.api.vehiculos({ estado: 'alta', tam: 200 }).subscribe({ next: (p) => this.elegibles.set(p.datos), error: () => this.elegibles.set([]) });
  }

  // ---------- Vehículos ----------

  protected cargarVehiculos(pagina: number): void {
    this.loading.set(true);
    this.api.vehiculos({ pagina, tam: TAM, buscar: this.buscar().trim(), estado: this.estado(), situacion: this.situacion() }).subscribe({
      next: (p) => {
        this.vehiculos.set(p.datos);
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
    this.timer = setTimeout(() => this.cargarVehiculos(1), 300);
  }

  protected setFiltro(campo: 'estado' | 'situacion', v: string): void {
    if (campo === 'estado') this.estado.set(v as EstadoFlota | '');
    else this.situacion.set(v as Situacion | '');
    this.cargarVehiculos(1);
  }

  protected abrir(v: Vehiculo | 'nuevo'): void {
    this.notice.set(null);
    this.error.set(null);
    this.badField.set(null);
    const id = v === 'nuevo' ? 'nuevo' : v.id;
    if (this.openId() === id) {
      this.openId.set(null);
      return;
    }
    this.openId.set(id);
    this.motivoBaja.set('');
    this.editando.set(v === 'nuevo');
    this.form.set(v === 'nuevo' ? vehiculoVacio() : formularioDe(v));
    this.historial.set([]);
    this.cargarBasesYRutas();
    if (v !== 'nuevo') {
      this.api.mantenimientos({ vehiculo_id: v.id, tam: 200 }).subscribe({ next: (p) => this.historial.set(p.datos), error: () => this.historial.set([]) });
    }
  }

  protected editar(v: Vehiculo): void {
    this.form.set(formularioDe(v));
    this.cargarBasesYRutas();
    this.editando.set(!this.editando());
  }

  protected setCampo(campo: keyof Omit<DatosVehiculo, 'caracteristicas' | 'tipo'>, v: string): void {
    this.form.update((f) => ({ ...f, [campo]: v }));
  }

  /** Al cambiar de base, la ruta fija elegida deja de valer si es de otra base. */
  protected setBase(base: string): void {
    this.form.update((f) => ({ ...f, base, ruta_fija_id: this.rutasFijas().some((r) => r.id === f.ruta_fija_id && r.base === (base || 'MLG')) ? f.ruta_fija_id : '' }));
  }

  protected conBase(codigo: string): boolean {
    return this.bases().some((b) => b.codigo === codigo);
  }

  protected setTipo(tipo: TipoVehiculo): void {
    this.form.update((f) => ({ ...f, tipo }));
  }

  protected setCaracteristica(c: Caracteristica, on: boolean): void {
    this.form.update((f) => ({ ...f, caracteristicas: on ? [...f.caracteristicas, c] : f.caracteristicas.filter((x) => x !== c) }));
  }

  protected guardarVehiculo(v: Vehiculo | null): void {
    const d = this.form();
    if (!v) {
      this.hacer(this.api.crearVehiculo(d), `Vehículo ${d.matricula.trim().toUpperCase()} dado de alta.`, () => {
        this.openId.set(null);
        this.cargarVehiculos(1);
      });
      return;
    }
    const cambios = cambiosDeVehiculo(v, d);
    if (!Object.keys(cambios).length) {
      this.editando.set(false);
      return;
    }
    this.hacer(this.api.modificarVehiculo(v.id, cambios), `Vehículo ${v.matricula} guardado.`, () => {
      this.editando.set(false);
      this.recargarAbierto(v.id);
    });
  }

  protected darDeBaja(v: Vehiculo): void {
    this.hacer(this.api.darDeBajaVehiculo(v.id, this.motivoBaja().trim()), `Vehículo ${v.matricula} dado de baja.`, () => this.recargarAbierto(v.id));
  }

  protected reactivar(v: Vehiculo): void {
    this.hacer(this.api.reactivarVehiculo(v.id), `Vehículo ${v.matricula} reactivado.`, () => this.recargarAbierto(v.id));
  }

  protected eliminar(v: Vehiculo): void {
    this.hacer(this.api.eliminarVehiculo(v.id), `Vehículo ${v.matricula} eliminado.`, () => {
      this.openId.set(null);
      this.cargarVehiculos(this.pagina());
    });
  }

  /** Vuelve a pedir el vehículo abierto y la página. */
  private recargarAbierto(id: string): void {
    this.cargarVehiculos(this.pagina());
    this.api.vehiculo(id).subscribe({ next: (v) => this.form.set(formularioDe(v)) });
  }

  // ---------- Mantenimiento ----------

  protected cargarMantenimientos(): void {
    this.loading.set(true);
    this.api.mantenimientos({ abiertos: this.soloAbiertos() || undefined, tam: 200 }).subscribe({
      next: (p) => {
        this.mantenimientos.set(p.datos);
        this.total.set(p.total);
        this.loading.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected setAbiertos(v: boolean): void {
    this.soloAbiertos.set(v);
    this.cargarMantenimientos();
  }

  protected abrirRegistro(vehiculoId = ''): void {
    this.registrando.set(!this.registrando() || !!vehiculoId);
    this.badField.set(null);
    this.entrada.set({ ...entradaVacia(), vehiculo_id: vehiculoId });
    if (this.registrando()) this.cargarElegibles();
  }

  /** Desde la ficha del vehículo: abre el registro de una entrada con ese vehículo. */
  protected llevarAlTaller(v: Vehiculo): void {
    this.cambiarPestana('mantenimiento');
    this.abrirRegistro(v.id);
  }

  protected setEntrada(campo: keyof DatosMantenimiento, v: string): void {
    this.entrada.update((e) => ({ ...e, [campo]: v }));
  }

  protected registrar(): void {
    const e = this.entrada();
    const matricula = this.elegibles().find((v) => v.id === e.vehiculo_id)?.matricula ?? '';
    const msg = e.salida ? `Entrada en el taller de ${matricula} registrada.` : `${matricula} está ahora en el taller.`;
    this.hacer(this.api.registrarMantenimiento(e), msg, () => {
      this.registrando.set(false);
      this.cargarMantenimientos();
    });
  }

  protected abrirSalida(m: Mantenimiento): void {
    this.badField.set(null);
    this.saliendo.set(this.saliendo() === m.id ? null : m.id);
    this.salida.set({
      salida: hoy(), kilometros: m.kilometros ? String(m.kilometros) : '', coste: m.coste_cent ? String(m.coste_cent / 100).replace('.', ',') : '',
      proxima_revision: '', proxima_itv: '',
    });
  }

  protected setSalida(campo: keyof Salida, v: string): void {
    this.salida.update((s) => ({ ...s, [campo]: v }));
  }

  protected guardarSalida(m: Mantenimiento): void {
    const s = this.salida();
    const cambios: Record<string, unknown> = { salida: s.salida || null };
    if (s.kilometros.trim()) cambios['kilometros'] = Number(s.kilometros.trim());
    if (s.coste.trim()) cambios['coste_cent'] = centimos(s.coste);
    if (s.proxima_revision) cambios['proxima_revision'] = s.proxima_revision;
    if (s.proxima_itv) cambios['proxima_itv'] = s.proxima_itv;
    this.hacer(this.api.modificarMantenimiento(m.id, cambios), `${m.matricula} sale del taller.`, () => {
      this.saliendo.set(null);
      this.cargarMantenimientos();
    });
  }

  protected subirFactura(m: Mantenimiento, input: HTMLInputElement): void {
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    this.hacer(this.api.adjuntarFactura(m.id, f), `Factura de ${m.matricula} guardada en Documentos.`, () => {
      if (this.pestana() === 'mantenimiento') this.cargarMantenimientos();
    });
  }

  protected descargarFactura(m: Mantenimiento): void {
    this.api.descargarFactura(m.id).subscribe({
      next: (blob) => {
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `Factura ${m.matricula} ${m.entrada}`;
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
      },
      error: (e) => this.fallo(e),
    });
  }

  // ---------- Asignaciones ----------

  protected cargarAsignaciones(): void {
    this.loading.set(true);
    this.api.asignaciones({ sin_terminar: this.sinTerminar() || undefined, tam: 200 }).subscribe({
      next: (p) => {
        this.asignaciones.set(p.datos);
        this.total.set(p.total);
        this.loading.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected setSinTerminar(v: boolean): void {
    this.sinTerminar.set(v);
    this.cargarAsignaciones();
  }

  protected abrirAsignar(): void {
    this.asignando.set(!this.asignando());
    this.badField.set(null);
    this.nuevaAsig.set({ vehiculo_id: '', empleado_id: '', desde: '', hasta: '' });
    if (this.asignando()) {
      this.cargarElegibles();
      this.api.repartidores().subscribe({ next: (r) => this.repartidores.set(r), error: () => this.repartidores.set([]) });
    }
  }

  protected setAsig(campo: 'vehiculo_id' | 'empleado_id' | 'desde' | 'hasta', v: string): void {
    this.nuevaAsig.update((a) => ({ ...a, [campo]: v }));
  }

  protected asignar(): void {
    const a = this.nuevaAsig();
    if (this.busy()) return;
    this.busy.set(true);
    this.error.set(null);
    this.badField.set(null);
    const matricula = this.elegibles().find((v) => v.id === a.vehiculo_id)?.matricula ?? '';
    const quien = this.repartidorElegido()?.nombre ?? '';
    this.api.asignar({ vehiculo_id: a.vehiculo_id, empleado_id: a.empleado_id, desde: aUtc(a.desde), hasta: aUtc(a.hasta) }).subscribe({
      next: (r) => {
        this.busy.set(false);
        this.notice.set(`${matricula} asignada a ${quien}. Le llega un aviso.${r.repartidor_ausente ? ' ' + tr('flota.ausente_aviso') : ''}`);
        this.asignando.set(false);
        this.cargarAsignaciones();
      },
      error: (e) => {
        this.busy.set(false);
        this.fallo(e);
      },
    });
  }

  protected terminar(a: Asignacion): void {
    const msg = a.situacion === 'futura' ? `Anulada la asignación prevista de ${a.matricula}.` : `${a.empleado.nombre} deja ${a.matricula}.`;
    this.hacer(this.api.terminar(a.id), msg, () => this.cargarAsignaciones());
  }

  // ---------- Talleres ----------

  protected abrirTaller(t: Taller | 'nuevo'): void {
    this.badField.set(null);
    const id = t === 'nuevo' ? 'nuevo' : t.id;
    this.tallerAbierto.set(this.tallerAbierto() === id ? null : id);
    this.tallerForm.set(t === 'nuevo' ? tallerVacio() : {
      nombre: t.nombre, documento_fiscal: t.documento_fiscal ?? '', telefono: t.telefono ?? '', email: t.email ?? '',
    });
  }

  protected setTaller(campo: 'nombre' | 'documento_fiscal' | 'telefono' | 'email', v: string): void {
    this.tallerForm.update((t) => ({ ...t, [campo]: v }));
  }

  protected guardarTaller(t: Taller | null): void {
    const d = this.tallerForm();
    const op = t ? this.api.modificarTaller(t.id, d) : this.api.crearTaller(d);
    this.hacer(op, `Taller ${d.nombre.trim()} guardado.`, () => {
      this.tallerAbierto.set(null);
      this.cargarTalleres();
    });
  }

  protected estadoTaller(t: Taller, alta: boolean): void {
    const op = alta ? this.api.reactivarTaller(t.id) : this.api.darDeBajaTaller(t.id);
    this.hacer(op, `Taller ${t.nombre} ${alta ? 'reactivado' : 'dado de baja'}.`, () => this.cargarTalleres());
  }

  protected eliminarTaller(t: Taller): void {
    this.hacer(this.api.eliminarTaller(t.id), `Taller ${t.nombre} eliminado.`, () => this.cargarTalleres());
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
    const { campo, texto } = errorFlota(e);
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
