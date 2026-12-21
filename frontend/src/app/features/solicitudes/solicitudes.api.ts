import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../../core/auth/ident.models';
import { DireccionApi } from '../terceros/terceros.api';

/**
 * Cola de solicitudes de colaboración del módulo `terceros` del backend real
 * (backend/openapi/openapi.json, /api/v1/terceros/solicitudes; RF-98, RN-13, RN-16, RN-20, PI-89).
 * Los comercios que quieren ser punto de recogida se aceptan con POST /api/v1/puntos/puntos (RN-13).
 */

export type EstadoSolicitud = 'pendiente' | 'aprobada' | 'rechazada';
export type TipoColaborador = 'cliente' | 'proveedor' | 'punto_recogida';

export interface MensajeSolicitud {
  /** `solicitante` o `amason`. */
  autor: string;
  autor_usuario_id?: string | null;
  texto: string;
  /** UTC, RFC 3339. */
  momento: string;
}

export interface Solicitud {
  id: string;
  /** `correo` (escribió a un trabajador sin estar registrado) o `alta` (formulario). */
  origen: string;
  tipo?: string | null;
  nombre: string;
  email: string;
  telefono?: string | null;
  /** Buzón del trabajador al que escribió. */
  destinatario_email?: string | null;
  asunto?: string | null;
  /** Texto del correo recibido. En el listado no viene. */
  texto?: string | null;
  estado: EstadoSolicitud;
  motivo_resolucion?: string | null;
  revisada_por?: string | null;
  revisada_en?: string | null;
  recibida_en: string;
  /** Conversación. En el listado va vacía. */
  mensajes: MensajeSolicitud[];
  /** Solo en las solicitudes de alta como cliente (origen `alta`, tipo `cliente`; PI-68). En el listado no viene. */
  alta_cliente?: DatosAltaCliente | null;
}

/** Lo que trae una solicitud de alta como cliente para comprobarlo antes de aceptarla. */
export interface DatosAltaCliente {
  tipo_cliente: 'particular' | 'empresa';
  apellidos?: string | null;
  documento_fiscal: string;
  direccion: DireccionApi;
}

/** Ficha y cuenta creadas al aceptar el alta de un cliente. */
export interface AltaAceptada {
  ficha_id: string;
  codigo: string;
  usuario_id: string;
}

export interface FiltroSolicitudes {
  estado?: EstadoSolicitud | '';
  buscar?: string;
  pagina?: number;
  tam?: number;
}

/** Lo que se pide al aceptar: con qué se da de alta al colaborador. */
export interface DatosAceptacion {
  tipo: TipoColaborador;
  /** Razón social; vacío = el nombre con el que escribió. */
  nombre: string;
  documento_fiscal: string;
  /** Vacío = el teléfono que dio al escribir. */
  telefono: string;
  direccion: DireccionApi;
  motivo: string;
  /** Solo punto de recogida: paquetes que puede guardar a la vez (PI-43). */
  capacidad_maxima: number | null;
  /** Solo punto de recogida. */
  persona_contacto: string;
}

export interface Aceptada {
  /** `cliente`, `proveedor` o `punto_recogida`. */
  tipo: string;
  codigo: string;
}

@Injectable({ providedIn: 'root' })
export class SolicitudesApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  private url(rest = ''): string {
    return apiUrl(this.config, `/terceros/solicitudes${rest}`);
  }

  /** GET /terceros/solicitudes (permiso terceros.solicitudes_ver), de la más reciente a la más antigua. */
  list(f: FiltroSolicitudes = {}): Observable<Pagina<Solicitud>> {
    let params = new HttpParams().set('pagina', f.pagina ?? 1).set('tam', f.tam ?? 200);
    if (f.estado) params = params.set('estado', f.estado);
    if (f.buscar?.trim()) params = params.set('buscar', f.buscar.trim());
    return this.http.get<Pagina<Solicitud>>(this.url(), { params });
  }

  /** GET /terceros/solicitudes/{id}: con el correo recibido y la conversación. */
  get(id: string): Observable<Solicitud> {
    return this.http.get<Solicitud>(this.url(`/${encodeURIComponent(id)}`));
  }

  /** POST …/responder (permiso terceros.solicitudes_resolver). También le llega por correo. */
  responder(id: string, texto: string): Observable<void> {
    return this.http.post<void>(this.url(`/${encodeURIComponent(id)}/responder`), { texto: texto.trim() });
  }

  /** POST …/rechazar (permiso terceros.solicitudes_resolver). El motivo es obligatorio. */
  rechazar(id: string, motivo: string): Observable<void> {
    return this.http.post<void>(this.url(`/${encodeURIComponent(id)}/rechazar`), { motivo: motivo.trim() });
  }

  /**
   * Acepta la solicitud: como empresa cliente o proveedor, POST …/aprobar
   * (terceros.solicitudes_resolver); como punto de recogida, POST /puntos/puntos (puntos.puntos_crear).
   * Desde ese momento es un colaborador validado y se le puede escribir (RF-95, PI-114).
   */
  /**
   * POST …/aprobar-alta (terceros.solicitudes_resolver; PI-68): acepta una solicitud de alta como
   * cliente con los datos que mandó; crea su ficha y su cuenta ya vinculadas. Se le avisa por correo.
   */
  aceptarAlta(id: string, motivo: string): Observable<AltaAceptada> {
    return this.http.post<AltaAceptada>(this.url(`/${encodeURIComponent(id)}/aprobar-alta`), { motivo: motivo.trim() || null });
  }

  aceptar(id: string, d: DatosAceptacion): Observable<Aceptada> {
    const direccion = {
      linea1: d.direccion.linea1.trim(), linea2: d.direccion.linea2?.trim() || null, codigo_postal: d.direccion.codigo_postal.trim(),
      localidad: d.direccion.localidad.trim(), provincia: d.direccion.provincia.trim(), pais: d.direccion.pais?.trim().toUpperCase() || 'ES',
    };
    const comun = {
      documento_fiscal: d.documento_fiscal.trim(), telefono: d.telefono.trim() || null, direccion, motivo: d.motivo.trim() || null,
    };
    if (d.tipo === 'punto_recogida') {
      return this.http
        .post<{ id: string; codigo: string }>(apiUrl(this.config, '/puntos/puntos'), {
          solicitud_id: id, nombre_comercio: d.nombre.trim() || null, persona_contacto: d.persona_contacto.trim() || null,
          capacidad_maxima: d.capacidad_maxima ?? 0, ...comun,
        })
        .pipe(map((r) => ({ tipo: 'punto_recogida', codigo: r.codigo })));
    }
    return this.http.post<Aceptada>(this.url(`/${encodeURIComponent(id)}/aprobar`), { tipo: d.tipo, nombre: d.nombre.trim() || null, ...comun });
  }
}
