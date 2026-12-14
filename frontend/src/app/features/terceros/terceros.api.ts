import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../../core/auth/ident.models';

/**
 * Clientes y proveedores del módulo `terceros` del backend real (backend/openapi/openapi.json):
 * /api/v1/terceros/clientes y /api/v1/terceros/proveedores (RF-03, RF-112, RF-114; PI-02, PI-97, PI-98).
 * Los tipos en snake_case son los del contrato; la pantalla usa `Tercero` y `FichaTercero`, que
 * reúnen a los dos en un solo formulario (en un proveedor, `nombre` es la razón social).
 */

export type TipoTercero = 'clientes' | 'proveedores';

/** Dirección postal (DireccionApi). */
export interface DireccionApi {
  linea1: string;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  /** Código ISO de dos letras; España (`ES`) si no se envía. */
  pais?: string | null;
}

interface ClienteListadoApi {
  id: string;
  codigo: string;
  tipo: string;
  nombre: string;
  apellidos?: string | null;
  email: string;
  telefono: string;
  estado: string;
}

interface ClienteFichaApi extends ClienteListadoApi {
  documento_fiscal: string;
  direccion?: DireccionApi | null;
  es_comercial: boolean;
  es_logistico: boolean;
  tiene_cuenta: boolean;
  fecha_alta: string;
  fecha_baja?: string | null;
  motivo_baja?: string | null;
}

interface ProveedorListadoApi {
  id: string;
  codigo: string;
  razon_social: string;
  email: string;
  telefono: string;
  estado: string;
}

interface ProveedorFichaApi extends ProveedorListadoApi {
  documento_fiscal: string;
  direccion?: DireccionApi | null;
  condiciones?: string | null;
  fecha_alta: string;
  fecha_baja?: string | null;
  motivo_baja?: string | null;
}

/** Fila del listado, igual para clientes y proveedores. */
export interface Tercero {
  id: string;
  codigo: string;
  /** Nombre y apellidos, o razón social. */
  nombre: string;
  /** Solo clientes: `particular` o `empresa`. */
  tipo: string | null;
  email: string;
  telefono: string;
  activo: boolean;
}

/** Ficha completa, igual para clientes y proveedores. */
export interface FichaTercero {
  id: string;
  codigo: string;
  /** Cliente: `particular` o `empresa`. Proveedor: null. */
  tipo: 'particular' | 'empresa' | null;
  /** Nombre, o razón social si es una empresa o un proveedor. */
  nombre: string;
  apellidos: string | null;
  documento_fiscal: string;
  email: string;
  telefono: string;
  direccion: DireccionApi | null;
  /** Solo clientes. */
  es_comercial: boolean;
  es_logistico: boolean;
  tiene_cuenta: boolean;
  /** Solo proveedores: condiciones comerciales en texto libre. */
  condiciones: string | null;
  activo: boolean;
  fecha_alta: string;
  fecha_baja: string | null;
  motivo_baja: string | null;
}

/** Datos del formulario de alta o modificación. */
export interface DatosTercero {
  tipo: 'particular' | 'empresa' | null;
  nombre: string;
  apellidos: string | null;
  documento_fiscal: string;
  email: string;
  telefono: string;
  direccion: DireccionApi;
  es_comercial: boolean;
  es_logistico: boolean;
  condiciones: string | null;
}

export interface FiltroTerceros {
  buscar?: string;
  /** `alta`, `baja` o sin filtro. */
  estado?: 'alta' | 'baja' | '';
  /** Solo clientes. */
  tipo?: 'particular' | 'empresa' | '';
  pagina?: number;
  tam?: number;
}

export interface Creado {
  id: string;
  codigo: string;
}

@Injectable({ providedIn: 'root' })
export class TercerosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  private url(kind: TipoTercero, rest = ''): string {
    return apiUrl(this.config, `/terceros/${kind}${rest}`);
  }

  /** GET /terceros/{clientes|proveedores} (permiso terceros.*_ver). Filtros combinables (RF-114). */
  list(kind: TipoTercero, f: FiltroTerceros = {}): Observable<Pagina<Tercero>> {
    let params = new HttpParams().set('pagina', f.pagina ?? 1).set('tam', f.tam ?? 50);
    if (f.buscar?.trim()) params = params.set('buscar', f.buscar.trim());
    if (f.estado) params = params.set('estado', f.estado);
    if (kind === 'clientes' && f.tipo) params = params.set('tipo', f.tipo);
    return this.http.get<Pagina<ClienteListadoApi | ProveedorListadoApi>>(this.url(kind), { params }).pipe(
      map((p) => ({ ...p, datos: p.datos.map((x) => fila(x)) })),
    );
  }

  /** GET /terceros/{tipo}/{id}: la ficha completa. */
  get(kind: TipoTercero, id: string): Observable<FichaTercero> {
    return this.http.get<ClienteFichaApi | ProveedorFichaApi>(this.url(kind, `/${encodeURIComponent(id)}`)).pipe(map((x) => ficha(x)));
  }

  /** POST /terceros/{tipo} (permiso terceros.*_crear). Devuelve el código nuevo (CLI-…, PRV-…). */
  create(kind: TipoTercero, d: DatosTercero): Observable<Creado> {
    return this.http.post<Creado>(this.url(kind), kind === 'clientes' ? cuerpoCliente(d) : cuerpoProveedor(d));
  }

  /** PATCH /terceros/{tipo}/{id} (permiso terceros.*_modificar). Solo se envía lo que cambia. */
  update(kind: TipoTercero, id: string, cambios: Record<string, unknown>): Observable<void> {
    return this.http.patch<void>(this.url(kind, `/${encodeURIComponent(id)}`), cambios);
  }

  /** DELETE /terceros/{tipo}/{id}?motivo=… (permiso terceros.*_dar_baja). La ficha se conserva (PI-98). */
  deactivate(kind: TipoTercero, id: string, motivo: string): Observable<void> {
    const params = motivo.trim() ? new HttpParams().set('motivo', motivo.trim()) : undefined;
    return this.http.delete<void>(this.url(kind, `/${encodeURIComponent(id)}`), { params });
  }

  /** POST /terceros/{tipo}/{id}/reactivar (permiso terceros.*_dar_baja). */
  reactivate(kind: TipoTercero, id: string): Observable<void> {
    return this.http.post<void>(this.url(kind, `/${encodeURIComponent(id)}/reactivar`), null);
  }
}

function esProveedor(x: object): x is ProveedorListadoApi {
  return 'razon_social' in x;
}

function fila(x: ClienteListadoApi | ProveedorListadoApi): Tercero {
  return esProveedor(x)
    ? { id: x.id, codigo: x.codigo, nombre: x.razon_social, tipo: null, email: x.email, telefono: x.telefono, activo: x.estado === 'alta' }
    : {
        id: x.id, codigo: x.codigo, nombre: [x.nombre, x.apellidos].filter(Boolean).join(' '), tipo: x.tipo,
        email: x.email, telefono: x.telefono, activo: x.estado === 'alta',
      };
}

function ficha(x: ClienteFichaApi | ProveedorFichaApi): FichaTercero {
  const comun = {
    id: x.id, codigo: x.codigo, documento_fiscal: x.documento_fiscal, email: x.email, telefono: x.telefono,
    direccion: x.direccion ?? null, activo: x.estado === 'alta', fecha_alta: x.fecha_alta,
    fecha_baja: x.fecha_baja ?? null, motivo_baja: x.motivo_baja ?? null,
  };
  if (esProveedor(x)) {
    const p = x as ProveedorFichaApi;
    return { ...comun, tipo: null, nombre: p.razon_social, apellidos: null, es_comercial: false, es_logistico: false, tiene_cuenta: false, condiciones: p.condiciones ?? null };
  }
  const c = x as ClienteFichaApi;
  return {
    ...comun, tipo: c.tipo === 'empresa' ? 'empresa' : 'particular', nombre: c.nombre, apellidos: c.apellidos ?? null,
    es_comercial: c.es_comercial, es_logistico: c.es_logistico, tiene_cuenta: c.tiene_cuenta, condiciones: null,
  };
}

function direccion(d: DireccionApi): DireccionApi {
  return {
    linea1: d.linea1.trim(), linea2: d.linea2?.trim() || null, codigo_postal: d.codigo_postal.trim(),
    localidad: d.localidad.trim(), provincia: d.provincia.trim(), pais: d.pais?.trim().toUpperCase() || 'ES',
  };
}

function cuerpoCliente(d: DatosTercero) {
  return {
    tipo: d.tipo ?? 'particular', nombre: d.nombre.trim(), apellidos: d.tipo === 'empresa' ? null : d.apellidos?.trim() || null,
    documento_fiscal: d.documento_fiscal.trim(), email: d.email.trim(), telefono: d.telefono.trim(), direccion: direccion(d.direccion),
    es_comercial: d.es_comercial, es_logistico: d.es_logistico,
  };
}

function cuerpoProveedor(d: DatosTercero) {
  return {
    razon_social: d.nombre.trim(), documento_fiscal: d.documento_fiscal.trim(), email: d.email.trim(), telefono: d.telefono.trim(),
    direccion: direccion(d.direccion), condiciones: d.condiciones?.trim() || null,
  };
}

/**
 * Cambios de una ficha para el PATCH: solo los campos que difieren de la ficha original.
 * La dirección va entera si cambia cualquiera de sus líneas (el servidor la sustituye).
 */
export function cambiosDeTercero(kind: TipoTercero, antes: FichaTercero, d: DatosTercero): Record<string, unknown> {
  const nuevo: Record<string, unknown> = kind === 'clientes' ? cuerpoCliente(d) : cuerpoProveedor(d);
  delete nuevo['tipo']; // la clase de cliente no se cambia: el servidor no lo admite
  const viejo: Record<string, unknown> =
    kind === 'clientes'
      ? {
          nombre: antes.nombre, apellidos: antes.apellidos, documento_fiscal: antes.documento_fiscal, email: antes.email,
          telefono: antes.telefono, direccion: antes.direccion ? direccion(antes.direccion) : null,
          es_comercial: antes.es_comercial, es_logistico: antes.es_logistico,
        }
      : {
          razon_social: antes.nombre, documento_fiscal: antes.documento_fiscal, email: antes.email, telefono: antes.telefono,
          direccion: antes.direccion ? direccion(antes.direccion) : null, condiciones: antes.condiciones,
        };
  const cambios: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(nuevo)) {
    if (JSON.stringify(v ?? null) !== JSON.stringify(viejo[k] ?? null)) cambios[k] = k === 'condiciones' && v === null ? '' : v;
  }
  // Un particular que se queda sin apellidos lo rechaza el servidor; null no lo toca, así que se manda vacío.
  if ('apellidos' in cambios && cambios['apellidos'] === null) cambios['apellidos'] = '';
  return cambios;
}
