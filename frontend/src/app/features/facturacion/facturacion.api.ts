import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../../core/auth/ident.models';
import { Importe } from '../pedidos/pedidos.api';

/**
 * Cliente del módulo `facturacion` del servidor (backend/openapi/openapi.json, etiqueta
 * «facturacion»): facturas emitidas solas al cobrar el pedido o a periodo vencido (PI-66), albaranes
 * ligados a la factura (PI-102), cobros y reembolsos, IVA por trimestre y «Mis facturas» del cliente.
 * Los tipos son los del contrato, tal cual (snake_case).
 */

export type TipoFactura = 'ordinaria' | 'rectificativa';
export type EstadoPago = 'pendiente' | 'parcial' | 'pagada' | 'vencida' | 'reembolsada' | 'anulada';
export type OrigenFactura = 'automatica' | 'manual' | 'solicitud_cliente';
export type EstadoAlbaran = 'emitido' | 'entregado' | 'anulado';
export type Modalidad = 'efectivo' | 'tarjeta';

export interface Factura {
  id: string;
  codigo: string;
  serie: string;
  numero: number;
  tipo: TipoFactura;
  cliente_id: string;
  cliente_codigo: string;
  cliente_nombre: string;
  pedido_id?: string | null;
  fecha_emision: string;
  periodo_desde?: string | null;
  periodo_hasta?: string | null;
  fecha_vencimiento: string;
  base: Importe;
  impuestos: Importe;
  total: Importe;
  cobrado: Importe;
  pendiente: Importe;
  /** Lo devuelto al cliente de los cobros de la factura (PI-104). */
  reembolsado?: Importe;
  estado_pago: EstadoPago;
  origen: OrigenFactura;
  rectifica_id?: string | null;
}

export interface LineaFactura {
  linea: number;
  concepto: string;
  cantidad: number;
  precio_unitario: Importe;
  porcentaje_impuesto: number;
  base: Importe;
  cuota: Importe;
}

export interface CobroFactura {
  pago_id: string;
  momento: string;
  tipo: 'cobro' | 'reembolso';
  importe: Importe;
  modalidad: string;
}

export interface Referencia {
  id: string;
  codigo: string;
}

/** Rectificativa de un reembolso parcial (total negativo, PI-104). */
export interface RectificativaParcial {
  id: string;
  codigo: string;
  total: Importe;
}

export interface FacturaDetalle {
  factura: Factura;
  pedido_codigo?: string | null;
  lineas: LineaFactura[];
  albaranes: Referencia[];
  cobros: CobroFactura[];
  rectificada_por?: Referencia | null;
  rectificativas_parciales?: RectificativaParcial[];
  rectifica?: Referencia | null;
}

export interface FacturaEmitida {
  id: string;
  codigo: string;
  cliente_id: string;
  total: Importe;
}

export interface PedidoCobrado {
  factura: FacturaEmitida | null;
  pago_id: string;
}

export interface Albaran {
  id: string;
  codigo: string;
  pedido_id: string;
  pedido_codigo: string;
  fecha: string;
  estado: EstadoAlbaran;
  factura_id?: string | null;
}

export interface Pago {
  id: string;
  cliente_id?: string | null;
  tipo: 'cobro' | 'reembolso';
  momento: string;
  importe: Importe;
  modalidad: string;
  estado: string;
  referencia?: string | null;
  pago_original_id?: string | null;
}

export interface ResumenIva {
  trimestre: number;
  porcentaje_impuesto: number;
  base: Importe;
  cuota: Importe;
}

export interface ResultadoCierre {
  emitidas: FacturaEmitida[];
  errores: { cliente_id: string; motivo: string }[];
}

export interface FiltroFacturas {
  cliente_id?: string;
  pedido_id?: string;
  tipo?: TipoFactura | '';
  estado_pago?: EstadoPago | '';
  desde?: string;
  hasta?: string;
  pagina?: number;
  tam?: number;
}

function params(f: Record<string, string | number | boolean | undefined | null>): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

@Injectable({ providedIn: 'root' })
export class FacturacionApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  private url(ruta: string): string {
    return apiUrl(this.config, `/facturacion${ruta}`);
  }

  // ---- Facturas (RF-07, RF-123, PI-66) ----

  facturas(f: FiltroFacturas): Observable<Pagina<Factura>> {
    return this.http.get<Pagina<Factura>>(this.url('/facturas'), { params: params({ ...f }) });
  }

  factura(id: string): Observable<FacturaDetalle> {
    return this.http.get<FacturaDetalle>(this.url(`/facturas/${encodeURIComponent(id)}`));
  }

  pdf(id: string): Observable<Blob> {
    return this.http.get(this.url(`/facturas/${encodeURIComponent(id)}/pdf`), { responseType: 'blob' });
  }

  rectificar(id: string, motivo: string): Observable<FacturaEmitida> {
    return this.http.post<FacturaEmitida>(this.url(`/facturas/${encodeURIComponent(id)}/rectificar`), { motivo });
  }

  cobrarFactura(id: string, modalidad: Modalidad, importe_cent?: number): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url(`/facturas/${encodeURIComponent(id)}/cobros`), { modalidad, importe_cent });
  }

  /** Factura a mano los periodos vencidos de los clientes con pagos acumulados (PI-66, PI-103). */
  cierre(): Observable<ResultadoCierre> {
    return this.http.post<ResultadoCierre>(this.url('/facturas/cierre'), {});
  }

  iva(anio: number): Observable<ResumenIva[]> {
    return this.http.get<ResumenIva[]>(this.url('/iva'), { params: params({ anio }) });
  }

  // ---- Cobro del pedido: factura inmediata o cobro a cuenta (PI-66) ----

  cobrarPedido(pedidoId: string, modalidad: Modalidad): Observable<PedidoCobrado> {
    return this.http.post<PedidoCobrado>(this.url(`/pedidos/${encodeURIComponent(pedidoId)}/cobro`), { modalidad });
  }

  // ---- Albaranes (RF-07, PI-102) ----

  albaranes(f: { pedido_id?: string; factura_id?: string; facturado?: boolean | ''; estado?: EstadoAlbaran | ''; pagina?: number; tam?: number }): Observable<Pagina<Albaran>> {
    return this.http.get<Pagina<Albaran>>(this.url('/albaranes'), { params: params({ ...f }) });
  }

  // ---- Cobros y reembolsos ----

  pagos(f: { cliente_id?: string; tipo?: 'cobro' | 'reembolso' | ''; pagina?: number; tam?: number }): Observable<Pagina<Pago>> {
    return this.http.get<Pagina<Pago>>(this.url('/pagos'), { params: params({ ...f }) });
  }

  // ---- Portal del cliente ----

  misFacturas(pagina = 1, tam = 50): Observable<Pagina<Factura>> {
    return this.http.get<Pagina<Factura>>(this.url('/mis-facturas'), { params: params({ pagina, tam }) });
  }

  miFactura(id: string): Observable<FacturaDetalle> {
    return this.http.get<FacturaDetalle>(this.url(`/mis-facturas/${encodeURIComponent(id)}`));
  }

  miPdf(id: string): Observable<Blob> {
    return this.http.get(this.url(`/mis-facturas/${encodeURIComponent(id)}/pdf`), { responseType: 'blob' });
  }

  pagarMia(id: string): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url(`/mis-facturas/${encodeURIComponent(id)}/pagar`), {});
  }
}
