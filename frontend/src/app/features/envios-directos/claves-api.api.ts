import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';

/**
 * Claves de la API para empresas (RF-147, contrato real de `envios`). Logística las emite a una
 * empresa cliente con cuenta del portal; la clave solo llega en la respuesta de la emisión.
 * [PROPUESTA · RL2] [PROVISIONAL · PI-121, PI-123]
 */
export interface CredencialApi {
  id: string;
  cliente_id: string;
  nombre: string;
  /** Primeros 8 caracteres de la clave, para reconocerla. */
  prefijo: string;
  estado: 'activa' | 'revocada';
  ultimo_uso_en: string | null;
  creado_en: string;
  revocada_en: string | null;
}

export interface CredencialEmitida extends CredencialApi {
  /** La clave en claro: no se vuelve a enseñar. */
  clave: string;
}

@Injectable({ providedIn: 'root' })
export class ClavesApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  listar(clienteId?: string): Observable<CredencialApi[]> {
    const params = clienteId ? new HttpParams().set('cliente_id', clienteId) : undefined;
    return this.http.get<CredencialApi[]>(apiUrl(this.config, '/envios/credenciales-api'), { params });
  }

  emitir(clienteId: string, nombre: string): Observable<CredencialEmitida> {
    return this.http.post<CredencialEmitida>(apiUrl(this.config, '/envios/credenciales-api'), { cliente_id: clienteId, nombre });
  }

  revocar(id: string): Observable<CredencialApi> {
    return this.http.post<CredencialApi>(apiUrl(this.config, `/envios/credenciales-api/${encodeURIComponent(id)}/revocacion`), {});
  }
}
