import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { DireccionApi } from '../terceros/terceros.api';

/** Lo que manda el formulario público (POST /api/v1/terceros/solicitudes/alta-cliente; PI-68). */
export interface PeticionAltaCliente {
  tipo: 'particular' | 'empresa';
  nombre: string;
  apellidos: string | null;
  documento_fiscal: string;
  email: string;
  telefono: string;
  direccion: DireccionApi;
  contrasena: string;
  comentario: string | null;
}

@Injectable({ providedIn: 'root' })
export class AltaClienteApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /**
   * Pide el alta como cliente, sin sesión. No crea la cuenta: deja la solicitud en la cola, y la
   * acepta administración desde «Solicitudes» (RF-98, RN-21). El servidor limita las peticiones por IP.
   */
  solicitar(p: PeticionAltaCliente): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(apiUrl(this.config, '/terceros/solicitudes/alta-cliente'), p);
  }
}
