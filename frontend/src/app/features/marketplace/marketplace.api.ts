import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { EstadoOrden, OrigenMercancia } from '../logistica/envios.api';
import { Importe, Pagina } from '../pedidos/pedidos.api';

/**
 * Marketplace (RF-142, RF-143, RF-144; HU-18). Contrato del módulo `marketplace` del backend
 * (rama feature/HU-18-marketplace): escaparate público y compra con sesión de cliente
 * (marketplace.comprar). La compra crea el pedido comercial (canal «marketplace») y la orden de
 * envío de Logística en la misma operación. Pago ficticio, sin pasarela (PI-112). [PROPUESTA · RL2]
 */

export interface ArticuloEscaparate {
  id: string;
  codigo: string;
  nombre: string;
  descripcion: string | null;
  precio_venta: Importe;
  porcentaje_impuesto: number;
  disponible: boolean;
  /** Unidades libres en almacén; null si el artículo no gestiona stock (dropshipping o vendedor). */
  existencias: number | null;
  origen_stock: OrigenMercancia;
  /** URL de la foto relativa a la raíz de la API, o null si no tiene. [PROPUESTA · RF-142] */
  imagen?: string | null;
}

export interface LineaCompra {
  articulo_id: string;
  cantidad: number;
}

/** Dirección postal (como DireccionApi del servidor). */
export interface DireccionPostal {
  linea1: string;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  /** ISO de dos letras; España si no se envía. */
  pais?: string | null;
}

/** Dirección guardada del comprador (GET /marketplace/mis-direcciones). */
export interface MiDireccion {
  id: string;
  /** La que se usa si no se elige ninguna. */
  predeterminada: boolean;
  direccion: DireccionPostal;
}

/** Dirección nueva escrita al comprar: el servidor la comprueba y la guarda entre las de envío (RF-142). */
export interface DireccionNueva extends DireccionPostal {
  /** Si pasa a ser la de envío por defecto. */
  predeterminada?: boolean;
}

export interface PeticionCompra {
  lineas: LineaCompra[];
  /** null: la dirección de envío predeterminada del cliente (422 en este campo si no tiene ninguna). */
  direccion_entrega_id: string | null;
  /** Dirección nueva; no se envía junto con direccion_entrega_id. */
  direccion_nueva?: DireccionNueva | null;
  /** Código del punto de recogida (PUN-000001) para recogerlo allí en lugar de en casa (RF-63, RF-64). [PROPUESTA] */
  punto_recogida?: string | null;
}

export interface CompraConfirmada {
  pedido_id?: string;
  pedido_codigo: string;
  /** Fecha prevista de entrega, AAAA-MM-DD. */
  plazo_entrega?: string | null;
  orden_codigo: string;
  /** Código de la factura inmediata, si se emite al confirmar la compra. */
  factura_codigo: string | null;
  total: Importe;
}

/** Pago preparado en las pruebas de Redsys: `url` se abre en el navegador (PI-59). [PROVISIONAL · PI-112] */
export interface PagoIniciado {
  referencia: string;
  url: string;
}

export interface EstadoPago {
  /** `sin_pedido`: Redsys aceptó el pago, pero la compra ya no se pudo registrar. */
  estado: 'pendiente' | 'pagado' | 'denegado' | 'sin_pedido';
  motivo: string | null;
  compra: CompraConfirmada | null;
}

export interface MiCompra {
  pedido_id: string;
  pedido_codigo: string;
  momento: string;
  numero_lineas: number;
  total: Importe;
  orden_codigo: string | null;
  /** Estado de la orden de Logística (RF-144). */
  estado_envio: EstadoOrden | null;
  plazo_entrega: string | null;
  /** Devolución más reciente (DEV-…), si la hay. [PROVISIONAL · PI-112] */
  devolucion_codigo?: string | null;
  estado_devolucion?: EstadoOrden | null;
  /** Último día para pedir la devolución (AAAA-MM-DD), contado desde la entrega (RF-78, PI-55). */
  devolver_hasta?: string | null;
  /** Entregado, dentro de plazo y sin otra devolución en curso. */
  puede_devolver?: boolean;
}

/** POST /marketplace/compras/{pedido_id}/devolucion. El envío de vuelta queda pagado sin cobro real (PI-112). */
export interface DevolucionPedida {
  pedido_id: string;
  pedido_codigo: string;
  devolucion_codigo: string;
  plazo_entrega: string;
  pago_vuelta: 'simulado';
}

function params(f: Record<string, string | number | undefined | null>): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

@Injectable({ providedIn: 'root' })
export class MarketplaceApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** Público, sin sesión. */
  escaparate(f: { q?: string; pagina?: number; tam?: number } = {}): Observable<Pagina<ArticuloEscaparate>> {
    return this.http.get<Pagina<ArticuloEscaparate>>(apiUrl(this.config, '/marketplace/escaparate'), { params: params({ ...f }) });
  }

  articulo(id: string): Observable<ArticuloEscaparate> {
    return this.http.get<ArticuloEscaparate>(apiUrl(this.config, `/marketplace/escaparate/${encodeURIComponent(id)}`));
  }

  /** Con sesión de cliente (marketplace.comprar). */
  comprar(body: PeticionCompra): Observable<CompraConfirmada> {
    return this.http.post<CompraConfirmada>(apiUrl(this.config, '/marketplace/compras'), body);
  }

  /** Si la tarjeta se paga en las pruebas de Redsys (parámetro marketplace.redsys_pruebas; PI-59). */
  pasarela(): Observable<{ redsys: boolean }> {
    return this.http.get<{ redsys: boolean }>(apiUrl(this.config, '/marketplace/pasarela'));
  }

  /** Prepara el pago; el pedido se crea cuando Redsys lo acepta. `url` ya es la dirección completa. */
  iniciarPago(body: PeticionCompra): Observable<PagoIniciado> {
    return this.http.post<PagoIniciado>(apiUrl(this.config, '/marketplace/pagos'), body)
      .pipe(map((p) => ({ ...p, url: apiUrl(this.config, p.url) })));
  }

  estadoPago(referencia: string): Observable<EstadoPago> {
    return this.http.get<EstadoPago>(apiUrl(this.config, `/marketplace/pagos/${encodeURIComponent(referencia)}`));
  }

  /** Direcciones guardadas del comprador, la predeterminada primero (marketplace.comprar). */
  misDirecciones(): Observable<MiDireccion[]> {
    return this.http.get<MiDireccion[]>(apiUrl(this.config, '/marketplace/mis-direcciones'));
  }

  misCompras(f: { pagina?: number; tam?: number } = {}): Observable<Pagina<MiCompra>> {
    return this.http.get<Pagina<MiCompra>>(apiUrl(this.config, '/marketplace/mis-compras'), { params: params({ ...f }) });
  }

  /** Pide la devolución de una compra entregada (RF-73, RF-75). 409 si no está entregada, fuera de plazo o ya devuelta. */
  devolver(pedidoId: string, motivo: string | null): Observable<DevolucionPedida> {
    return this.http.post<DevolucionPedida>(apiUrl(this.config, `/marketplace/compras/${encodeURIComponent(pedidoId)}/devolucion`), { motivo });
  }
}
