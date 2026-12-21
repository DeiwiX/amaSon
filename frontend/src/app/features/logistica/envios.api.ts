import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../pedidos/pedidos.api';

/**
 * Órdenes de envío de Logística (RF-143, RF-144, RL2 §4). Contrato del módulo `envios` del backend
 * /envios/ordenes para Logística y /envios/seguimiento/{numero_pedido},
 * público, para el comprador (RF-26, PI-71). Una orden de envío no es el pedido comercial (RN-22):
 * la crea el Marketplace al confirmar la compra y la mueve Logística. [PROPUESTA · RL2]
 */

/**
 * Estados de la orden (RL2 §4). Lenguaje de Logística: admisión, transporte, ruteo y entrega (RL2 §6.3).
 * `recogida_pendiente` y `recogida` son del recorrido desde el vendedor; `en_centro` y `devuelta`, de
 * las devoluciones. [PROVISIONAL · PI-112, PI-120]
 */
export type EstadoOrden =
  | 'recibida' | 'en_preparacion' | 'recogida_pendiente' | 'recogida' | 'en_transito' | 'en_reparto' | 'en_punto'
  | 'entregada' | 'en_centro' | 'devuelta' | 'incidencia' | 'cancelada';
/** De dónde sale la mercancía: `cliente` en una devolución o en un envío directo (RF-145). */
export type OrigenMercancia = 'almacen_propio' | 'vendedor' | 'cliente';
/**
 * Entrega al comprador, devolución (RF-73) o envío directo de un particular o una empresa sin compra
 * en el Marketplace (RF-145, PI-124). [PROVISIONAL · PI-112] [PROPUESTA · RL2]
 */
export type TipoOrden = 'entrega' | 'devolucion' | 'directo';
/**
 * Camino de estados de la orden según el origen y si va a un punto de recogida (RF-64): entonces,
 * tras el reparto, espera «en el punto» hasta que el cliente la recoge. [PROVISIONAL · PI-120]
 */
export type Recorrido = 'desde_almacen' | 'desde_vendedor' | 'devolucion' | 'desde_almacen_a_punto' | 'desde_vendedor_a_punto';

/** Pasos de cada recorrido, sin incidencia ni cancelación (los mismos que el servidor). */
export const PASOS_RECORRIDO: Record<Recorrido, EstadoOrden[]> = {
  desde_almacen: ['recibida', 'en_preparacion', 'en_transito', 'en_reparto', 'entregada'],
  desde_vendedor: ['recibida', 'recogida_pendiente', 'recogida', 'en_transito', 'en_reparto', 'entregada'],
  devolucion: ['recibida', 'recogida_pendiente', 'recogida', 'en_transito', 'en_centro', 'devuelta'],
  desde_almacen_a_punto: ['recibida', 'en_preparacion', 'en_transito', 'en_reparto', 'en_punto', 'entregada'],
  desde_vendedor_a_punto: ['recibida', 'recogida_pendiente', 'recogida', 'en_transito', 'en_reparto', 'en_punto', 'entregada'],
};

/** Orden normal de avance desde un almacén propio, sin incidencia ni cancelación. */
export const ESTADOS_ORDEN_EN_ORDEN: EstadoOrden[] = PASOS_RECORRIDO.desde_almacen;

/** Recorrido según el tipo: un envío directo se recoge en casa del cliente, como en el vendedor (RF-145). */
export function recorridoDeTipo(tipo: TipoOrden, origen: OrigenMercancia, aPunto = false): Recorrido {
  if (tipo === 'directo') return aPunto ? 'desde_vendedor_a_punto' : 'desde_vendedor';
  return recorridoDeOrigen(origen, aPunto);
}

export function recorridoDeOrigen(origen: OrigenMercancia, aPunto = false): Recorrido {
  if (origen === 'cliente') return 'devolucion';
  const r = origen === 'vendedor' ? 'desde_vendedor' : 'desde_almacen';
  return aPunto ? `${r}_a_punto` : r;
}

/**
 * A qué estados se puede pasar desde `desde`: el paso siguiente, la incidencia y la cancelación si
 * aún cabe (antes de salir o, en una entrega, en reparto, RF-74); desde una incidencia, a cualquier paso intermedio. Copia de
 * `Recorrido::siguientes` del servidor, que es quien decide (409 si no lo admite). [PROVISIONAL · PI-120]
 */
export function siguientesDe(recorrido: Recorrido, desde: EstadoOrden): EstadoOrden[] {
  const pasos = PASOS_RECORRIDO[recorrido];
  if (desde === 'cancelada' || desde === pasos[pasos.length - 1]) return [];
  // Como `Recorrido::cancelable`: antes de salir, en una incidencia y, en una entrega, también en
  // tránsito o en reparto (RF-74: el paquete vuelve a la sede al terminar la ruta).
  const antesDeSalir = ['recibida', 'en_preparacion', 'recogida_pendiente'].includes(desde) && pasos.includes(desde);
  const enReparto = ['en_transito', 'en_reparto'].includes(desde) && pasos.includes('en_reparto');
  const cancelable = desde === 'incidencia' || antesDeSalir || enReparto;
  const siguientes: EstadoOrden[] = desde === 'incidencia'
    ? pasos.slice(1, -1)
    : pasos.indexOf(desde) >= 0 && pasos.indexOf(desde) + 1 < pasos.length ? [pasos[pasos.indexOf(desde) + 1]] : [];
  if (desde !== 'incidencia') siguientes.push('incidencia');
  if (cancelable) siguientes.push('cancelada');
  return siguientes;
}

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
  /** ENV-AAAA-NNNNNN (entrega) o DEV-AAAA-NNNNNN (devolución). */
  codigo: string;
  tipo: TipoOrden;
  /** En una devolución, la orden de entrega de la que sale. */
  orden_origen_id: string | null;
  /** Motivo que dio el comprador al pedir la devolución. */
  motivo: string | null;
  /** Pago del envío de vuelta (RF-57): `simulado` es pagado sin cobro real. [PROVISIONAL · PI-112] */
  pago_vuelta: 'no_aplica' | 'pendiente' | 'simulado';
  recorrido: Recorrido;
  /** Pasos del recorrido, del primero al último. */
  pasos: EstadoOrden[];
  /** Nulo en un envío directo: no hay pedido comercial (RN-22). */
  pedido_id: string | null;
  /** En un envío directo, el número de la orden, que es su código de seguimiento. */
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
  /** Pedido entre puntos (bloque 1 de la hoja, ADR-0027): punto donde se recoge y punto al que va. */
  punto_origen_id?: string | null;
  punto_destino_id?: string | null;
}

export interface EventoOrden {
  estado: EstadoOrden;
  momento: string;
  nota: string | null;
  usuario_nombre?: string | null;
}

/** Dónde recoge Logística la mercancía: en el vendedor o, en una devolución, en casa del comprador. */
export interface RecogidaOrden {
  /** Vendedor (proveedor) al que se recoge. [PROVISIONAL · PI-119] */
  proveedor_id: string | null;
  /** En `destinatario`, quién entrega la mercancía. */
  direccion: DestinoOrden;
  telefono: string | null;
  unidades: number;
}

export interface OrdenFicha extends OrdenListado {
  recogidas: RecogidaOrden[];
  /** Estados a los que puede pasar ahora, el paso siguiente primero (lo decide el servidor). */
  siguientes: EstadoOrden[];
  /** Historial, del más antiguo al más reciente. */
  eventos: EventoOrden[];
  /** Cuándo dejó Almacén preparados todos sus paquetes (RF-51, ADR-0023); nulo si falta alguno. */
  preparada_en?: string | null;
}

/** POST /envios/mis-envios/{pedido_id}/cancelacion: el cliente cancela su envío (RF-74). [PROVISIONAL · PI-112] */
export interface EnvioCancelado {
  pedido_id: string;
  pedido_codigo: string;
  orden_codigo: string;
  anterior: EstadoOrden;
  /** Ya iba en la furgoneta: vuelve a la sede al terminar la ruta (RN-10). */
  durante_reparto: boolean;
}

/** Estados en los que el cliente aún puede cancelar su envío (lo decide el servidor: 409 si no). */
export const ESTADOS_CANCELABLES: readonly EstadoOrden[] = [
  'recibida', 'en_preparacion', 'recogida_pendiente', 'en_transito', 'en_reparto', 'incidencia',
];

/** GET /envios/seguimiento/{numero_pedido}: solo código postal y localidad, nunca la dirección exacta. */
export interface SeguimientoEnvio {
  numero_pedido: string;
  orden_codigo: string;
  estado: EstadoOrden;
  /** Pasos del recorrido de la orden (desde el almacén o desde el vendedor). */
  pasos?: EstadoOrden[];
  destino: { codigo_postal: string; localidad: string };
  plazo_entrega: string | null;
  /** Si se recoge en un punto (RF-63, RF-64): sus datos públicos. */
  punto_recogida?: { codigo: string; nombre_comercio: string; linea1: string; codigo_postal: string; localidad: string } | null;
  /** Si ya espera en el punto: hasta cuándo se puede recoger (PI-45). */
  recoger_antes_de?: string | null;
  /** Punto de espera del paquete [PROPUESTA · RF-135, RN-26]. */
  ubicacion?: {
    tipo: 'almacen' | 'origen';
    nombre: string | null;
    localidad: string | null;
    latitud: number;
    longitud: number;
  } | null;
  /** Sin la nota: las notas son internas de Logística y no se enseñan sin sesión. */
  eventos: { estado: EstadoOrden; momento: string; nota?: string | null }[];
}

export interface FiltroOrdenes {
  tipo?: TipoOrden | '';
  estado?: EstadoOrden | '';
  /** Busca por código de la orden, número de pedido o localidad. */
  q?: string;
  pagina?: number;
  tam?: number;
}

/** Datos del formulario del pedido entre dos puntos de entrega (bloque 2 de la hoja). */
export interface DatosPedidoPuntos {
  punto_origen_id: string;
  punto_destino_id: string;
  unidades: string;
  /** `AAAA-MM-DD`; vacío: dentro de dos días. */
  plazo_entrega: string;
  /** Vacío: el comercio del punto de destino. */
  destinatario: string;
}

/** Cuerpo de POST /envios/ordenes. */
export function peticionPedido(d: DatosPedidoPuntos): Record<string, unknown> {
  return {
    punto_origen_id: d.punto_origen_id,
    punto_destino_id: d.punto_destino_id,
    unidades: d.unidades.trim() ? Number(d.unidades.trim()) : null,
    plazo_entrega: d.plazo_entrega || null,
    destinatario: d.destinatario.trim() || null,
  };
}

/** Cuerpo de PATCH /envios/ordenes/{id}: solo lo que cambia. */
export function cambiosDePedido(antes: OrdenListado, d: DatosPedidoPuntos): Record<string, unknown> {
  const c: Record<string, unknown> = {};
  if (d.punto_origen_id !== (antes.punto_origen_id ?? '')) c['punto_origen_id'] = d.punto_origen_id || null;
  if (d.punto_destino_id !== (antes.punto_destino_id ?? '')) c['punto_destino_id'] = d.punto_destino_id || null;
  if (d.unidades.trim() && Number(d.unidades.trim()) !== (antes.unidades ?? 1)) c['unidades'] = Number(d.unidades.trim());
  if (d.plazo_entrega && d.plazo_entrega !== antes.plazo_entrega.slice(0, 10)) c['plazo_entrega'] = d.plazo_entrega;
  if (d.destinatario.trim() && d.destinatario.trim() !== (antes.destino.destinatario ?? '')) c['destinatario'] = d.destinatario.trim();
  return c;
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

  /**
   * Almacén deja preparados los paquetes de una orden en preparación (envios.ordenes_gestionar; RF-51,
   * ADR-0023). La orden sigue «en preparación» hasta que el reparto la mete en una ruta.
   */
  marcarPreparada(id: string): Observable<OrdenFicha> {
    return this.http.post<OrdenFicha>(apiUrl(this.config, `/envios/ordenes/${encodeURIComponent(id)}/preparada`), {});
  }

  /** El cliente cancela el envío de su pedido (envios.mis_envios_cancelar_devolver; RF-74). [PROVISIONAL · PI-112] */
  cancelarMiEnvio(pedidoId: string, motivo: string | null): Observable<EnvioCancelado> {
    return this.http.post<EnvioCancelado>(apiUrl(this.config, `/envios/mis-envios/${encodeURIComponent(pedidoId)}/cancelacion`), { motivo });
  }

  /** Pedido entre dos puntos de entrega (envios.envios_crear; bloque 2 de la hoja). */
  crearPedido(d: DatosPedidoPuntos): Observable<OrdenFicha> {
    return this.http.post<OrdenFicha>(apiUrl(this.config, '/envios/ordenes'), peticionPedido(d));
  }

  /** Cambia los puntos, las unidades, el plazo o el destinatario mientras no ha salido (envios.envios_modificar). */
  modificarPedido(id: string, cambios: Record<string, unknown>): Observable<OrdenFicha> {
    return this.http.patch<OrdenFicha>(apiUrl(this.config, `/envios/ordenes/${encodeURIComponent(id)}`), cambios);
  }

  /** Borra un pedido entre puntos recién dado de alta (envios.envios_eliminar); si ya se movió, se cancela. */
  eliminarPedido(id: string): Observable<void> {
    return this.http.delete<void>(apiUrl(this.config, `/envios/ordenes/${encodeURIComponent(id)}`));
  }

  /** Público, sin sesión (RF-26, PI-71); el servidor limita las peticiones (429). */
  seguimiento(numeroPedido: string): Observable<SeguimientoEnvio> {
    return this.http.get<SeguimientoEnvio>(apiUrl(this.config, `/envios/seguimiento/${encodeURIComponent(numeroPedido)}`));
  }
}
