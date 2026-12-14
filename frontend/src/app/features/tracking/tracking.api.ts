import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';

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
}

@Injectable({ providedIn: 'root' })
export class TrackingApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  get(orderNumber: string): Observable<Tracking> {
    return this.http.get<Tracking>(apiUrl(this.config, `/seguimiento/pedidos/${encodeURIComponent(orderNumber)}`));
  }
}
