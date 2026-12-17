import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../api/api-config';

/** Aviso del usuario (`AvisoApi` de backend/openapi/openapi.json, módulo notif). */
export interface Aviso {
  id: string;
  evento: string;
  titulo: string;
  cuerpo?: string | null;
  prioridad: 'normal' | 'critica';
  requiere_confirmacion: boolean;
  creado_en: string;
  leido_en?: string | null;
  confirmado_en?: string | null;
  referencia?: { entidad: string; id: string } | null;
}

/** Recuento para el globo de la campana (`ResumenAvisos`). */
export interface ResumenAvisos {
  no_leidos: number;
  criticos_no_leidos: number;
  sin_confirmar: number;
  ultimo_id?: string | null;
}

export interface PaginaAvisos {
  datos: Aviso[];
  pagina: number;
  tam: number;
  total: number;
}

/** Mensaje del canal `/api/v1/eventos` (`MensajeEvento`, ADR-0010). */
export interface MensajeEvento {
  modulo: string;
  tipo: string;
  datos: unknown;
  momento: string;
}

/** Llamadas HTTP de los avisos (permiso `notif.mis_avisos_ver`, «lo suyo»). */
@Injectable({ providedIn: 'root' })
export class AvisosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  list(f: { no_leidos?: boolean; pagina?: number; tam?: number } = {}): Observable<PaginaAvisos> {
    const params: Record<string, string> = {};
    if (f.no_leidos) params['no_leidos'] = 'true';
    if (f.pagina) params['pagina'] = String(f.pagina);
    if (f.tam) params['tam'] = String(f.tam);
    return this.http.get<PaginaAvisos>(apiUrl(this.config, '/notif/avisos'), { params });
  }

  resumen(): Observable<ResumenAvisos> {
    return this.http.get<ResumenAvisos>(apiUrl(this.config, '/notif/avisos/resumen'));
  }

  leer(id: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, `/notif/avisos/${encodeURIComponent(id)}/leer`), null);
  }

  leerTodos(): Observable<unknown> {
    return this.http.post(apiUrl(this.config, '/notif/avisos/leer-todos'), null);
  }

  confirmar(id: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, `/notif/avisos/${encodeURIComponent(id)}/confirmar`), null);
  }

  /** Dirección `ws://` o `wss://` del canal, en la misma máquina y puerto que la API. */
  urlEventos(): string {
    const http = apiUrl(this.config, '/eventos');
    const absoluta = /^https?:\/\//i.test(http) ? http : `${location.origin}${http}`;
    return absoluta.replace(/^http/i, 'ws');
  }
}
