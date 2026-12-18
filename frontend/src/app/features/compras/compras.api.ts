import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { ArticuloListado, Importe, Importes, Pagina } from '../pedidos/pedidos.api';

/**
 * Compras a proveedores (HU-49; RF-113, RF-114, RN-22; PI-16, PI-99, PI-101). Contrato del módulo
 * `compras` del backend Rust (backend/openapi/openapi.json, /api/v1/compras). Pedido de compra ≠
 * recepción (albarán del proveedor) ≠ factura de proveedor ≠ pago (RN-22).
 */

export type EstadoCompra = 'borrador' | 'enviado' | 'confirmado' | 'recibido_parcial' | 'recibido' | 'cancelado';
export type EstadoPago = 'pendiente' | 'parcial' | 'pagada' | 'vencida';
export type MetodoPago = 'transferencia' | 'tarjeta' | 'efectivo' | 'domiciliacion';

export const ESTADOS_COMPRA: EstadoCompra[] = ['borrador', 'enviado', 'confirmado', 'recibido_parcial', 'recibido', 'cancelado'];
export const ESTADOS_PAGO: EstadoPago[] = ['pendiente', 'parcial', 'pagada', 'vencida'];
export const METODOS_PAGO: MetodoPago[] = ['transferencia', 'tarjeta', 'efectivo', 'domiciliacion'];

export interface PedidoCompraListado {
  id: string;
  codigo: string;
  proveedor_id: string;
  proveedor_codigo: string;
  proveedor_nombre: string;
  almacen_destino_id: string;
  almacen_codigo: string;
  almacen_nombre: string;
  pedido_venta_id?: string | null;
  pedido_venta_codigo?: string | null;
  /** AAAA-MM-DD. */
  fecha: string;
  estado: EstadoCompra;
  numero_lineas: number;
  unidades: number;
  unidades_recibidas: number;
  importes: Importes;
}

export interface LineaCompra {
  linea: number;
  articulo_id: string;
  articulo_codigo: string;
  articulo_nombre: string;
  cantidad: number;
  cantidad_recibida: number;
  precio_unitario: Importe;
  porcentaje_impuesto: number;
  importes: Importes;
}

/** Entrada en el almacén de lo recibido de una línea; las observaciones llevan el albarán. */
export interface EntradaRecibida {
  movimiento_id: string;
  linea: number;
  articulo_id: string;
  cantidad: number;
  ubicacion_id?: string | null;
  /** RFC 3339, UTC. */
  momento: string;
  usuario_id?: string | null;
  observaciones?: string | null;
}

export interface PedidoCompraFicha extends PedidoCompraListado {
  lineas: LineaCompra[];
  recepciones: EntradaRecibida[];
}

export interface FiltroCompras {
  pagina?: number;
  tam?: number;
  estado?: EstadoCompra | '';
  proveedor_id?: string;
  buscar?: string;
  articulo?: string;
  desde?: string;
  hasta?: string;
  pedido_venta_id?: string;
}

export interface LineaCompraNueva {
  articulo_id: string;
  cantidad: number;
  /** Sin precio, el servidor copia el de compra del catálogo. */
  precio_unitario?: Importe | null;
}

export interface PedidoCompraNuevo {
  proveedor_id: string;
  almacen_destino_id: string;
  pedido_venta_id?: string | null;
  lineas: LineaCompraNueva[];
}

export interface RecepcionNueva {
  albaran_proveedor: string;
  lineas: { linea: number; cantidad: number; ubicacion_id?: string | null }[];
}

export interface BorradorAutomatico {
  id: string;
  codigo: string;
  pedido_venta_id: string;
  proveedor_id: string;
  lineas: number;
}

export interface ReposicionRevisada {
  almacen_destino_id?: string | null;
  creados: BorradorAutomatico[];
  sin_proveedor: string[];
}

export interface DesgloseIva {
  porcentaje: number;
  base_cent: number;
  cuota_cent: number;
}

export interface FacturaCompraListado {
  id: string;
  proveedor_id: string;
  proveedor_codigo: string;
  proveedor_nombre: string;
  numero_proveedor: string;
  pedido_id?: string | null;
  pedido_codigo?: string | null;
  fecha: string;
  vencimiento?: string | null;
  total: Importe;
  pagado: Importe;
  estado_pago: EstadoPago;
  documento_id?: string | null;
}

export interface FacturaCompraFicha extends FacturaCompraListado {
  impuestos: DesgloseIva[];
  /** Total menos lo recibido del pedido a precio de compra; distinto de 0: revisarla. */
  diferencia_cent?: number | null;
}

export interface FacturaCompraNueva {
  proveedor_id: string;
  numero_proveedor: string;
  pedido_id?: string | null;
  fecha: string;
  vencimiento?: string | null;
  total: Importe;
  impuestos: DesgloseIva[];
  documento_id?: string | null;
}

export interface FiltroFacturasCompra {
  pagina?: number;
  tam?: number;
  proveedor_id?: string;
  pedido_id?: string;
  estado_pago?: EstadoPago | '';
  numero?: string;
  desde?: string;
  hasta?: string;
}

export interface PagoCompra {
  id: string;
  factura_id: string;
  fecha: string;
  importe: Importe;
  metodo: MetodoPago;
  referencia?: string | null;
  registrado_por?: string | null;
}

export interface PagoCompraNuevo {
  fecha?: string | null;
  importe: Importe;
  metodo: MetodoPago;
  referencia?: string | null;
}

export interface IvaSoportado {
  anio: number;
  trimestre: number;
  tipos: { porcentaje: number; base: Importe; cuota: Importe }[];
  base_cent: number;
  cuota_cent: number;
}

export interface ProveedorBreve {
  id: string;
  codigo: string;
  razon_social: string;
  estado: string;
}

export interface AlmacenBreve {
  id: string;
  codigo: string;
  nombre: string;
  estado: string;
}

function params(f: object): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

@Injectable({ providedIn: 'root' })
export class ComprasApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private url(ruta: string): string {
    return apiUrl(this.config, `/compras${ruta}`);
  }
  private id(id: string): string {
    return encodeURIComponent(id);
  }

  /** Listado con filtros combinables (compras.pedidos_ver; RF-114). */
  list(f: FiltroCompras = {}): Observable<Pagina<PedidoCompraListado>> {
    return this.http.get<Pagina<PedidoCompraListado>>(this.url('/pedidos'), { params: params(f) });
  }

  get(id: string): Observable<PedidoCompraFicha> {
    return this.http.get<PedidoCompraFicha>(this.url(`/pedidos/${this.id(id)}`));
  }

  create(body: PedidoCompraNuevo): Observable<{ id: string; codigo: string }> {
    return this.http.post<{ id: string; codigo: string }>(this.url('/pedidos'), body);
  }

  /** `enviar`, `confirmar`, `reactivar` o `eliminar`. */
  accion(id: string, accion: 'enviar' | 'confirmar' | 'reactivar' | 'eliminar'): Observable<unknown> {
    return this.http.post(this.url(`/pedidos/${this.id(id)}/${accion}`), null);
  }

  cancel(id: string, motivo: string): Observable<unknown> {
    return this.http.post(this.url(`/pedidos/${this.id(id)}/cancelar`), null, { params: params({ motivo }) });
  }

  /** Registra una entrega del proveedor (compras.pedidos_modificar [PROVISIONAL · D-01]). */
  recibir(id: string, body: RecepcionNueva): Observable<{ estado: EstadoCompra; movimientos: string[] }> {
    return this.http.post<{ estado: EstadoCompra; movimientos: string[] }>(this.url(`/pedidos/${this.id(id)}/recepciones`), body);
  }

  /** «Revisar ahora»: borradores para los pedidos de venta sin existencias (PI-99). */
  reposicion(): Observable<ReposicionRevisada> {
    return this.http.post<ReposicionRevisada>(this.url('/reposicion'), null);
  }

  facturas(f: FiltroFacturasCompra = {}): Observable<Pagina<FacturaCompraListado>> {
    return this.http.get<Pagina<FacturaCompraListado>>(this.url('/facturas'), { params: params(f) });
  }

  factura(id: string): Observable<FacturaCompraFicha> {
    return this.http.get<FacturaCompraFicha>(this.url(`/facturas/${this.id(id)}`));
  }

  registrarFactura(body: FacturaCompraNueva): Observable<{ id: string; diferencia_cent?: number | null }> {
    return this.http.post<{ id: string; diferencia_cent?: number | null }>(this.url('/facturas'), body);
  }

  pagos(facturaId: string): Observable<PagoCompra[]> {
    return this.http.get<PagoCompra[]>(this.url(`/facturas/${this.id(facturaId)}/pagos`));
  }

  pagar(facturaId: string, body: PagoCompraNuevo): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url(`/facturas/${this.id(facturaId)}/pagos`), body);
  }

  iva(anio?: number, trimestre?: number): Observable<IvaSoportado> {
    return this.http.get<IvaSoportado>(this.url('/iva'), { params: params({ anio, trimestre }) });
  }

  proveedores(): Observable<Pagina<ProveedorBreve>> {
    return this.http.get<Pagina<ProveedorBreve>>(apiUrl(this.config, '/terceros/proveedores'), { params: params({ estado: 'alta', tam: 200 }) });
  }

  almacenes(): Observable<Pagina<AlmacenBreve>> {
    return this.http.get<Pagina<AlmacenBreve>>(apiUrl(this.config, '/almacen/almacenes'), { params: params({ estado: 'alta', tam: 200 }) });
  }

  articulos(buscar: string): Observable<Pagina<ArticuloListado>> {
    return this.http.get<Pagina<ArticuloListado>>(apiUrl(this.config, '/catalogo/articulos'), { params: params({ buscar, estado: 'alta', tam: 20 }) });
  }
}
