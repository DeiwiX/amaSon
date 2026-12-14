import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { DocType, Relation } from '../../shared/documento';
import { MiRuta, PeticionLectura, RespuestaLectura } from './reparto.models';

export { docError } from '../../shared/documento';
export type { DocType } from '../../shared/documento';

/** Tipos de GET /reparto/ruta. [PROPUESTA · VALIDAR con backend] Aún no están en el contrato del servidor Rust. */
export type StopStatus = 'pendiente' | 'completada' | 'fallida' | 'anulada';
export type DeliveryResult = 'entregado' | 'ausente' | 'rechazado' | 'direccion_erronea' | 'otro';

export interface DeliveryStop {
  id: string;
  order: number;
  type: string;
  status: StopStatus;
  eta: string | null;
  doneAt: string | null;
  address: { line1: string; line2: string | null; postalCode: string; city: string; lat: number | null; lng: number | null };
  recipient: { name: string | null; phone: string | null };
  /** Persona que el destinatario ha autorizado a recibir el paquete (PI-51). El documento llega enmascarado. */
  authorized: AuthorizedPerson | null;
  /** Último aviso «el repartidor está en tu puerta» enviado al destinatario. */
  absenceNoticeAt: string | null;
  packages: { id: string; qr: string; tracking: string; type: string; weightKg: number | null }[];
  attempt: {
    result: DeliveryResult;
    at: string;
    notes: string | null;
    receiverName: string | null;
    /** true si lo recibió otra persona con autorización del destinatario. */
    byAuthorization: boolean;
    docType: DocType | null;
    docMasked: string | null;
    signed: boolean;
    refusedToSign: boolean;
  } | null;
}

export interface AuthorizedPerson {
  id: string;
  name: string;
  relation: Relation;
  docType: DocType;
  docMasked: string;
  notes: string | null;
}

export interface DeliveryRoute {
  id: string;
  date: string;
  status: 'planificada' | 'en_curso' | 'finalizada' | 'cancelada';
  vehicle: { plate: string; model: string };
  position: { lat: number; lng: number; kmh: number; at: string } | null;
  stops: DeliveryStop[];
}

/** Cuerpo de POST /reparto/paradas/{id}/entrega. */
export interface DeliveryConfirmation {
  result: DeliveryResult;
  receiverName?: string;
  receiverIsRecipient?: boolean;
  docType?: DocType;
  docNumber?: string;
  /** Firma del cliente: PNG en base64 (data URL). */
  signature?: string;
  refusedToSign?: boolean;
  notes?: string;
}

export const RESULT_LABELS: Record<DeliveryResult, string> = {
  entregado: 'Entregado',
  ausente: 'Ausente',
  rechazado: 'Rechazado',
  direccion_erronea: 'Dirección errónea',
  otro: 'Otro motivo',
};

@Injectable({ providedIn: 'root' })
export class RepartoApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  route(): Observable<{ route: DeliveryRoute | null }> {
    return this.http.get<{ route: DeliveryRoute | null }>(apiUrl(this.config, '/reparto/ruta'));
  }

  confirm(stopId: string, body: DeliveryConfirmation): Observable<{ id: string; status: StopStatus; at: string; notified: boolean }> {
    return this.http.post<{ id: string; status: StopStatus; at: string; notified: boolean }>(
      apiUrl(this.config, `/reparto/paradas/${encodeURIComponent(stopId)}/entrega`), body);
  }

  /** ¿Ha autorizado ya el destinatario a alguien? Se consulta cada pocos segundos con el formulario abierto. */
  authorization(stopId: string): Observable<{ authorized: AuthorizedPerson | null; absenceNoticeAt: string | null }> {
    return this.http.get<{ authorized: AuthorizedPerson | null; absenceNoticeAt: string | null }>(
      apiUrl(this.config, `/reparto/paradas/${encodeURIComponent(stopId)}/autorizacion`));
  }

  /** «No abre nadie»: avisa al destinatario para que autorice a otra persona (PI-49). */
  notifyAbsence(stopId: string): Observable<{ sent: boolean; at: string | null }> {
    return this.http.post<{ sent: boolean; at: string | null }>(
      apiUrl(this.config, `/reparto/paradas/${encodeURIComponent(stopId)}/aviso-ausencia`), {});
  }

  signature(stopId: string): Observable<Blob> {
    return this.http.get(apiUrl(this.config, `/reparto/paradas/${encodeURIComponent(stopId)}/firma`), { responseType: 'blob' });
  }

  // ---- Escaneo de bultos (pantalla /reparto/escanear). [PROPUESTA] Solo responde el simulado. ----

  /** GET /reparto/mi-ruta (reparto.mis_rutas_ver): hoja de ruta por bultos. */
  miRuta(): Observable<MiRuta> {
    return this.http.get<MiRuta>(apiUrl(this.config, '/reparto/mi-ruta'));
  }

  /** POST /reparto/lecturas (reparto.mis_entregas_registrar): lectura del QR de un bulto. */
  registrarLectura(peticion: PeticionLectura): Observable<RespuestaLectura> {
    return this.http.post<RespuestaLectura>(apiUrl(this.config, '/reparto/lecturas'), peticion);
  }
}
