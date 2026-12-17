import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../pedidos/pedidos.api';

/** Tipos de movimiento (`TipoMovimientoApi`). */
export type TipoMovimiento = 'entrada' | 'salida' | 'ajuste' | 'devolucion' | 'inventario' | 'merma';

export interface Almacen {
  id: string;
  codigo: string;
  nombre: string;
  estado: string;
}

/** Existencias de un artículo en un almacén (`ExistenciaApi`). */
export interface Existencia {
  almacen_id: string;
  almacen_codigo: string;
  articulo_id: string;
  articulo_codigo: string;
  articulo_nombre: string;
  cantidad: number;
  /** Comprometida en pedidos no servidos. */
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
  cantidad: number;
  momento: string;
  observaciones?: string | null;
  origen_tipo: string;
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
  observaciones?: string | null;
}

export interface MovimientoRegistrado {
  /** No viene si el recuento coincidía con lo que había. */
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
  cantidad: number;
  estado: 'abierta' | 'atendida' | string;
  momento: string;
  atendida_en?: string | null;
  atendida_por?: string | null;
}

/** Almacén e inventario (RF-19, RF-20; permisos `almacen.*`). */
@Injectable({ providedIn: 'root' })
export class AlmacenApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  almacenes(): Observable<Pagina<Almacen>> {
    return this.http.get<Pagina<Almacen>>(apiUrl(this.config, '/almacen/almacenes'), { params: { estado: 'alta', tam: '200' } });
  }

  existencias(f: { buscar?: string; almacen_id?: string; con_alerta?: boolean; pagina?: number; tam?: number }): Observable<Pagina<Existencia>> {
    return this.http.get<Pagina<Existencia>>(apiUrl(this.config, '/almacen/existencias'), { params: limpiar(f) });
  }

  movimientos(f: { almacen_id?: string; articulo_id?: string; tipo?: string; desde?: string; hasta?: string; pagina?: number; tam?: number }): Observable<Pagina<Movimiento>> {
    return this.http.get<Pagina<Movimiento>>(apiUrl(this.config, '/almacen/movimientos'), { params: limpiar(f) });
  }

  registrar(body: PeticionMovimiento): Observable<MovimientoRegistrado> {
    return this.http.post<MovimientoRegistrado>(apiUrl(this.config, '/almacen/movimientos'), body);
  }

  alertas(f: { estado?: string; almacen_id?: string; pagina?: number; tam?: number }): Observable<Pagina<Alerta>> {
    return this.http.get<Pagina<Alerta>>(apiUrl(this.config, '/almacen/alertas'), { params: limpiar(f) });
  }

  atender(id: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, `/almacen/alertas/${encodeURIComponent(id)}/atender`), null);
  }

  fijarUmbral(articuloId: string, stockMinimo: number | null): Observable<{ alertas_abiertas: string[] }> {
    return this.http.put<{ alertas_abiertas: string[] }>(apiUrl(this.config, `/almacen/umbrales/${encodeURIComponent(articuloId)}`), { stock_minimo: stockMinimo });
  }
}

function limpiar(f: Record<string, unknown>): Record<string, string> {
  const p: Record<string, string> = {};
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '' && v !== false) p[k] = String(v);
  return p;
}
