import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { map } from 'rxjs/operators';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { AuthService } from '../../core/auth/auth.service';
import { DocType, Relation } from '../../shared/documento';
import { hoyLocal } from '../rutas/rutas.api';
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
  /** El servidor real solo da el id del vehículo: entonces no se enseña. */
  vehicle: { plate: string; model: string } | null;
  position: { lat: number; lng: number; kmh: number; at: string } | null;
  stops: DeliveryStop[];
}

/** Ruta tal como la da el servidor real (RutaApi de openapi.json). */
interface RutaApi {
  id: string;
  fecha: string;
  estado: DeliveryRoute['status'];
  paradas: {
    id: string; orden: number; tipo: string; estado: StopStatus;
    hora_estimada?: string | null; hora_real?: string | null;
    direccion?: string | null; codigo_postal?: string | null; destinatario?: string | null;
    latitud?: number | null; longitud?: number | null; orden_codigo?: string | null;
  }[];
}

/** De la ruta del servidor a la de la pantalla. Lo que el servidor aún no da (paquetes, teléfono, DNI y firma) queda vacío. */
export function desdeRutaApi(r: RutaApi): DeliveryRoute {
  return {
    id: r.id,
    date: r.fecha,
    status: r.estado,
    vehicle: null,
    position: null,
    stops: [...r.paradas].sort((a, b) => a.orden - b.orden).map((p) => ({
      id: p.id,
      order: p.orden,
      type: p.tipo,
      status: p.estado,
      eta: p.hora_estimada ?? null,
      doneAt: p.hora_real ?? null,
      address: { line1: p.direccion ?? '—', line2: null, postalCode: p.codigo_postal ?? '', city: '', lat: p.latitud ?? null, lng: p.longitud ?? null },
      recipient: { name: p.destinatario ?? null, phone: null },
      authorized: null,
      absenceNoticeAt: null,
      packages: p.orden_codigo ? [{ id: p.orden_codigo, qr: p.orden_codigo, tracking: p.orden_codigo, type: p.tipo, weightKg: null }] : [],
      attempt: null,
    })),
  };
}

/** La ruta que toca: la que está en curso; si no, la de hoy; si no, la planificada más próxima. */
export function rutaDelDia(rutas: RutaApi[], hoy = hoyLocal()): RutaApi | null {
  const vivas = rutas.filter((r) => r.estado !== 'cancelada');
  return vivas.find((r) => r.estado === 'en_curso')
    ?? vivas.find((r) => r.fecha === hoy)
    ?? vivas.filter((r) => r.estado === 'planificada' && r.fecha >= hoy).sort((a, b) => a.fecha.localeCompare(b.fecha))[0]
    ?? null;
}

/**
 * Cuerpo de POST /reparto/paradas/{id}/intentos (servidor real). Una entrega lleva la prueba: quién
 * recibe, documento y firma (RN-02) [PROVISIONAL · PI-112]. Si el cliente no firma, no se entrega:
 * queda como intento «sin_firma» con el motivo (PI-53).
 */
export function intentoReal(body: DeliveryConfirmation): Record<string, unknown> {
  const observaciones = body.notes?.trim().slice(0, 255) || null;
  // Foto del justificante de la entrega fallida (RF-136): el servidor la guarda y avisa a Flota.
  const justificante = body.photo ? { justificante: body.photo } : {};
  if (body.result !== 'entregado') return { resultado: body.result, observaciones, ...justificante };
  if (body.refusedToSign) return { resultado: 'sin_firma', observaciones, ...justificante };
  return {
    resultado: 'entregado',
    observaciones,
    prueba: {
      nombre: body.receiverName ?? '',
      es_destinatario: body.receiverIsRecipient ?? true,
      autorizacion: body.receiverIsRecipient === false ? (body.authorization ?? null) : null,
      documento_tipo: body.docType ?? 'dni',
      documento_numero: body.docNumber ?? '',
      firma: body.signature ?? '',
    },
  };
}

/** Cuerpo de POST /reparto/paradas/{id}/entrega. */
export interface DeliveryConfirmation {
  result: DeliveryResult;
  receiverName?: string;
  receiverIsRecipient?: boolean;
  /** Servidor real: cómo consta la autorización si recibe otra persona (PI-51). */
  authorization?: string;
  docType?: DocType;
  docNumber?: string;
  /** Firma del cliente: PNG en base64 (data URL). */
  signature?: string;
  refusedToSign?: boolean;
  notes?: string;
  /** Entrega fallida: foto del justificante como data URL (RF-136). Solo con el servidor real. */
  photo?: string;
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
  private readonly auth = inject(AuthService);

  /**
   * true con el servidor real: GET /reparto/mis-rutas y POST /reparto/paradas/{id}/intentos (ADR-0023).
   * El simulado sigue con su contrato [PROPUESTA] de DNI, firma y autorizaciones (PI-112, PI-51).
   */
  get real(): boolean {
    return !this.auth.isModuleSimulated('reparto');
  }

  route(): Observable<{ route: DeliveryRoute | null }> {
    if (this.real) {
      return this.http.get<RutaApi[]>(apiUrl(this.config, '/reparto/mis-rutas')).pipe(
        map((rutas) => { const r = rutaDelDia(rutas); return { route: r ? desdeRutaApi(r) : null }; }));
    }
    return this.http.get<{ route: DeliveryRoute | null }>(apiUrl(this.config, '/reparto/ruta'));
  }

  /** POST /reparto/rutas/{id}/iniciar o /cerrar (servidor real): el repartidor empieza o termina su ruta. */
  changeRoute(routeId: string, action: 'iniciar' | 'cerrar'): Observable<DeliveryRoute> {
    return this.http.post<RutaApi>(apiUrl(this.config, `/reparto/rutas/${encodeURIComponent(routeId)}/${action}`), {})
      .pipe(map(desdeRutaApi));
  }

  confirm(stopId: string, body: DeliveryConfirmation): Observable<{ id: string; status: StopStatus; at: string; notified: boolean }> {
    if (this.real) {
      return this.http.post<RutaApi>(apiUrl(this.config, `/reparto/paradas/${encodeURIComponent(stopId)}/intentos`),
        intentoReal(body)).pipe(
        map((r) => {
          const p = r.paradas.find((x) => x.id === stopId);
          return { id: stopId, status: p?.estado ?? 'completada', at: p?.hora_real ?? new Date().toISOString(), notified: false };
        }));
    }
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

  // ---- Escaneo de bultos (pantalla /reparto/escanear): servidor real o simulado, mismo contrato. ----

  /** GET /reparto/mi-ruta (reparto.mis_rutas_ver): hoja de ruta por bultos. */
  miRuta(): Observable<MiRuta> {
    return this.http.get<MiRuta>(apiUrl(this.config, '/reparto/mi-ruta'));
  }

  /** POST /reparto/lecturas (reparto.mis_entregas_registrar): lectura del QR de un bulto. */
  registrarLectura(peticion: PeticionLectura): Observable<RespuestaLectura> {
    return this.http.post<RespuestaLectura>(apiUrl(this.config, '/reparto/lecturas'), peticion);
  }
}
