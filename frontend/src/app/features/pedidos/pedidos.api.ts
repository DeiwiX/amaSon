import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';

/**
 * Pedidos comerciales (RF-18, RF-26, RF-70). Contrato del módulo `pedidos` del backend Rust
 * (rama del equipo con el módulo pedidos, openapi.json): /pedidos/pedidos para gestión y
 * /pedidos/mis-pedidos para el cliente. Los artículos salen de /catalogo/articulos y los clientes
 * de /terceros/clientes. Pedido comercial ≠ envío (RN-22).
 */

export type EstadoPedido = 'en_preparacion' | 'preparado' | 'enviado' | 'en_reparto' | 'recibido' | 'problema' | 'cancelado';
/** `marketplace`: pedido creado al confirmar una compra del escaparate (RF-142). [PROPUESTA · RL2] */
export type Canal = 'portal' | 'telefono' | 'correo' | 'otro' | 'marketplace';

/** Estados de PI-12 en el orden en que avanza un pedido. [PROVISIONAL hasta cerrar PI-12] */
export const ESTADOS_EN_ORDEN: EstadoPedido[] = ['en_preparacion', 'preparado', 'enviado', 'en_reparto', 'recibido'];

export const ESTADO_LABELS: Record<EstadoPedido, string> = {
  en_preparacion: 'En preparación',
  preparado: 'Preparado',
  enviado: 'Enviado',
  en_reparto: 'En reparto',
  recibido: 'Recibido',
  problema: 'Con incidencia',
  cancelado: 'Cancelado',
};

export const CANAL_LABELS: Record<Canal, string> = { portal: 'Portal', telefono: 'Teléfono', correo: 'Correo', otro: 'Otro', marketplace: 'Marketplace' };

export interface Importe {
  centimos: number;
  moneda: string;
}

export interface Importes {
  base: Importe;
  impuesto: Importe;
  total: Importe;
}

export interface PedidoListado {
  id: string;
  codigo: string;
  cliente_id: string;
  cliente_codigo: string;
  cliente_nombre: string;
  /** Fecha y hora en UTC (RFC 3339). */
  momento: string;
  canal: Canal;
  estado: EstadoPedido;
  /** `pendiente`, `parcial` o `completo` (PI-102). */
  servicio: string;
  numero_lineas: number;
  importes: Importes;
}

export interface Direccion {
  linea1: string;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia?: string | null;
  pais?: string | null;
}

export interface LineaPedido {
  linea: number;
  articulo_id: string;
  articulo_codigo: string;
  articulo_nombre: string;
  cantidad: number;
  precio_unitario: Importe;
  descuento_pct: number;
  porcentaje_impuesto: number;
  importes: Importes;
}

export interface PedidoFicha extends PedidoListado {
  direccion_entrega_id?: string;
  direccion_entrega?: Direccion;
  observaciones?: string;
  lineas: LineaPedido[];
}

export interface Pagina<T> {
  datos: T[];
  pagina: number;
  tam: number;
  total: number;
}

export interface FiltroPedidos {
  pagina?: number;
  tam?: number;
  estado?: EstadoPedido | '';
  canal?: Canal | '';
  /** Busca por código del pedido o por el cliente. */
  buscar?: string;
  /** Fechas AAAA-MM-DD. */
  desde?: string;
  hasta?: string;
}

export interface LineaNueva {
  articulo_id: string;
  cantidad: number;
  descuento_pct?: number | null;
}

export interface PedidoNuevo {
  cliente_id: string;
  canal: Canal;
  direccion_entrega_id?: string | null;
  observaciones?: string | null;
  lineas: LineaNueva[];
}

export interface ArticuloListado {
  id: string;
  codigo: string;
  nombre: string;
  precio_venta: Importe;
  impuesto: string;
  porcentaje_impuesto: number;
  gestiona_stock: boolean;
  estado: string;
  ean?: string | null;
  fabricante?: string | null;
}

export interface ClienteListado {
  id: string;
  codigo: string;
  tipo: string;
  nombre: string;
  apellidos?: string | null;
  email: string;
  telefono: string;
  estado: string;
}

/** «1349 EUR» → «13,49 €». */
export function formatImporte(i: Importe | null | undefined): string {
  if (!i) return '—';
  return (i.centimos / 100).toLocaleString('es-ES', { style: 'currency', currency: i.moneda || 'EUR' });
}

function params(f: Record<string, string | number | undefined | null>): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

@Injectable({ providedIn: 'root' })
export class PedidosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** Gestión: listado con filtros combinables (pedidos.pedidos_ver; HU-12). */
  list(f: FiltroPedidos = {}): Observable<Pagina<PedidoListado>> {
    return this.http.get<Pagina<PedidoListado>>(apiUrl(this.config, '/pedidos/pedidos'), { params: params({ ...f }) });
  }

  get(id: string): Observable<PedidoFicha> {
    return this.http.get<PedidoFicha>(apiUrl(this.config, `/pedidos/pedidos/${encodeURIComponent(id)}`));
  }

  /** Registra un pedido (pedidos.pedidos_crear; HU-09). */
  create(body: PedidoNuevo): Observable<{ id: string; codigo: string }> {
    return this.http.post<{ id: string; codigo: string }>(apiUrl(this.config, '/pedidos/pedidos'), body);
  }

  /** Pasa el pedido a otro estado (pedidos.pedidos_modificar). */
  setEstado(id: string, estado: EstadoPedido): Observable<unknown> {
    return this.http.post(apiUrl(this.config, `/pedidos/pedidos/${encodeURIComponent(id)}/estado`), { estado });
  }

  cancel(id: string, motivo: string): Observable<unknown> {
    return this.http.post(apiUrl(this.config, `/pedidos/pedidos/${encodeURIComponent(id)}/cancelar`), null, { params: params({ motivo }) });
  }

  /** Cliente: sus pedidos (pedidos.mis_pedidos_ver; HU-10). */
  mine(f: { pagina?: number; tam?: number; estado?: EstadoPedido | '' } = {}): Observable<Pagina<PedidoListado>> {
    return this.http.get<Pagina<PedidoListado>>(apiUrl(this.config, '/pedidos/mis-pedidos'), { params: params({ ...f }) });
  }

  mineOne(id: string): Observable<PedidoFicha> {
    return this.http.get<PedidoFicha>(apiUrl(this.config, `/pedidos/mis-pedidos/${encodeURIComponent(id)}`));
  }

  articulos(buscar: string): Observable<Pagina<ArticuloListado>> {
    return this.http.get<Pagina<ArticuloListado>>(apiUrl(this.config, '/catalogo/articulos'), { params: params({ buscar, estado: 'alta', tam: 20 }) });
  }

  clientes(buscar: string): Observable<Pagina<ClienteListado>> {
    return this.http.get<Pagina<ClienteListado>>(apiUrl(this.config, '/terceros/clientes'), { params: params({ buscar, estado: 'alta', tam: 20 }) });
  }
}
