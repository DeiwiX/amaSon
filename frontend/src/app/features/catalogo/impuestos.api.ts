import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';

/** Tipo de impuesto (`TipoImpuestoApi` de backend/openapi/openapi.json, PI-104). */
export interface TipoImpuesto {
  id: string;
  /** Por ejemplo `IVA21`. */
  codigo: string;
  nombre: string;
  /** Por ejemplo 21. */
  porcentaje: number;
  /** AAAA-MM-DD. */
  vigente_desde: string;
  vigente_hasta?: string | null;
  /** Vigente hoy: se puede poner en artículos nuevos. */
  vigente: boolean;
}

export type EstadoImpuesto = 'vigente' | 'cerrado' | 'futuro';

/** Hoy en AAAA-MM-DD, en hora local. */
export function hoyIso(ahora = new Date()): string {
  const d = new Date(ahora.getTime() - ahora.getTimezoneOffset() * 60_000);
  return d.toISOString().slice(0, 10);
}

/** Vigente lo dice el servidor; si no lo está, es futuro cuando aún no ha empezado y cerrado si ya pasó. */
export function estadoDe(t: TipoImpuesto, hoy = hoyIso()): EstadoImpuesto {
  if (t.vigente) return 'vigente';
  return t.vigente_desde > hoy ? 'futuro' : 'cerrado';
}

/** AAAA-MM-DD → dd/mm/aaaa. */
export function fechaCorta(iso: string | null | undefined): string {
  const m = iso?.match(/^(\d{4})-(\d{2})-(\d{2})$/);
  return m ? `${m[3]}/${m[2]}/${m[1]}` : '';
}

/** Alta (`PeticionNuevoImpuesto`). */
export interface PeticionNuevoImpuesto {
  codigo: string;
  nombre: string;
  porcentaje: number;
  vigente_desde: string;
  vigente_hasta?: string | null;
}

/** Cambios (`PeticionModificarImpuesto`): el código y el porcentaje no cambian nunca. `null` quita el fin. */
export interface PeticionModificarImpuesto {
  nombre?: string;
  vigente_hasta?: string | null;
}

/**
 * Tipos de impuesto del catálogo (módulo `catalogo`). Los consulta quien ve artículos
 * (`catalogo.articulos_ver`); los crea y modifica quien tiene `catalogo.impuestos_gestionar`
 * (Administración y Contabilidad). [PROVISIONAL] Fichero propio para no chocar con la `CatalogoApi`
 * de la PR 101; unificar cuando entre en main.
 */
@Injectable({ providedIn: 'root' })
export class ImpuestosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** GET /catalogo/impuestos, del porcentaje mayor al menor. Con `vigentes`, solo los de hoy. */
  listar(vigentes = false): Observable<TipoImpuesto[]> {
    const params = vigentes ? new HttpParams().set('vigentes', 'true') : undefined;
    return this.http.get<TipoImpuesto[]>(apiUrl(this.config, '/catalogo/impuestos'), { params });
  }

  /** POST /catalogo/impuestos (catalogo.impuestos_gestionar). 409 si el código ya existe. */
  crear(body: PeticionNuevoImpuesto): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(apiUrl(this.config, '/catalogo/impuestos'), body);
  }

  /** PATCH /catalogo/impuestos/{id} (catalogo.impuestos_gestionar). */
  modificar(id: string, body: PeticionModificarImpuesto): Observable<void> {
    return this.http.patch<void>(apiUrl(this.config, `/catalogo/impuestos/${encodeURIComponent(id)}`), body);
  }
}
