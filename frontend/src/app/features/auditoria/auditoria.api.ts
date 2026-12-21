import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../../core/auth/ident.models';

/** Apunte tal como lo devuelve el servidor (ApunteApi en backend/openapi/openapi.json). */
interface ApunteApi {
  id: string;
  momento: string;
  usuario?: { id: string; correo?: string | null; nombre_visible?: string | null } | null;
  modulo: string;
  accion: string;
  entidad: string;
  entidad_id?: string | null;
  departamento?: string | null;
  valores_antes?: Record<string, unknown> | null;
  valores_despues?: Record<string, unknown> | null;
  ip?: string | null;
  resultado: string;
}

/** Apunte para la pantalla. */
export interface Apunte {
  id: string;
  /** Cuándo, en UTC (ISO 8601). */
  momento: string;
  /** null en procesos automáticos o si no se conoce (inicio de sesión fallido con un correo que no existe). */
  autor: { id: string; email: string | null; nombre: string | null } | null;
  modulo: string;
  accion: string;
  entidad: string;
  entidadId: string | null;
  departamento: string | null;
  antes: Record<string, unknown> | null;
  despues: Record<string, unknown> | null;
  ip: string | null;
  resultado: string;
}

/** Filtros de la consulta; lo vacío no filtra. */
export interface FiltroAuditoria {
  /** Id del usuario que hizo la operación. */
  usuario?: string;
  /** AAAA-MM-DD o fecha y hora ISO 8601, incluido. */
  desde?: string;
  /** AAAA-MM-DD (incluye el día entero) o fecha y hora ISO 8601 (excluida). */
  hasta?: string;
  /**
   * Grupo de apuntes (hoja del cliente, 21 dic 2026): sesion, correo, ftp, documentos, datos,
   * permisos o consultas. Se combina con los demás filtros.
   */
  tipo?: string;
  modulo?: string;
  accion?: string;
  departamento?: string;
  /** ok, denegado, error o «fallido» (denegado o error). */
  resultado?: string;
  pagina?: number;
  tam?: number;
}

/** Formatos de la exportación (hoja del cliente, 21 dic 2026). */
export type FormatoExportacion = 'csv' | 'pdf';

/** Añade a `params` los filtros que no estén vacíos. */
function conFiltros(params: HttpParams, f: FiltroAuditoria): HttpParams {
  for (const k of ['usuario', 'desde', 'hasta', 'tipo', 'modulo', 'accion', 'departamento', 'resultado'] as const) {
    const v = f[k]?.trim();
    if (v) params = params.set(k, v);
  }
  return params;
}

/** Nombre del fichero exportado: «auditoria-20261221-1130.csv», con la hora del equipo. */
export function nombreExportacion(formato: FormatoExportacion, ahora = new Date()): string {
  const d = (n: number) => String(n).padStart(2, '0');
  return `auditoria-${ahora.getFullYear()}${d(ahora.getMonth() + 1)}${d(ahora.getDate())}-${d(ahora.getHours())}${d(ahora.getMinutes())}.${formato}`;
}

/**
 * GET /api/v1/ident/auditoria (permiso `ident.auditoria_ver`, RF-106, PI-94, RNF-13).
 * Solo administración (administrador y superadministrador) consulta y exporta la auditoría, aunque el
 * permiso se conceda a otro rol (§8.1, regla 11, cambiada el 21 dic 2026): a los demás el servidor
 * responde 403. Cada consulta queda a su vez apuntada, así que al paginar hay que fijar `hasta` en la
 * primera petición.
 */
@Injectable({ providedIn: 'root' })
export class AuditoriaApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  consultar(f: FiltroAuditoria): Observable<Pagina<Apunte>> {
    const params = conFiltros(new HttpParams().set('pagina', f.pagina ?? 1).set('tam', f.tam ?? 50), f);
    return this.http.get<Pagina<ApunteApi>>(apiUrl(this.config, '/ident/auditoria'), { params }).pipe(
      map((p) => ({
        ...p,
        datos: p.datos.map((a) => ({
          id: a.id,
          momento: a.momento,
          autor: a.usuario ? { id: a.usuario.id, email: a.usuario.correo ?? null, nombre: a.usuario.nombre_visible ?? null } : null,
          modulo: a.modulo,
          accion: a.accion,
          entidad: a.entidad,
          entidadId: a.entidad_id ?? null,
          departamento: a.departamento ?? null,
          antes: a.valores_antes ?? null,
          despues: a.valores_despues ?? null,
          ip: a.ip ?? null,
          resultado: a.resultado,
        })),
      })),
    );
  }

  /**
   * GET /api/v1/ident/auditoria/exportar (mismo permiso y filtros que la consulta, sin páginas):
   * CSV para Excel (separado por «;», con BOM) o PDF apaisado; hasta 10.000 apuntes. La descarga
   * queda apuntada en la propia auditoría (RF-106, RNF-13).
   */
  exportar(f: FiltroAuditoria, formato: FormatoExportacion): Observable<Blob> {
    const params = conFiltros(new HttpParams().set('formato', formato), f);
    return this.http.get(apiUrl(this.config, '/ident/auditoria/exportar'), { params, responseType: 'blob' });
  }
}
