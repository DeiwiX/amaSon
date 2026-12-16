import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Importe, Pagina } from '../pedidos/pedidos.api';

/**
 * Envíos de particulares (HU-87, HU-39; RF-19, RF-23, RF-24, RF-25, RF-28, RN-11; RL2 §3). Contrato
 * del módulo `envios` del backend (backend/openapi/openapi.json). Tipos y cotización públicos;
 * contratar con la cuenta de cliente (envios.mis_envios_contratar). Pago simulado, sin pasarela
 * (PI-112, RNF-18). [PROPUESTA · RL2]
 */

export type EstadoEnvio = 'solicitado' | 'recogido' | 'en_almacen' | 'en_transito' | 'en_reparto' | 'entregado' | 'incidencia' | 'cancelado';
export type EtiquetaEnvio = 'comercial' | 'particular' | 'devolucion';

/** Estados a los que se puede pasar desde cada uno (igual que el servidor, [PROVISIONAL · PI-122]). */
export const SIGUIENTES_ENVIO: Record<EstadoEnvio, EstadoEnvio[]> = {
  solicitado: ['recogido', 'incidencia', 'cancelado'],
  recogido: ['en_almacen', 'incidencia'],
  en_almacen: ['en_transito', 'en_reparto', 'incidencia'],
  en_transito: ['en_almacen', 'en_reparto', 'incidencia'],
  en_reparto: ['entregado', 'incidencia'],
  entregado: [],
  incidencia: ['recogido', 'en_almacen', 'en_transito', 'en_reparto', 'cancelado'],
  cancelado: [],
};

export interface TipoPaquete {
  codigo: string;
  nombre: string;
  peso_max_g: number | null;
  largo_max_mm: number | null;
  ancho_max_mm: number | null;
  alto_max_mm: number | null;
  precio_desde: Importe | null;
}

export interface PeticionCotizacion {
  tipo_paquete: string;
  peso_g: number;
  codigo_postal_origen: string;
  codigo_postal_destino: string;
  pais_destino?: string | null;
}

export interface Cotizacion {
  tipo_paquete: string;
  peso_g: number;
  precio: Importe;
  dias_laborables: number;
  /** AAAA-MM-DD. */
  fecha_estimada: string;
}

export interface DireccionNueva {
  linea1: string;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  pais?: string | null;
}

export interface PeticionEnvio {
  tipo_paquete: string;
  peso_g: number;
  direccion_recogida_id?: string | null;
  recogida?: DireccionNueva | null;
  destinatario: { nombre: string; telefono?: string | null; email?: string | null };
  destino: DireccionNueva;
}

export interface DireccionEnvio {
  linea1: string;
  linea2: string | null;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  pais: string;
}

export interface Envio {
  id: string;
  codigo_seguimiento: string;
  etiqueta: EtiquetaEnvio;
  remitente_nombre: string;
  recogida: DireccionEnvio | null;
  destinatario_nombre: string;
  destinatario_telefono: string | null;
  destinatario_email: string | null;
  destino: DireccionEnvio | null;
  tipo_paquete: string | null;
  peso_g: number | null;
  codigo_qr: string | null;
  precio: Importe | null;
  pagado: boolean;
  estado: EstadoEnvio;
  fecha_estimada: string | null;
  entregado_en: string | null;
  creado_en: string;
  actualizado_en: string;
}

export interface PasoEnvio {
  estado: EstadoEnvio;
  momento: string;
  observaciones: string | null;
  usuario_nombre: string | null;
}

export interface FichaEnvio extends Envio {
  pasos: PasoEnvio[];
}

export interface SeguimientoEnvioPublico {
  codigo_seguimiento: string;
  estado: EstadoEnvio;
  codigo_postal: string;
  localidad: string;
  fecha_estimada: string | null;
  pasos: { estado: EstadoEnvio; momento: string }[];
}

function params(f: Record<string, string | number | undefined | null>): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

@Injectable({ providedIn: 'root' })
export class ParticularesApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** Público. */
  tiposPaquete(): Observable<TipoPaquete[]> {
    return this.http.get<TipoPaquete[]>(apiUrl(this.config, '/envios/tipos-paquete'));
  }

  /** Público, con límite de peticiones (429). */
  cotizar(p: PeticionCotizacion): Observable<Cotizacion> {
    return this.http.post<Cotizacion>(apiUrl(this.config, '/envios/cotizacion'), p);
  }

  /** envios.mis_envios_contratar. */
  contratar(p: PeticionEnvio): Observable<FichaEnvio> {
    return this.http.post<FichaEnvio>(apiUrl(this.config, '/envios/mis-envios'), p);
  }

  /** envios.mis_envios_ver. */
  misEnvios(f: { pagina?: number; tam?: number } = {}): Observable<Pagina<Envio>> {
    return this.http.get<Pagina<Envio>>(apiUrl(this.config, '/envios/mis-envios'), { params: params({ ...f }) });
  }

  /** Pago simulado (PI-112, RNF-18). */
  pagar(id: string): Observable<FichaEnvio> {
    return this.http.post<FichaEnvio>(apiUrl(this.config, `/envios/mis-envios/${encodeURIComponent(id)}/pago`), {});
  }

  /** Bandeja de Logística: envios.envios_ver. */
  envios(f: { q?: string; estado?: string; etiqueta?: string; pagina?: number; tam?: number } = {}): Observable<Pagina<Envio>> {
    return this.http.get<Pagina<Envio>>(apiUrl(this.config, '/envios/envios'), { params: params({ ...f }) });
  }

  /** envios.envios_modificar. */
  cambiarEstado(id: string, estado: EstadoEnvio, nota: string | null): Observable<FichaEnvio> {
    return this.http.post<FichaEnvio>(apiUrl(this.config, `/envios/envios/${encodeURIComponent(id)}/estado`), { estado, nota });
  }

  /** Público (RN-11). */
  seguimiento(codigo: string): Observable<SeguimientoEnvioPublico> {
    return this.http.get<SeguimientoEnvioPublico>(apiUrl(this.config, `/envios/seguimiento-envio/${encodeURIComponent(codigo)}`));
  }
}
