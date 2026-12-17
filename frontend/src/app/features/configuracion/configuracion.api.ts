import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';

/** Tipo de un parámetro, como lo guarda el servidor (`nucleo::parametros::TipoParametro`). */
export type TipoParametro = 'entero' | 'decimal' | 'texto' | 'booleano' | 'json';

/** Parámetro del sistema (`Parametro` de backend/openapi/openapi.json). */
export interface Parametro {
  /** Clave con el prefijo del módulo, por ejemplo `auditoria.retencion_dias`. */
  clave: string;
  /** Valor, siempre como texto. */
  valor: string;
  tipo: TipoParametro;
  descripcion?: string | null;
  /** Último cambio en UTC (ISO 8601). No llega si conserva el valor inicial. */
  actualizado_en?: string | null;
}

/**
 * Parámetros del sistema (módulo `ident`). Los consulta y los cambia solo quien tiene
 * `ident.parametros_gestionar`, que no se concede a ningún rol: el superadministrador (§8.1, P-07).
 * El servidor lo vuelve a comprobar (RNF-05) y apunta cada cambio en la auditoría (RF-106).
 */
@Injectable({ providedIn: 'root' })
export class ParametrosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** GET /ident/parametros: todos, ordenados por clave (no se pagina). */
  listar(): Observable<Parametro[]> {
    return this.http.get<{ datos: Parametro[] }>(apiUrl(this.config, '/ident/parametros')).pipe(map((r) => r.datos));
  }

  /** PATCH /ident/parametros/{clave}: devuelve el parámetro como queda (valor ya normalizado). */
  cambiar(clave: string, valor: string): Observable<Parametro> {
    return this.http.patch<Parametro>(apiUrl(this.config, `/ident/parametros/${encodeURIComponent(clave)}`), { valor });
  }
}
