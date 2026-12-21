import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';

/** Parada de una ruta (ParadaApi de openapi.json). */
export interface ParadaRuta {
  id: string;
  orden: number;
  tipo: string;
  estado: 'pendiente' | 'completada' | 'fallida' | 'anulada';
  hora_estimada?: string | null;
  hora_real?: string | null;
  direccion?: string | null;
  codigo_postal?: string | null;
  destinatario?: string | null;
  orden_codigo?: string | null;
  orden_id?: string | null;
}

/** Ruta de un día (RutaApi de openapi.json). */
export interface RutaDia {
  id: string;
  fecha: string;
  estado: 'planificada' | 'en_curso' | 'finalizada' | 'cancelada';
  repartidor_id: string;
  vehiculo_id: string;
  zona_id?: string | null;
  version: number;
  distancia_estimada_m?: number | null;
  duracion_estimada_s?: number | null;
  inicio_real?: string | null;
  fin_real?: string | null;
  paradas: ParadaRuta[];
}

/** Resultado de planificar un día (PlanificacionApi). */
export interface Planificacion {
  fecha: string;
  rutas: string[];
  paradas: number;
  sin_hueco: string[];
  sin_coordenadas: string[];
}

/** Envío que no cabe en ninguna ruta en marcha (DecisionApi, RN-25, PI-108). */
export interface DecisionRuta {
  id: string;
  orden_id: string;
  orden_codigo?: string | null;
  motivo: string;
  estado: 'pendiente' | 'aceptada' | 'pospuesta';
  creada_en: string;
  ruta_propuesta_id?: string | null;
  coste_m?: number | null;
  coste_pct?: number | null;
}

/** Rutas del reparto (ADR-0023): consulta, planificación del día, inicio y cierre y decisiones. */
@Injectable({ providedIn: 'root' })
export class RutasApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** GET /reparto/rutas (reparto.rutas_ver). */
  rutas(fecha: string): Observable<RutaDia[]> {
    return this.http.get<RutaDia[]>(apiUrl(this.config, '/reparto/rutas'), { params: { fecha } });
  }

  /** POST /reparto/planificar (reparto.rutas_crear). 409 si el día ya tiene rutas. */
  planificar(fecha: string): Observable<Planificacion> {
    return this.http.post<Planificacion>(apiUrl(this.config, '/reparto/planificar'), { fecha });
  }

  /** POST /reparto/rutas/{id}/iniciar o /cerrar (reparto.rutas_modificar). */
  cambiar(id: string, accion: 'iniciar' | 'cerrar'): Observable<RutaDia> {
    return this.http.post<RutaDia>(apiUrl(this.config, `/reparto/rutas/${encodeURIComponent(id)}/${accion}`), {});
  }

  /** GET /reparto/decisiones (reparto.rutas_ver): envíos pendientes de meter en una ruta. */
  decisiones(): Observable<DecisionRuta[]> {
    return this.http.get<DecisionRuta[]>(apiUrl(this.config, '/reparto/decisiones'));
  }

  /** POST /reparto/decisiones/{id}/aceptar o /posponer (reparto.rutas_modificar). */
  resolver(id: string, accion: 'aceptar' | 'posponer'): Observable<DecisionRuta> {
    return this.http.post<DecisionRuta>(apiUrl(this.config, `/reparto/decisiones/${encodeURIComponent(id)}/${accion}`), {});
  }
}

/** Fecha local AAAA-MM-DD (no UTC: a las 00:30 en España ya es el día siguiente). */
export function hoyLocal(d = new Date()): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}
