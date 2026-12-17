import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../../core/auth/ident.models';
import { DireccionApi } from '../terceros/terceros.api';

/**
 * Cliente del módulo `almacen` del servidor (backend/openapi/openapi.json, etiqueta «almacen»):
 * almacenes y ubicaciones, existencias, movimientos y alertas de existencias bajas (RF-30, RF-31, RF-114, RF-117; PI-19,
 * PI-22, PI-17, PI-18, PI-100). Los tipos son los del contrato, tal cual (snake_case).
 */

/** Tipos de movimiento (`TipoMovimientoApi`). */
export type TipoMovimiento = 'entrada' | 'salida' | 'ajuste' | 'devolucion' | 'inventario' | 'merma';
/** Documento que origina un movimiento. */
export type OrigenMovimiento = 'compra' | 'albaran' | 'devolucion' | 'inventario' | 'manual';
export type EstadoAlerta = 'abierta' | 'atendida';
/** Uso de una ubicación (`TipoUbicacionApi`). */
export type TipoUbicacion = 'articulos' | 'paquetes' | 'devoluciones' | 'cancelados' | 'muelle';

/** Almacén en los listados (`AlmacenListado`). */
export interface Almacen {
  id: string;
  codigo: string;
  nombre: string;
  estado: 'alta' | 'baja';
}

/** Ubicación de un almacén (`UbicacionApi`): pasillo-estante-hueco (PI-18). */
export interface Ubicacion {
  id: string;
  codigo: string;
  tipo: TipoUbicacion;
  capacidad?: number | null;
}

/** Ficha completa de un almacén (`AlmacenFicha`). */
export interface AlmacenFicha extends Almacen {
  direccion?: DireccionApi | null;
  /** AAAA-MM-DD. */
  fecha_alta: string;
  fecha_baja?: string | null;
  motivo_baja?: string | null;
  ubicaciones: Ubicacion[];
  /** Unidades guardadas, sumando todos los artículos. */
  unidades: number;
}

export interface PeticionNuevoAlmacen {
  codigo: string;
  nombre: string;
  direccion: DireccionApi;
}

export interface PeticionModificarAlmacen {
  nombre?: string;
  direccion?: DireccionApi;
}

export interface PeticionNuevaUbicacion {
  codigo: string;
  tipo: TipoUbicacion;
  capacidad?: number | null;
}

/** `capacidad: null` la borra; el código no cambia. */
export interface PeticionModificarUbicacion {
  tipo?: TipoUbicacion;
  capacidad?: number | null;
}

/** Existencias de un artículo en un almacén (`ExistenciaApi`). */
export interface Existencia {
  almacen_id: string;
  almacen_codigo: string;
  articulo_id: string;
  articulo_codigo: string;
  articulo_nombre: string;
  cantidad: number;
  /** Comprometida en pedidos no servidos (hoy el servidor aún no reserva: sale 0). */
  cantidad_reservada: number;
  disponible: number;
  /** Umbral de existencias bajas que se aplica: el del artículo o el general (PI-100). */
  umbral: number;
  bajo_minimo: boolean;
  alerta_id?: string | null;
}

/** Movimiento de almacén (`MovimientoApi`): no se modifica ni se borra (RNF-08). */
export interface Movimiento {
  id: string;
  almacen_id: string;
  almacen_codigo: string;
  articulo_id: string;
  articulo_codigo: string;
  articulo_nombre: string;
  tipo: TipoMovimiento;
  /** Variación con signo: una salida de 5 es −5; un recuento, la diferencia con lo que había. */
  cantidad: number;
  momento: string;
  observaciones?: string | null;
  origen_tipo: OrigenMovimiento;
  origen_id?: string | null;
  ubicacion_id?: string | null;
  usuario_id?: string | null;
}

export interface PeticionMovimiento {
  almacen_id: string;
  articulo_id: string;
  tipo: TipoMovimiento;
  /** Positiva en entradas, salidas, devoluciones y mermas; con signo en ajustes; lo contado en inventarios. */
  cantidad: number;
  /** Hueco donde se deja o de donde se coge, si se sabe (PI-18: «dentro de lo posible»). */
  ubicacion_id?: string | null;
  observaciones?: string | null;
}

/** Respuesta al registrar: 201 con movimiento, o 200 sin él si el recuento coincidía. */
export interface MovimientoRegistrado {
  id?: string | null;
  variacion: number;
  existencias: number;
  alerta_id?: string | null;
}

/** Alerta de existencias bajas (`AlertaApi`). */
export interface Alerta {
  id: string;
  almacen_id: string;
  almacen_codigo: string;
  articulo_id: string;
  articulo_codigo: string;
  articulo_nombre: string;
  /** Existencias cuando saltó. */
  cantidad: number;
  estado: EstadoAlerta;
  momento: string;
  atendida_en?: string | null;
  atendida_por?: string | null;
}

export interface FiltroExistencias {
  buscar?: string;
  almacen_id?: string;
  articulo_id?: string;
  con_alerta?: boolean;
  pagina?: number;
  tam?: number;
}

export interface FiltroMovimientos {
  almacen_id?: string;
  articulo_id?: string;
  tipo?: TipoMovimiento | '';
  /** AAAA-MM-DD (UTC). */
  desde?: string;
  /** AAAA-MM-DD, incluido (UTC). */
  hasta?: string;
  pagina?: number;
  tam?: number;
}

export interface FiltroAlertas {
  estado?: EstadoAlerta | '';
  almacen_id?: string;
  articulo_id?: string;
  pagina?: number;
  tam?: number;
}

@Injectable({ providedIn: 'root' })
export class AlmacenApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** almacen.existencias_ver */
  almacenes(estado: 'alta' | 'baja' | '' = 'alta'): Observable<Pagina<Almacen>> {
    return this.http.get<Pagina<Almacen>>(apiUrl(this.config, '/almacen/almacenes'), { params: limpiar({ estado, tam: 200 }) });
  }

  /** almacen.existencias_ver: con su dirección, sus ubicaciones y las unidades que guarda. */
  almacen(id: string): Observable<AlmacenFicha> {
    return this.http.get<AlmacenFicha>(apiUrl(this.config, `/almacen/almacenes/${encodeURIComponent(id)}`));
  }

  /** almacen.ubicaciones_gestionar */
  crearAlmacen(body: PeticionNuevoAlmacen): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(apiUrl(this.config, '/almacen/almacenes'), body);
  }

  /** almacen.ubicaciones_gestionar */
  modificarAlmacen(id: string, body: PeticionModificarAlmacen): Observable<void> {
    return this.http.patch<void>(apiUrl(this.config, `/almacen/almacenes/${encodeURIComponent(id)}`), body);
  }

  /** almacen.ubicaciones_gestionar. Solo si está vacío (409 si guarda existencias; RNF-08). */
  darDeBajaAlmacen(id: string, motivo: string): Observable<void> {
    return this.http.delete<void>(apiUrl(this.config, `/almacen/almacenes/${encodeURIComponent(id)}`), { params: { motivo } });
  }

  /** almacen.ubicaciones_gestionar */
  reactivarAlmacen(id: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, `/almacen/almacenes/${encodeURIComponent(id)}/reactivar`), null);
  }

  /** almacen.ubicaciones_gestionar */
  crearUbicacion(almacenId: string, body: PeticionNuevaUbicacion): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(apiUrl(this.config, `/almacen/almacenes/${encodeURIComponent(almacenId)}/ubicaciones`), body);
  }

  /** almacen.ubicaciones_gestionar */
  modificarUbicacion(almacenId: string, id: string, body: PeticionModificarUbicacion): Observable<void> {
    return this.http.patch<void>(apiUrl(this.config, `/almacen/almacenes/${encodeURIComponent(almacenId)}/ubicaciones/${encodeURIComponent(id)}`), body);
  }

  /** almacen.ubicaciones_gestionar. Solo si ningún movimiento la cita (409). */
  borrarUbicacion(almacenId: string, id: string): Observable<void> {
    return this.http.delete<void>(apiUrl(this.config, `/almacen/almacenes/${encodeURIComponent(almacenId)}/ubicaciones/${encodeURIComponent(id)}`));
  }

  /** almacen.existencias_ver */
  existencias(f: FiltroExistencias): Observable<Pagina<Existencia>> {
    return this.http.get<Pagina<Existencia>>(apiUrl(this.config, '/almacen/existencias'), { params: limpiar({ ...f }) });
  }

  /** almacen.existencias_ver */
  movimientos(f: FiltroMovimientos): Observable<Pagina<Movimiento>> {
    return this.http.get<Pagina<Movimiento>>(apiUrl(this.config, '/almacen/movimientos'), { params: limpiar({ ...f }) });
  }

  /** almacen.movimientos_crear */
  registrar(body: PeticionMovimiento): Observable<MovimientoRegistrado> {
    return this.http.post<MovimientoRegistrado>(apiUrl(this.config, '/almacen/movimientos'), body);
  }

  /** almacen.existencias_ver */
  alertas(f: FiltroAlertas): Observable<Pagina<Alerta>> {
    return this.http.get<Pagina<Alerta>>(apiUrl(this.config, '/almacen/alertas'), { params: limpiar({ ...f }) });
  }

  /** almacen.alertas_gestionar */
  atender(id: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, `/almacen/alertas/${encodeURIComponent(id)}/atender`), null);
  }

  /** almacen.alertas_gestionar. `null` quita el umbral propio y vuelve al general (PI-100). */
  fijarUmbral(articuloId: string, stockMinimo: number | null): Observable<{ alertas_abiertas: string[] }> {
    return this.http.put<{ alertas_abiertas: string[] }>(apiUrl(this.config, `/almacen/umbrales/${encodeURIComponent(articuloId)}`), { stock_minimo: stockMinimo });
  }
}

/** Quita los filtros vacíos; los booleanos solo viajan si son `true`. */
export function limpiar(f: Record<string, unknown>): Record<string, string> {
  const p: Record<string, string> = {};
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '' && v !== false) p[k] = String(v);
  return p;
}
