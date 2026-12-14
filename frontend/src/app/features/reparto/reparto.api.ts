import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { MiRuta, PeticionLectura, RespuestaLectura } from './reparto.models';

/**
 * Rutas del repartidor. [PROPUESTA] Aún no están en el backend (módulos `envios` y `reparto`
 * por hacer): de momento solo responde el simulado. Contrato en docs/api/openapi.yaml.
 */
@Injectable({ providedIn: 'root' })
export class RepartoApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** GET /reparto/mi-ruta (reparto.mis_rutas_ver). */
  miRuta(): Observable<MiRuta> {
    return this.http.get<MiRuta>(apiUrl(this.config, '/reparto/mi-ruta'));
  }

  /** POST /reparto/lecturas (reparto.mis_entregas_registrar). */
  registrarLectura(peticion: PeticionLectura): Observable<RespuestaLectura> {
    return this.http.post<RespuestaLectura>(apiUrl(this.config, '/reparto/lecturas'), peticion);
  }
}
