import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { OrdenFicha, OrdenListado } from '../logistica/envios.api';
import { Pagina } from '../pedidos/pedidos.api';

/**
 * Envíos directos de paquetería de particulares y empresas, sin compra en el Marketplace (RF-145,
 * PI-124). Contrato real del módulo `envios` (backend/openapi/openapi.json): cotización pública y
 * «Mis envíos» con el permiso `envios.mis_envios_contratar` (ámbito `propio`). El pago es ficticio
 * [PROVISIONAL · PI-112]. [PROPUESTA · RL2]
 */

export interface Importe {
  centimos: number;
  moneda: string;
}

/** Tipo de paquete del catálogo (RF-23): GET /envios/tipos-paquete, público. */
export interface TipoPaquete {
  codigo: string;
  nombre: string;
  /** Peso máximo en gramos; `null` sin límite. */
  peso_max_g: number | null;
  largo_max_mm: number | null;
  ancho_max_mm: number | null;
  alto_max_mm: number | null;
  estado: 'alta' | 'baja';
  motivo_baja: string | null;
}

/** Medidas del paquete en milímetros (RF-23); el servidor admite las tres o ninguna. */
export interface Medidas {
  largo_mm?: number | null;
  ancho_mm?: number | null;
  alto_mm?: number | null;
}

export interface PeticionCotizacion extends Medidas {
  tipo_paquete: string;
  peso_g: number;
  codigo_postal_origen: string;
  codigo_postal_destino: string;
  /** ISO 3166-1 alfa-2; por defecto, ES. */
  pais_destino?: string | null;
}

export interface Cotizacion {
  tipo_paquete: string;
  peso_g: number;
  /** Precio del tramo vigente (RF-24, PI-15). */
  precio: Importe;
  dias_laborables: number;
  /** AAAA-MM-DD. [PROVISIONAL · PI-31] */
  fecha_estimada: string;
}

/** Dirección del formulario; en `destinatario`, quién entrega o recibe el paquete. */
export interface DireccionEnvio {
  destinatario: string;
  linea1: string;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  pais?: string | null;
}

export interface NuevoEnvioDirecto extends Medidas {
  tipo_paquete: string;
  peso_g: number;
  /** Sin ella, se recoge en la dirección preferida de la ficha del cliente. */
  recogida?: DireccionEnvio | null;
  recogida_telefono?: string | null;
  destino: DireccionEnvio;
  destinatario_telefono?: string | null;
  destinatario_email?: string | null;
}

export interface EnvioDirecto extends OrdenListado {
  tipo_paquete: string | null;
  peso_g: number | null;
  precio: Importe | null;
  pagado: boolean;
}

export interface FichaEnvioDirecto extends OrdenFicha, Medidas {
  tipo_paquete: string | null;
  peso_g: number | null;
  precio: Importe | null;
  pagado: boolean;
}

@Injectable({ providedIn: 'root' })
export class EnviosDirectosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** Tipos de paquete de alta, sin sesión. */
  tiposPaquete(): Observable<TipoPaquete[]> {
    return this.http.get<TipoPaquete[]>(apiUrl(this.config, '/envios/tipos-paquete'));
  }

  /** Precio y fecha estimada, sin sesión (el servidor limita las peticiones: 429). */
  cotizar(p: PeticionCotizacion): Observable<Cotizacion> {
    return this.http.post<Cotizacion>(apiUrl(this.config, '/envios/cotizacion'), p);
  }

  misEnvios(pagina = 1, tam = 20): Observable<Pagina<EnvioDirecto>> {
    const params = new HttpParams().set('pagina', pagina).set('tam', tam);
    return this.http.get<Pagina<EnvioDirecto>>(apiUrl(this.config, '/envios/directos'), { params });
  }

  miEnvio(id: string): Observable<FichaEnvioDirecto> {
    return this.http.get<FichaEnvioDirecto>(apiUrl(this.config, `/envios/directos/${encodeURIComponent(id)}`));
  }

  /** Contrata el envío; queda pendiente de pago y no se recoge hasta pagarlo. */
  contratar(n: NuevoEnvioDirecto): Observable<FichaEnvioDirecto> {
    return this.http.post<FichaEnvioDirecto>(apiUrl(this.config, '/envios/directos'), n);
  }

  /** Pago ficticio. [PROVISIONAL · PI-112] */
  pagar(id: string): Observable<FichaEnvioDirecto> {
    return this.http.post<FichaEnvioDirecto>(apiUrl(this.config, `/envios/directos/${encodeURIComponent(id)}/pago`), {});
  }

  /** Solo antes de la recogida (409 si ya se ha recogido). */
  cancelar(id: string, motivo: string | null): Observable<FichaEnvioDirecto> {
    return this.http.post<FichaEnvioDirecto>(apiUrl(this.config, `/envios/directos/${encodeURIComponent(id)}/cancelacion`), { motivo });
  }
}

/** «12,50 €» a partir de céntimos. */
export function importeTexto(i: Importe | null | undefined): string {
  if (!i) return '—';
  return new Intl.NumberFormat('es-ES', { style: 'currency', currency: i.moneda || 'EUR' }).format(i.centimos / 100);
}
