import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { DocType, Relation } from '../../shared/documento';

/**
 * Respuesta de GET /seguimiento/pedidos/{numero} (pública, sin sesión ni código: decisión del
 * Product Owner del 13 dic 2026 sobre el PI-71). [PROPUESTA · VALIDAR con backend]
 */
export interface Tracking {
  /** Número del pedido comercial con el que se consulta. */
  orderNumber: string;
  /** Código del envío que lleva el pedido (pedido ≠ envío, RF-18). */
  trackingCode: string;
  status: { code: string; name: string; final: boolean };
  /** Solo código postal y localidad (o el punto de recogida): nunca la dirección exacta. */
  destination: { label: string };
  estimatedDelivery: string | null;
  deliveredAt: string | null;
  events: { status: string; name: string; at: string; place: string | null; note: string | null }[];
  live: {
    /** true cuando quedan menos de `threshold` paradas hasta la del paquete. */
    enabled: boolean;
    threshold: number;
    stopsRemaining: number | null;
    vehicle: { lat: number; lng: number; speedKmh: number; at: string | null } | null;
    /** Destino aproximado (~100 m). */
    destination: { lat: number; lng: number } | null;
    /** Recorrido pendiente por calles [lat, lng], calculado con OSRM sobre datos de OpenStreetMap. */
    path: [number, number][];
    etaMinutes: number | null;
    source: 'osrm' | 'tomtom' | 'linea' | null;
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

@Injectable({ providedIn: 'root' })
export class TrackingApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  get(orderNumber: string): Observable<Tracking> {
    return this.http.get<Tracking>(apiUrl(this.config, `/seguimiento/pedidos/${encodeURIComponent(orderNumber)}`));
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
