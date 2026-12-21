import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import type { TipoVehiculo } from './flota.api';

/**
 * Servicios de reparto por punto de entrega (bloque 2 de la hoja del cliente, ADR-0027;
 * backend/openapi/openapi.json, rutas `/reparto/servicios`). La clave es el punto y el número:
 * cada punto numera los suyos desde 1. Permisos `reparto.rutas_*`.
 */

export type TipoServicio = 'entrega' | 'recogida' | 'entrega_y_recogida';

export interface Servicio {
  /** Con `codigo`, la clave del servicio. */
  punto_id: string;
  punto_codigo: string;
  punto_nombre: string;
  /** Número dentro de su punto: 1, 2, 3... */
  codigo: number;
  /** `AAAA-MM-DD`. */
  fecha: string;
  tipo: TipoServicio;
  vehiculo_id: string;
  matricula: string;
  tipo_vehiculo: TipoVehiculo;
  ruta_fija_id?: string | null;
  ruta_fija_codigo?: string | null;
  /** Ruta del día en la que se hizo, si la hay, y su número de viaje (MLG-F-000001). */
  ruta_id?: string | null;
  ruta_codigo?: string | null;
  observaciones?: string | null;
}

export interface PaginaServicios {
  datos: Servicio[];
  pagina: number;
  tam: number;
  total: number;
}

/** Datos del formulario del servicio. */
export interface DatosServicio {
  punto_id: string;
  /** Vacío: el siguiente libre del punto. */
  codigo: string;
  fecha: string;
  tipo: TipoServicio;
  vehiculo_id: string;
  /** Vacío: la ruta fija del vehículo, si pasa por el punto. */
  ruta_fija_id: string;
  observaciones: string;
}

export const TIPOS_SERVICIO: Record<TipoServicio, string> = {
  entrega: 'Entrega',
  recogida: 'Recogida',
  entrega_y_recogida: 'Entrega y recogida',
};

const opcional = (v: string): string | null => (v.trim() ? v.trim() : null);

/** Cuerpo de POST /reparto/servicios. */
export function peticionServicio(d: DatosServicio): Record<string, unknown> {
  return {
    punto_id: d.punto_id,
    codigo: d.codigo.trim() ? Number(d.codigo.trim()) : null,
    fecha: opcional(d.fecha),
    tipo: d.tipo,
    vehiculo_id: d.vehiculo_id,
    ruta_fija_id: opcional(d.ruta_fija_id),
    observaciones: opcional(d.observaciones),
  };
}

/** Cuerpo de PATCH: solo lo que cambia (la clave no cambia). */
export function cambiosDeServicio(antes: Servicio, d: DatosServicio): Record<string, unknown> {
  const c: Record<string, unknown> = {};
  if (d.fecha && d.fecha !== antes.fecha) c['fecha'] = d.fecha;
  if (d.tipo !== antes.tipo) c['tipo'] = d.tipo;
  if (d.vehiculo_id && d.vehiculo_id !== antes.vehiculo_id) c['vehiculo_id'] = d.vehiculo_id;
  if ((opcional(d.ruta_fija_id) ?? null) !== (antes.ruta_fija_id ?? null)) c['ruta_fija_id'] = opcional(d.ruta_fija_id);
  if (d.observaciones.trim() !== (antes.observaciones ?? '')) c['observaciones'] = d.observaciones.trim();
  return c;
}

@Injectable({ providedIn: 'root' })
export class ServiciosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  private url(ruta: string): string {
    return apiUrl(this.config, `/reparto/servicios${ruta}`);
  }

  private clave(s: { punto_id: string; codigo: number }): string {
    return `/${encodeURIComponent(s.punto_id)}/${s.codigo}`;
  }

  servicios(f: { punto_id?: string; vehiculo_id?: string; ruta_fija_id?: string; desde?: string; hasta?: string; pagina?: number; tam?: number }): Observable<PaginaServicios> {
    let p = new HttpParams();
    for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
    return this.http.get<PaginaServicios>(this.url(''), { params: p });
  }

  crear(d: DatosServicio): Observable<Servicio> {
    return this.http.post<Servicio>(this.url(''), peticionServicio(d));
  }

  modificar(s: Servicio, cambios: Record<string, unknown>): Observable<Servicio> {
    return this.http.patch<Servicio>(this.url(this.clave(s)), cambios);
  }

  eliminar(s: Servicio): Observable<void> {
    return this.http.delete<void>(this.url(this.clave(s)));
  }
}
