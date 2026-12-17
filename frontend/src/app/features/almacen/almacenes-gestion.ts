import { NgTemplateOutlet } from '@angular/common';
import { ChangeDetectionStrategy, Component, inject, output, signal } from '@angular/core';
import { Observable } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { DireccionApi } from '../terceros/terceros.api';
import { Almacen, AlmacenApi, AlmacenFicha, TipoUbicacion, Ubicacion } from './almacen.api';
import { ClaveAlmacen, USO_UBICACION_TEXTOS, errorAlmacen, tal } from './almacen.textos';

interface DatosAlmacen {
  codigo: string;
  nombre: string;
  direccion: { linea1: string; linea2: string; codigo_postal: string; localidad: string; provincia: string };
}

const almacenVacio = (): DatosAlmacen => ({
  codigo: '', nombre: '', direccion: { linea1: '', linea2: '', codigo_postal: '', localidad: '', provincia: '' },
});

/** Formulario → `DireccionApi` (España si no se indica otro país). */
function direccionDe(d: DatosAlmacen['direccion']): DireccionApi {
  return {
    linea1: d.linea1.trim(), linea2: d.linea2.trim() || null, codigo_postal: d.codigo_postal.trim(),
    localidad: d.localidad.trim(), provincia: d.provincia.trim(), pais: 'ES',
  };
}

/** Cambios de una ubicación a medio editar. */
interface EdicionUbicacion {
  tipo: TipoUbicacion;
  capacidad: string;
}

/**
 * Pestaña «Almacenes» (RF-30; PI-17, PI-18): almacenes con su dirección y sus ubicaciones. Los ve quien
 * ve las existencias; los crea y cambia quien tiene `almacen.ubicaciones_gestionar` (jefe de almacén y
 * administración, según la matriz). Un almacén con existencias no se da de baja y una ubicación usada
 * en algún movimiento no se borra: lo decide el servidor (RNF-08) y aquí se explica.
 */
@Component({
  selector: 'app-almacenes-gestion',
  imports: [Icon, NgTemplateOutlet],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './almacenes-gestion.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './almacen.css', './almacenes-gestion.css'],
})
export class AlmacenesGestion {
  private readonly api = inject(AlmacenApi);
  private readonly auth = inject(AuthService);

  /** Se ha creado, cambiado, dado de baja o reactivado un almacén: la página recarga su lista. */
  readonly cambiado = output<void>();

  protected readonly t = (k: ClaveAlmacen, d?: Record<string, string | number>) => tal(k, d);
  protected readonly usos = Object.entries(USO_UBICACION_TEXTOS) as [TipoUbicacion, string][];
  protected readonly usoTexto = (t: string) => USO_UBICACION_TEXTOS[t as TipoUbicacion] ?? t;
  protected readonly gestiona = this.auth.hasPermission('almacen.ubicaciones_gestionar');

  protected readonly estado = signal<'alta' | 'baja' | ''>('alta');
  protected readonly lista = signal<Almacen[]>([]);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  protected readonly badField = signal<string | null>(null);
  protected readonly busy = signal(false);

  /** Almacén abierto ('nuevo' para el alta). */
  protected readonly abierto = signal<string | null>(null);
  protected readonly ficha = signal<AlmacenFicha | null>(null);
  protected readonly editando = signal(false);
  protected readonly form = signal<DatosAlmacen>(almacenVacio());
  protected readonly motivo = signal('');
  protected readonly nuevaUbic = signal({ codigo: '', tipo: 'articulos' as TipoUbicacion, capacidad: '' });
  protected readonly edicion = signal<Record<string, EdicionUbicacion>>({});

  constructor() {
    this.cargar();
  }

  protected cargar(): void {
    this.loading.set(true);
    this.api.almacenes(this.estado()).subscribe({
      next: (p) => {
        this.lista.set(p.datos);
        this.loading.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected setEstado(v: string): void {
    this.estado.set(v as 'alta' | 'baja' | '');
    this.cargar();
  }

  protected abrir(id: string): void {
    this.limpiarMensajes();
    if (this.abierto() === id) {
      this.abierto.set(null);
      return;
    }
    this.abierto.set(id);
    this.editando.set(id === 'nuevo');
    this.form.set(almacenVacio());
    this.motivo.set('');
    this.ficha.set(null);
    if (id !== 'nuevo') this.recargarFicha(id);
  }

  private recargarFicha(id: string): void {
    this.api.almacen(id).subscribe({
      next: (f) => {
        this.ficha.set(f);
        this.edicion.set(Object.fromEntries(f.ubicaciones.map((u) => [u.id, { tipo: u.tipo, capacidad: u.capacidad == null ? '' : String(u.capacidad) }])));
      },
      error: (e) => this.fallo(e),
    });
  }

  protected editar(f: AlmacenFicha): void {
    const d = f.direccion;
    this.form.set({
      codigo: f.codigo, nombre: f.nombre,
      direccion: { linea1: d?.linea1 ?? '', linea2: d?.linea2 ?? '', codigo_postal: d?.codigo_postal ?? '', localidad: d?.localidad ?? '', provincia: d?.provincia ?? '' },
    });
    this.editando.set(!this.editando());
  }

  protected setCampo(campo: 'codigo' | 'nombre', v: string): void {
    this.form.update((f) => ({ ...f, [campo]: v }));
  }

  protected setDir(campo: keyof DatosAlmacen['direccion'], v: string): void {
    this.form.update((f) => ({ ...f, direccion: { ...f.direccion, [campo]: v } }));
  }

  protected guardar(): void {
    const d = this.form();
    const f = this.ficha();
    if (!f) {
      const codigo = d.codigo.trim().toUpperCase();
      this.hacer(this.api.crearAlmacen({ codigo, nombre: d.nombre.trim(), direccion: direccionDe(d.direccion) }), tal('almacenes.creado', { codigo }), () => {
        this.abierto.set(null);
        this.cargar();
        this.cambiado.emit();
      });
      return;
    }
    this.hacer(this.api.modificarAlmacen(f.id, { nombre: d.nombre.trim(), direccion: direccionDe(d.direccion) }), tal('almacenes.guardado', { codigo: f.codigo }), () => {
      this.editando.set(false);
      this.recargarFicha(f.id);
      this.cargar();
      this.cambiado.emit();
    });
  }

  protected darDeBaja(f: AlmacenFicha): void {
    this.hacer(this.api.darDeBajaAlmacen(f.id, this.motivo().trim()), tal('almacenes.dado_baja', { codigo: f.codigo }), () => {
      this.recargarFicha(f.id);
      this.cargar();
      this.cambiado.emit();
    });
  }

  protected reactivar(f: AlmacenFicha): void {
    this.hacer(this.api.reactivarAlmacen(f.id), tal('almacenes.reactivado', { codigo: f.codigo }), () => {
      this.recargarFicha(f.id);
      this.cargar();
      this.cambiado.emit();
    });
  }

  // ---------- Ubicaciones ----------

  protected setNuevaUbic(campo: 'codigo' | 'tipo' | 'capacidad', v: string): void {
    this.nuevaUbic.update((u) => ({ ...u, [campo]: v }));
  }

  protected anadirUbicacion(f: AlmacenFicha): void {
    const u = this.nuevaUbic();
    const capacidad = this.numeroOpcional(u.capacidad);
    if (capacidad === undefined) return;
    const codigo = u.codigo.trim().toUpperCase();
    this.hacer(this.api.crearUbicacion(f.id, { codigo, tipo: u.tipo, capacidad }), tal('almacenes.ubicacion_creada', { codigo }), () => {
      this.nuevaUbic.set({ codigo: '', tipo: u.tipo, capacidad: '' });
      this.recargarFicha(f.id);
    });
  }

  protected setEdicion(id: string, campo: keyof EdicionUbicacion, v: string): void {
    this.edicion.update((e) => ({ ...e, [id]: { ...e[id], [campo]: v } }));
  }

  /** ¿Ha cambiado algo de la ubicación respecto a lo guardado? */
  protected cambiada(u: Ubicacion): boolean {
    const e = this.edicion()[u.id];
    return !!e && (e.tipo !== u.tipo || e.capacidad.trim() !== (u.capacidad == null ? '' : String(u.capacidad)));
  }

  protected guardarUbicacion(f: AlmacenFicha, u: Ubicacion): void {
    const e = this.edicion()[u.id];
    const capacidad = this.numeroOpcional(e.capacidad);
    if (capacidad === undefined) return;
    this.hacer(this.api.modificarUbicacion(f.id, u.id, { tipo: e.tipo, capacidad }), tal('almacenes.ubicacion_guardada', { codigo: u.codigo }), () => this.recargarFicha(f.id));
  }

  protected borrarUbicacion(f: AlmacenFicha, u: Ubicacion): void {
    this.hacer(this.api.borrarUbicacion(f.id, u.id), tal('almacenes.ubicacion_borrada', { codigo: u.codigo }), () => this.recargarFicha(f.id));
  }

  /** '' → null; entero ≥ 0 → número; otra cosa → undefined y marca el campo. */
  private numeroOpcional(v: string): number | null | undefined {
    const texto = v.trim();
    if (texto === '') return null;
    const n = Number(texto);
    if (Number.isInteger(n) && n >= 0) return n;
    this.badField.set('capacidad');
    this.error.set(`${tal('almacenes.col_capacidad')}: ${tal('almacen.umbral_falta')}`);
    return undefined;
  }

  protected bad(campo: string): boolean {
    return this.badField() === campo || this.badField() === `direccion.${campo}`;
  }

  private hacer(o: Observable<unknown>, ok: string, despues: () => void): void {
    this.limpiarMensajes();
    this.busy.set(true);
    o.subscribe({
      next: () => {
        this.busy.set(false);
        this.notice.set(ok);
        despues();
      },
      error: (e) => {
        this.busy.set(false);
        this.fallo(e);
      },
    });
  }

  private fallo(e: unknown): void {
    const { campo, texto } = errorAlmacen(e);
    this.badField.set(campo);
    this.error.set(texto);
    this.loading.set(false);
  }

  private limpiarMensajes(): void {
    this.error.set(null);
    this.notice.set(null);
    this.badField.set(null);
  }
}
