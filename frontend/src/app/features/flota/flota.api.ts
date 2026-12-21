import { HttpClient, HttpHeaders, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../../core/auth/ident.models';
import { tipoDeFichero } from '../docs/docs.api';

/**
 * Cliente del módulo `flota` del servidor (backend/openapi/openapi.json, etiqueta «flota»):
 * vehículos (PI-24 a PI-26), talleres, mantenimiento con su factura (RF-137), asignaciones a
 * repartidores (RF-36, RN-01) y «Mi vehículo». Los tipos son los del contrato, tal cual (snake_case).
 */

export type EstadoFlota = 'alta' | 'baja';
export type Situacion = 'disponible' | 'en_ruta' | 'en_taller';
export type TipoMantenimiento = 'revision' | 'averia' | 'itv' | 'otro';
export type Caracteristica = 'refrigerado' | 'rampa' | 'isotermo';
/** Tipo de vehículo de la hoja del cliente (amplía PI-24, 21 dic 2026). */
export type TipoVehiculo = 'furgoneta' | 'monovolumen';
export type SituacionAsignacion = 'vigente' | 'futura' | 'terminada';

export interface Conductor {
  empleado_id: string;
  codigo: string;
  nombre: string;
}

export interface Vehiculo {
  id: string;
  matricula: string;
  marca?: string | null;
  modelo?: string | null;
  carga_max_kg: number;
  volumen_max_m3?: number | null;
  caracteristicas: Caracteristica[];
  tipo: TipoVehiculo;
  /** Base de la que sale (código del centro o del punto, p. ej. «MLG»); numera los servicios de reparto. */
  base: string;
  /** Ruta fija que hace (bloque 1 de la hoja, ADR-0027); sale de la misma base. */
  ruta_fija_id?: string | null;
  ruta_fija_codigo?: string | null;
  situacion: Situacion;
  kilometros: number;
  taller_id?: string | null;
  taller_nombre?: string | null;
  proxima_revision?: string | null;
  proxima_itv?: string | null;
  conductor?: Conductor | null;
  estado: EstadoFlota;
  fecha_alta: string;
  fecha_baja?: string | null;
  motivo_baja?: string | null;
}

export interface Taller {
  id: string;
  nombre: string;
  documento_fiscal?: string | null;
  telefono?: string | null;
  email?: string | null;
  estado: EstadoFlota;
  fecha_alta: string;
  fecha_baja?: string | null;
  motivo_baja?: string | null;
}

export interface Mantenimiento {
  id: string;
  vehiculo_id: string;
  matricula: string;
  taller_id?: string | null;
  taller_nombre?: string | null;
  tipo: TipoMantenimiento;
  entrada: string;
  salida?: string | null;
  kilometros?: number | null;
  coste_cent?: number | null;
  moneda: string;
  descripcion?: string | null;
  documento_id?: string | null;
}

export interface Asignacion {
  id: string;
  vehiculo_id: string;
  matricula: string;
  empleado: Conductor;
  /** RFC 3339, UTC. */
  desde: string;
  hasta?: string | null;
  situacion: SituacionAsignacion;
}

export interface Repartidor {
  empleado_id: string;
  codigo: string;
  nombre: string;
  permiso_conducir?: string | null;
  ausente_hoy: boolean;
  vehiculo_actual?: string | null;
}

export interface MiVehiculo {
  vehiculo?: Vehiculo | null;
  asignaciones: Asignacion[];
}

/** Base de la que salen camiones y rutas fijas (flota_base; bloque 1 de la hoja, ADR-0027). */
export interface Base {
  id: string;
  /** Único y en mayúsculas (p. ej. «MLG»); no cambia una vez creada. */
  codigo: string;
  nombre: string;
  direccion?: DireccionBase | null;
  /** Vehículos de alta que salen de ella. */
  vehiculos: number;
  /** Rutas fijas de alta que salen de ella. */
  rutas: number;
  estado: EstadoFlota;
  fecha_alta: string;
  fecha_baja?: string | null;
  motivo_baja?: string | null;
}

/** Dirección de la base (la misma forma que las de terceros). */
export interface DireccionBase {
  linea1: string;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia?: string | null;
  pais?: string | null;
}

export interface PuntoDeRuta {
  /** 1, 2, 3... en el orden en que se recorren. */
  orden: number;
  punto_id: string;
  codigo: string;
  nombre: string;
  localidad: string;
}

/** Ruta fija: recorrido habitual por varios puntos de entrega (N:M), distinto del viaje de un día. */
export interface RutaFija {
  id: string;
  codigo: string;
  nombre: string;
  /** Código de la base de la que sale. */
  base: string;
  descripcion?: string | null;
  puntos: PuntoDeRuta[];
  vehiculos: { id: string; matricula: string; estado: EstadoFlota }[];
  estado: EstadoFlota;
  fecha_alta: string;
  fecha_baja?: string | null;
  motivo_baja?: string | null;
}

/** Datos del formulario de la base. */
export interface DatosBase {
  codigo: string;
  nombre: string;
  linea1: string;
  codigo_postal: string;
  localidad: string;
  provincia: string;
}

/** Datos del formulario de la ruta fija; `puntos` son ids en el orden del recorrido. */
export interface DatosRutaFija {
  codigo: string;
  nombre: string;
  base: string;
  descripcion: string;
  puntos: string[];
}

/** Cuerpo de POST y PATCH /flota/bases: la dirección solo va si se ha escrito algo. */
export function peticionBase(d: DatosBase, alta: boolean): Record<string, unknown> {
  const c: Record<string, unknown> = { nombre: d.nombre.trim() };
  if (alta) c['codigo'] = d.codigo.trim();
  if (d.linea1.trim() || d.codigo_postal.trim() || d.localidad.trim()) {
    c['direccion'] = {
      linea1: d.linea1.trim(), codigo_postal: d.codigo_postal.trim(), localidad: d.localidad.trim(),
      provincia: d.provincia.trim(), pais: 'ES',
    };
  }
  return c;
}

/** Cuerpo de POST y PATCH /flota/rutas-fijas. */
export function peticionRutaFija(d: DatosRutaFija, alta: boolean): Record<string, unknown> {
  const c: Record<string, unknown> = { nombre: d.nombre.trim(), descripcion: d.descripcion.trim(), puntos: d.puntos };
  if (d.base.trim()) c['base'] = d.base.trim();
  if (alta) c['codigo'] = d.codigo.trim();
  return c;
}

/** Datos del formulario del vehículo. */
export interface DatosVehiculo {
  matricula: string;
  marca: string;
  modelo: string;
  /** Vacío: la capacidad por defecto (PI-25, 500 kg). */
  carga_max_kg: string;
  volumen_max_m3: string;
  caracteristicas: Caracteristica[];
  tipo: TipoVehiculo;
  /** Vacío: la base por defecto (MLG). */
  base: string;
  /** Vacío: sin ruta fija. */
  ruta_fija_id: string;
  kilometros: string;
  taller_id: string;
  proxima_revision: string;
  proxima_itv: string;
}

/** Datos del formulario de una entrada en el taller. */
export interface DatosMantenimiento {
  vehiculo_id: string;
  taller_id: string;
  tipo: TipoMantenimiento;
  entrada: string;
  salida: string;
  kilometros: string;
  /** En euros, con coma o punto. */
  coste: string;
  descripcion: string;
  proxima_revision: string;
  proxima_itv: string;
}

function params(f: object): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

const opcional = (v: string): string | null => (v.trim() ? v.trim() : null);
const numero = (v: string): number | null => (v.trim() ? Number(v.trim().replace(',', '.')) : null);

/** «180,50» → 18050 céntimos; vacío → null. */
export function centimos(euros: string): number | null {
  const n = numero(euros);
  return n === null || Number.isNaN(n) ? null : Math.round(n * 100);
}

/** Cuerpo de POST /flota/vehiculos. */
export function peticionVehiculo(d: DatosVehiculo): Record<string, unknown> {
  return {
    matricula: d.matricula.trim(),
    marca: opcional(d.marca),
    modelo: opcional(d.modelo),
    carga_max_kg: numero(d.carga_max_kg),
    volumen_max_m3: numero(d.volumen_max_m3),
    caracteristicas: d.caracteristicas,
    tipo: d.tipo,
    base: opcional(d.base),
    ruta_fija_id: opcional(d.ruta_fija_id),
    kilometros: numero(d.kilometros),
    taller_id: opcional(d.taller_id),
    proxima_revision: opcional(d.proxima_revision),
    proxima_itv: opcional(d.proxima_itv),
  };
}

/** Cuerpo de PATCH: solo lo que cambia; `null` borra los datos opcionales. */
export function cambiosDeVehiculo(antes: Vehiculo, d: DatosVehiculo): Record<string, unknown> {
  const c: Record<string, unknown> = {};
  if (d.matricula.trim().toUpperCase().replace(/[\s-]/g, '') !== antes.matricula) c['matricula'] = d.matricula.trim();
  for (const k of ['marca', 'modelo'] as const) if (d[k].trim() !== (antes[k] ?? '')) c[k] = d[k].trim();
  const carga = numero(d.carga_max_kg);
  if (carga !== null && carga !== antes.carga_max_kg) c['carga_max_kg'] = carga;
  const volumen = numero(d.volumen_max_m3);
  if (volumen !== (antes.volumen_max_m3 ?? null)) c['volumen_max_m3'] = volumen;
  if ([...d.caracteristicas].sort().join() !== [...antes.caracteristicas].sort().join()) c['caracteristicas'] = d.caracteristicas;
  if (d.tipo !== antes.tipo) c['tipo'] = d.tipo;
  if (d.base.trim() && d.base.trim().toUpperCase() !== antes.base) c['base'] = d.base.trim();
  if ((opcional(d.ruta_fija_id) ?? null) !== (antes.ruta_fija_id ?? null)) c['ruta_fija_id'] = opcional(d.ruta_fija_id);
  const km = numero(d.kilometros);
  if (km !== null && km !== antes.kilometros) c['kilometros'] = km;
  if ((opcional(d.taller_id) ?? null) !== (antes.taller_id ?? null)) c['taller_id'] = opcional(d.taller_id);
  for (const k of ['proxima_revision', 'proxima_itv'] as const) if ((opcional(d[k]) ?? null) !== (antes[k] ?? null)) c[k] = opcional(d[k]);
  return c;
}

/** Cuerpo de POST /flota/mantenimientos. */
export function peticionMantenimiento(d: DatosMantenimiento): Record<string, unknown> {
  return {
    vehiculo_id: d.vehiculo_id,
    taller_id: opcional(d.taller_id),
    tipo: d.tipo,
    entrada: d.entrada,
    salida: opcional(d.salida),
    kilometros: numero(d.kilometros),
    coste_cent: centimos(d.coste),
    moneda: 'EUR',
    descripcion: opcional(d.descripcion),
    proxima_revision: opcional(d.proxima_revision),
    proxima_itv: opcional(d.proxima_itv),
  };
}

@Injectable({ providedIn: 'root' })
export class FlotaApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  private url(ruta: string): string {
    return apiUrl(this.config, `/flota${ruta}`);
  }

  // ---- Vehículos (PI-24 a PI-26) ----

  vehiculos(f: { estado?: EstadoFlota | ''; situacion?: Situacion | ''; buscar?: string; pagina?: number; tam?: number }): Observable<Pagina<Vehiculo>> {
    return this.http.get<Pagina<Vehiculo>>(this.url('/vehiculos'), { params: params(f) });
  }

  vehiculo(id: string): Observable<Vehiculo> {
    return this.http.get<Vehiculo>(this.url(`/vehiculos/${encodeURIComponent(id)}`));
  }

  crearVehiculo(d: DatosVehiculo): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url('/vehiculos'), peticionVehiculo(d));
  }

  modificarVehiculo(id: string, cambios: Record<string, unknown>): Observable<void> {
    return this.http.patch<void>(this.url(`/vehiculos/${encodeURIComponent(id)}`), cambios);
  }

  darDeBajaVehiculo(id: string, motivo: string): Observable<void> {
    return this.http.delete<void>(this.url(`/vehiculos/${encodeURIComponent(id)}`), { params: params({ motivo }) });
  }

  reactivarVehiculo(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/vehiculos/${encodeURIComponent(id)}/reactivar`), {});
  }

  eliminarVehiculo(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/vehiculos/${encodeURIComponent(id)}/eliminar`), {});
  }

  // ---- Bases (bloque 2 de la hoja) ----

  bases(estado?: EstadoFlota | ''): Observable<Base[]> {
    return this.http.get<Base[]>(this.url('/bases'), { params: params({ estado }) });
  }

  crearBase(d: DatosBase): Observable<Base> {
    return this.http.post<Base>(this.url('/bases'), peticionBase(d, true));
  }

  modificarBase(id: string, d: DatosBase): Observable<Base> {
    return this.http.patch<Base>(this.url(`/bases/${encodeURIComponent(id)}`), peticionBase(d, false));
  }

  darDeBajaBase(id: string, motivo: string): Observable<void> {
    return this.http.delete<void>(this.url(`/bases/${encodeURIComponent(id)}`), { params: params({ motivo }) });
  }

  reactivarBase(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/bases/${encodeURIComponent(id)}/reactivar`), {});
  }

  eliminarBase(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/bases/${encodeURIComponent(id)}/eliminar`), {});
  }

  // ---- Rutas fijas (bloque 2 de la hoja) ----

  rutasFijas(f: { estado?: EstadoFlota | ''; base?: string; punto_id?: string } = {}): Observable<RutaFija[]> {
    return this.http.get<RutaFija[]>(this.url('/rutas-fijas'), { params: params(f) });
  }

  crearRutaFija(d: DatosRutaFija): Observable<RutaFija> {
    return this.http.post<RutaFija>(this.url('/rutas-fijas'), peticionRutaFija(d, true));
  }

  modificarRutaFija(id: string, d: DatosRutaFija): Observable<RutaFija> {
    return this.http.patch<RutaFija>(this.url(`/rutas-fijas/${encodeURIComponent(id)}`), peticionRutaFija(d, false));
  }

  darDeBajaRutaFija(id: string, motivo: string): Observable<void> {
    return this.http.delete<void>(this.url(`/rutas-fijas/${encodeURIComponent(id)}`), { params: params({ motivo }) });
  }

  reactivarRutaFija(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/rutas-fijas/${encodeURIComponent(id)}/reactivar`), {});
  }

  eliminarRutaFija(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/rutas-fijas/${encodeURIComponent(id)}/eliminar`), {});
  }

  // ---- Talleres ----

  talleres(estado?: EstadoFlota | ''): Observable<Taller[]> {
    return this.http.get<Taller[]>(this.url('/talleres'), { params: params({ estado }) });
  }

  crearTaller(d: { nombre: string; documento_fiscal: string; telefono: string; email: string }): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url('/talleres'), {
      nombre: d.nombre.trim(), documento_fiscal: opcional(d.documento_fiscal), telefono: opcional(d.telefono), email: opcional(d.email),
    });
  }

  modificarTaller(id: string, d: { nombre: string; documento_fiscal: string; telefono: string; email: string }): Observable<void> {
    return this.http.patch<void>(this.url(`/talleres/${encodeURIComponent(id)}`), {
      nombre: d.nombre.trim(), documento_fiscal: d.documento_fiscal.trim(), telefono: d.telefono.trim(), email: d.email.trim(),
    });
  }

  darDeBajaTaller(id: string): Observable<void> {
    return this.http.delete<void>(this.url(`/talleres/${encodeURIComponent(id)}`));
  }

  reactivarTaller(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/talleres/${encodeURIComponent(id)}/reactivar`), {});
  }

  eliminarTaller(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/talleres/${encodeURIComponent(id)}/eliminar`), {});
  }

  // ---- Mantenimiento (RF-137) ----

  mantenimientos(f: { vehiculo_id?: string; abiertos?: boolean; pagina?: number; tam?: number }): Observable<Pagina<Mantenimiento>> {
    return this.http.get<Pagina<Mantenimiento>>(this.url('/mantenimientos'), { params: params(f) });
  }

  registrarMantenimiento(d: DatosMantenimiento): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url('/mantenimientos'), peticionMantenimiento(d));
  }

  modificarMantenimiento(id: string, cambios: Record<string, unknown>): Observable<void> {
    return this.http.patch<void>(this.url(`/mantenimientos/${encodeURIComponent(id)}`), cambios);
  }

  /** Sube la factura tal cual en el cuerpo; el nombre va en la URL (sin multipart, RNF-03). */
  adjuntarFactura(id: string, fichero: File): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url(`/mantenimientos/${encodeURIComponent(id)}/factura`), fichero, {
      params: params({ nombre: fichero.name }),
      headers: new HttpHeaders({ 'Content-Type': tipoDeFichero(fichero) }),
    });
  }

  descargarFactura(id: string): Observable<Blob> {
    return this.http.get(this.url(`/mantenimientos/${encodeURIComponent(id)}/factura`), { responseType: 'blob' });
  }

  // ---- Asignaciones (RF-36, RN-01) ----

  asignaciones(f: { vehiculo_id?: string; empleado_id?: string; sin_terminar?: boolean; pagina?: number; tam?: number }): Observable<Pagina<Asignacion>> {
    return this.http.get<Pagina<Asignacion>>(this.url('/asignaciones'), { params: params(f) });
  }

  repartidores(): Observable<Repartidor[]> {
    return this.http.get<Repartidor[]>(this.url('/repartidores'));
  }

  asignar(d: { vehiculo_id: string; empleado_id: string; desde?: string | null; hasta?: string | null }): Observable<{ id: string; repartidor_ausente: boolean }> {
    return this.http.post<{ id: string; repartidor_ausente: boolean }>(this.url('/asignaciones'), d);
  }

  terminar(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/asignaciones/${encodeURIComponent(id)}/terminar`), {});
  }

  // ---- Mi vehículo (el repartidor) ----

  miVehiculo(): Observable<MiVehiculo> {
    return this.http.get<MiVehiculo>(this.url('/mi-vehiculo'));
  }
}
