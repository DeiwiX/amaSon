import { InjectionToken } from '@angular/core';

export interface ApiConfig {
  /** Raíz de la API con versión, sin barra final. Ej.: '/api/v1'. */
  baseUrl: string;
}

export const API_CONFIG = new InjectionToken<ApiConfig>('API_CONFIG');

/** Une la raíz de la API con una ruta del contrato ('/mail/folders'). */
export function apiUrl(config: ApiConfig, path: string): string {
  const base = config.baseUrl.replace(/\/+$/, '');
  const rel = path.startsWith('/') ? path : `/${path}`;
  return `${base}${rel}`;
}
