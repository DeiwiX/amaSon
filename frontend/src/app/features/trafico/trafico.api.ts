import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';

/** Estado del simulador (GET /reparto/simulador, ADR-0023). */
export interface EstadoSimulador {
  disponible: boolean;
  activo: boolean;
  velocidad: number;
  desde?: string | null;
  minutos_preparacion: number;
  prob_ausente: number;
}

/** Cambios del simulador; lo que no se manda no cambia. */
export interface CambioSimulador {
  activo?: boolean;
  velocidad?: number;
}

@Injectable({ providedIn: 'root' })
export class TraficoApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** Permiso `reparto.rutas_ver`. */
  estado(): Observable<EstadoSimulador> {
    return this.http.get<EstadoSimulador>(apiUrl(this.config, '/reparto/simulador'));
  }

  /** Permiso `ident.parametros_gestionar` (solo el superadministrador, §8.1 P-07). */
  cambiar(c: CambioSimulador): Observable<EstadoSimulador> {
    return this.http.put<EstadoSimulador>(apiUrl(this.config, '/reparto/simulador'), c);
  }
}
