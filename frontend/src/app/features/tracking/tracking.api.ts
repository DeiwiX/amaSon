import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { DocType, Relation } from '../../shared/documento';
import { EstadoOrden, SeguimientoEnvio } from '../logistica/envios.api';
import { ESTADO_ORDEN_TEXTOS } from '../logistica/logistica.textos';

/**
 * Lo que enseña la pantalla de seguimiento público (sin sesión ni código: decisión del Product Owner
 * del 13 dic 2026 sobre el PI-71). Se construye con `aTracking` a partir de GET
 * /envios/seguimiento/{numero_pedido} del módulo `envios` (RF-26, RF-144). Con `reparto` activo
 * puede incluir la posición en directo o el lugar donde espera el envío [PROPUESTA · RF-135, RN-26].
 */
export interface Tracking {
  /** Número del pedido comercial con el que se consulta. */
  orderNumber: string;
  /** Código del envío que lleva el pedido (pedido ≠ envío, RF-18). */
  trackingCode: string;
  status: { code: string; name: string; final: boolean };
  /** La mercancía la tiene el vendedor: la segunda etapa es la recogida, no el almacén (PI-120). */
  fromSeller?: boolean;
  /** Solo código postal y localidad (o el punto de recogida): nunca la dirección exacta. */
  destination: { label: string };
  /** Si se recoge en un punto (RF-64): cuál y, si ya espera allí, hasta cuándo (PI-45). */
  pickupPoint?: { code: string; name: string; address: string; deadline: string | null } | null;
  estimatedDelivery: string | null;
  deliveredAt: string | null;
  events: { status: string; name: string; at: string; place: string | null; note: string | null }[];
  waitingAt: { kind: 'almacen' | 'origen'; name: string | null; place: string | null; lat: number; lng: number } | null;
  live: {
    /** La furgoneta se ve en reparto con umbral 0 o con menos de `threshold` paradas antes. */
    enabled: boolean;
    threshold: number;
    stopsRemaining: number | null;
    vehicle: { lat: number; lng: number; speedKmh: number; at: string | null } | null;
    /** Destino aproximado (~100 m). */
    destination: { lat: number; lng: number } | null;
    /**
     * Recorrido pendiente [lat, lng]. Con el servidor real, la línea recta de la furgoneta al
     * destino (ADR-0023, RNF-18); en la demo, por calles.
     */
    path: [number, number][];
    etaMinutes: number | null;
    /** `servidor`: posición del módulo `reparto`, en línea recta y redondeada (PI-110). */
    source: 'osrm' | 'tomtom' | 'linea' | 'servidor' | null;
  };
  notification: { sent: boolean; channel?: string; at?: string };
  /** Autorizar a otra persona a recibirlo (PI-51). Solo datos mínimos: iniciales y documento enmascarado. */
  authorization: DeliveryAuthorization;
}

export interface DeliveryAuthorization {
  canAuthorize: boolean;
  /** El repartidor ha avisado hace menos de 15 min de que está en la puerta y no abre nadie. */
  doorNoticeAt: string | null;
  current: { name: string; relation: Relation; docType: DocType; docMasked: string; at: string } | null;
}

/**
 * Cuerpo de POST /seguimiento/pedidos/{numero}/autorizacion. [PROPUESTA · VALIDAR con backend]
 * Ver el pedido es público (PI-71), pero autorizar a otra persona exige el código de verificación
 * que llega en el aviso al destinatario.
 */
export interface AuthorizationRequest {
  verificationCode: string;
  name: string;
  relation: Relation;
  docType: DocType;
  docNumber: string;
  notes?: string;
  /** El destinatario confirma que la persona sabe que lo recogerá y que enseñará su documento. */
  consent: boolean;
}

/**
 * `directo` de GET /envios/seguimiento/{numero} (RF-135, PI-110, ADR-0023): lo manda el servidor
 * cuando el envío va en una ruta del módulo `reparto`. Posición y destino redondeados a unos 100 m
 * [PROVISIONAL · PI-112].
 */
export interface DirectoServidor {
  /** La ruta está en curso y el umbral permite mostrar la furgoneta. */
  visible: boolean;
  /** La ruta ya ha salido del almacén. */
  en_curso?: boolean;
  /** Parámetro `reparto.paradas_ver_posicion`: 0 por defecto, durante todo el reparto. */
  umbral: number;
  paradas_antes: number;
  hora_estimada: string | null;
  posicion: { latitud: number; longitud: number; momento: string | null } | null;
  destino: { latitud: number; longitud: number } | null;
  minutos: number | null;
}

/**
 * Lo que añade a GET /envios/seguimiento/{numero} el servidor (`directo`, RF-135) y lo que de
 * momento solo añade el simulado: el directo por calles de la demo, el aviso al destinatario y
 * la autorización de entrega (PI-49, PI-51). [PROPUESTA · VALIDAR con backend]
 */
export interface SeguimientoConExtras extends SeguimientoEnvio {
  /** Del servidor, `DirectoServidor`; del simulado de la demo, ya con la forma de la pantalla. */
  directo?: DirectoServidor | Tracking['live'] | null;
  aviso?: Tracking['notification'];
  autorizacion?: DeliveryAuthorization;
}

/** Código de etapa que usa el recorrido de la pantalla (journey.ts) para cada estado de la orden. */
const CODIGO_ETAPA: Record<EstadoOrden, string> = {
  recibida: 'registrado',
  en_preparacion: 'en_almacen',
  // Desde el vendedor, la recogida ocupa la etapa del almacén. [PROVISIONAL · PI-120]
  recogida_pendiente: 'en_almacen',
  recogida: 'en_almacen',
  en_transito: 'en_transito',
  en_reparto: 'en_reparto',
  en_punto: 'en_punto',
  entregada: 'entregado',
  en_centro: 'en_centro',
  devuelta: 'devuelto',
  incidencia: 'incidencia',
  cancelada: 'cancelado',
};

const SIN_DIRECTO: Tracking['live'] = {
  enabled: false, threshold: 0, stopsRemaining: null, vehicle: null, destination: null, path: [], etaMinutes: null, source: null,
};

function esDelServidor(d: DirectoServidor | Tracking['live']): d is DirectoServidor {
  return 'visible' in d;
}

/** Convierte el `directo` del servidor en lo que pinta el mapa: línea recta hasta el destino. */
export function aDirecto(d: DirectoServidor | Tracking['live'] | null | undefined): Tracking['live'] {
  if (!d) return SIN_DIRECTO;
  if (!esDelServidor(d)) return d;
  const vehicle = d.visible && d.posicion
    ? { lat: d.posicion.latitud, lng: d.posicion.longitud, speedKmh: 0, at: d.posicion.momento }
    : null;
  const destination = d.visible && d.destino ? { lat: d.destino.latitud, lng: d.destino.longitud } : null;
  return {
    enabled: d.visible && !!vehicle,
    threshold: d.umbral,
    stopsRemaining: d.paradas_antes,
    vehicle,
    destination,
    path: vehicle && destination ? [[vehicle.lat, vehicle.lng], [destination.lat, destination.lng]] : [],
    etaMinutes: d.visible ? d.minutos : null,
    source: d.visible ? 'servidor' : null,
  };
}

/** Convierte la respuesta del módulo `envios` en lo que enseña la pantalla. */
export function aTracking(s: SeguimientoConExtras): Tracking {
  const nombre = (e: EstadoOrden) => ESTADO_ORDEN_TEXTOS[e] ?? e;
  const entrega = [...s.eventos].reverse().find((e) => e.estado === 'entregada');
  const ubicacion = s.ubicacion;
  return {
    orderNumber: s.numero_pedido,
    trackingCode: s.orden_codigo,
    status: { code: CODIGO_ETAPA[s.estado] ?? s.estado, name: nombre(s.estado), final: s.estado === 'entregada' || s.estado === 'cancelada' },
    fromSeller: s.pasos?.includes('recogida') ?? false,
    destination: { label: s.punto_recogida ? s.punto_recogida.nombre_comercio : `${s.destino.codigo_postal} ${s.destino.localidad}`.trim() },
    pickupPoint: s.punto_recogida
      ? {
          code: s.punto_recogida.codigo,
          name: s.punto_recogida.nombre_comercio,
          address: `${s.punto_recogida.linea1}, ${s.punto_recogida.codigo_postal} ${s.punto_recogida.localidad}`,
          deadline: s.recoger_antes_de ?? null,
        }
      : null,
    estimatedDelivery: s.plazo_entrega,
    deliveredAt: entrega?.momento ?? null,
    events: s.eventos.map((e) => ({ status: CODIGO_ETAPA[e.estado] ?? e.estado, name: nombre(e.estado), at: e.momento, place: null, note: e.nota ?? null })),
    waitingAt: ubicacion
      ? {
          kind: ubicacion.tipo, name: ubicacion.nombre, place: ubicacion.localidad,
          lat: ubicacion.latitud, lng: ubicacion.longitud,
        }
      : null,
    live: aDirecto(s.directo),
    notification: s.aviso ?? { sent: false },
    authorization: s.autorizacion ?? { canAuthorize: false, doorNoticeAt: null, current: null },
  };
}

@Injectable({ providedIn: 'root' })
export class TrackingApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  get(orderNumber: string): Observable<Tracking> {
    return this.http
      .get<SeguimientoConExtras>(apiUrl(this.config, `/envios/seguimiento/${encodeURIComponent(orderNumber)}`))
      .pipe(map(aTracking));
  }

  authorize(orderNumber: string, body: AuthorizationRequest): Observable<DeliveryAuthorization> {
    return this.http.post<DeliveryAuthorization>(
      apiUrl(this.config, `/seguimiento/pedidos/${encodeURIComponent(orderNumber)}/autorizacion`), body);
  }

  revoke(orderNumber: string, verificationCode: string): Observable<DeliveryAuthorization> {
    return this.http.post<DeliveryAuthorization>(
      apiUrl(this.config, `/seguimiento/pedidos/${encodeURIComponent(orderNumber)}/autorizacion/anular`), { verificationCode });
  }
}
