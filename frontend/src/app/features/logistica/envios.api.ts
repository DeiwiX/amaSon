import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../pedidos/pedidos.api';

/**
 * Órdenes de envío de Logística (RF-143, RF-144, RL2 §4). Contrato del módulo `envios` del backend
 * (rama feature/HU-17-envios): /envios/ordenes para Logística y /envios/seguimiento/{numero_pedido},
 * público, para el comprador (RF-26, PI-71). Una orden de envío no es el pedido comercial (RN-22):
 * la crea el Marketplace al confirmar la compra y la mueve Logística. [PROPUESTA · RL2]
 */

/** Estados de la orden (RL2 §4). Lenguaje de Logística: admisión, transporte, ruteo y entrega (RL2 §6.3). */
export type EstadoOrden = 'recibida' | 'en_preparacion' | 'en_transito' | 'en_reparto' | 'entregada' | 'incidencia' | 'cancelada';
export type OrigenMercancia = 'almacen_propio' | 'vendedor';

/** Orden normal de avance, sin incidencia ni cancelación. */
export const ESTADOS_ORDEN_EN_ORDEN: EstadoOrden[] = ['recibida', 'en_preparacion', 'en_transito', 'en_reparto', 'entregada'];

/**
 * A qué estados se puede pasar desde cada uno. [PROVISIONAL · RL2] El servidor es quien decide:
 * si no admite el cambio responde 409 y la pantalla muestra su mensaje.
 */
export const SIGUIENTES_ORDEN: Record<EstadoOrden, EstadoOrden[]> = {
  recibida: ['en_preparacion', 'incidencia', 'cancelada'],
  en_preparacion: ['en_transito', 'incidencia', 'cancelada'],
  en_transito: ['en_reparto', 'incidencia'],
  en_reparto: ['entregada', 'incidencia'],
  entregada: [],
  incidencia: ['en_preparacion', 'en_transito', 'en_reparto', 'cancelada'],
  cancelada: [],
};

export interface DestinoOrden {
  destinatario?: string | null;
  linea1?: string | null;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia?: string | null;
  pais?: string | null;
}

export interface OrdenListado {
  id: string;
  /** ENV-AAAA-NNNNNN */
  codigo: string;
  pedido_id: string;
  pedido_codigo: string;
  /** Origen de la mercancía; el enrutado real con cross-docking está fuera de alcance (PI-120). */
  origen: OrigenMercancia;
  almacen_id: string | null;
  destino: DestinoOrden;
  /** Fecha AAAA-MM-DD. */
  plazo_entrega: string;
  estado: EstadoOrden;
  /** Unidades que lleva la orden. */
  unidades?: number;
  creada_en: string;
  actualizada_en: string;
}

export interface EventoOrden {
  estado: EstadoOrden;
  momento: string;
  nota: string | null;
  usuario_nombre?: string | null;
}

export interface OrdenFicha extends OrdenListado {
  /** Historial, del más antiguo al más reciente. */
  eventos: EventoOrden[];
}

/** GET /envios/seguimiento/{numero_pedido}: solo código postal y localidad, nunca la dirección exacta. */
export interface SeguimientoEnvio {
  numero_pedido: string;
  orden_codigo: string;
  estado: EstadoOrden;
  destino: { codigo_postal: string; localidad: string };
  plazo_entrega: string | null;
  /** Sin la nota: las notas son internas de Logística y no se enseñan sin sesión. */
  eventos: { estado: EstadoOrden; momento: string; nota?: string | null }[];
}

export interface FiltroOrdenes {
  estado?: EstadoOrden | '';
  /** Busca por código de la orden, número de pedido o localidad. */
  q?: string;
  pagina?: number;
  tam?: number;
}

function params(f: Record<string, string | number | undefined | null>): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

@Injectable({ providedIn: 'root' })
export class EnviosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** Bandeja de Logística (envios.ordenes_ver). */
  ordenes(f: FiltroOrdenes = {}): Observable<Pagina<OrdenListado>> {
    return this.http.get<Pagina<OrdenListado>>(apiUrl(this.config, '/envios/ordenes'), { params: params({ ...f }) });
  }

  orden(id: string): Observable<OrdenFicha> {
    return this.http.get<OrdenFicha>(apiUrl(this.config, `/envios/ordenes/${encodeURIComponent(id)}`));
  }

  /**
   * Cambia el estado (envios.ordenes_gestionar); el servidor avisa al comprador (RF-144, PI-122).
   * La nota es obligatoria al pasar a «incidencia» (422 en `nota`).
   */
  cambiarEstado(id: string, estado: EstadoOrden, nota: string | null): Observable<OrdenFicha> {
    return this.http.post<OrdenFicha>(apiUrl(this.config, `/envios/ordenes/${encodeURIComponent(id)}/estado`), { estado, nota });
  }

  /** Público, sin sesión (RF-26, PI-71); el servidor limita las peticiones (429). */
  seguimiento(numeroPedido: string): Observable<SeguimientoEnvio> {
    return this.http.get<SeguimientoEnvio>(apiUrl(this.config, `/envios/seguimiento/${encodeURIComponent(numeroPedido)}`));
  }
}
