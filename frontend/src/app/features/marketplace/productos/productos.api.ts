import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../../core/api/api-config';
import { Importe, Pagina } from '../../pedidos/pedidos.api';

/**
 * Productos que proponen los clientes para vender en el Marketplace (RF-146) [PROPUESTA].
 * Contrato real: `backend/openapi/openapi.json`, rutas `/marketplace/mis-productos` (el cliente,
 * `marketplace.mis_productos_proponer`) y `/marketplace/productos` (administración,
 * `marketplace.productos_publicar`).
 */

export type EstadoProducto = 'pendiente' | 'publicado' | 'rechazado' | 'retirado';

export interface Producto {
  id: string;
  /** PRP-000123. */
  codigo: string;
  cliente_id: string;
  cliente_codigo: string;
  cliente_nombre: string;
  nombre: string;
  descripcion: string;
  fabricante: string | null;
  ean: string | null;
  /** Precio que propuso el cliente, sin impuestos. */
  precio_venta: Importe;
  peso_g: number | null;
  largo_mm: number | null;
  ancho_mm: number | null;
  alto_mm: number | null;
  estado: EstadoProducto;
  /** Motivo del rechazo o de la retirada. */
  motivo: string | null;
  articulo_id: string | null;
  articulo_codigo: string | null;
  /** Precio al que se vende en el escaparate, sin impuestos. */
  precio_publicado: Importe | null;
  creado_en: string;
  revisado_en: string | null;
}

/** Ficha que rellena el cliente. */
export interface PeticionProducto {
  nombre: string;
  descripcion: string;
  fabricante: string | null;
  ean: string | null;
  precio_venta: Importe;
  peso_g: number | null;
  largo_mm: number | null;
  ancho_mm: number | null;
  alto_mm: number | null;
}

/** Lo que decide administración al publicar. */
export interface PeticionPublicar {
  impuesto: string;
  /** Sin él, el precio que propuso el cliente. */
  precio_venta_centimos: number | null;
  codigo_articulo: string | null;
}

function params(f: Record<string, string | number | undefined | null>): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

@Injectable({ providedIn: 'root' })
export class ProductosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  misProductos(f: { estado?: EstadoProducto | ''; tam?: number } = {}): Observable<Pagina<Producto>> {
    return this.http.get<Pagina<Producto>>(apiUrl(this.config, '/marketplace/mis-productos'), { params: params({ ...f }) });
  }

  proponer(body: PeticionProducto): Observable<Producto> {
    return this.http.post<Producto>(apiUrl(this.config, '/marketplace/mis-productos'), body);
  }

  corregir(id: string, body: PeticionProducto): Observable<Producto> {
    return this.http.put<Producto>(apiUrl(this.config, `/marketplace/mis-productos/${encodeURIComponent(id)}`), body);
  }

  retirarMio(id: string): Observable<Producto> {
    return this.http.post<Producto>(apiUrl(this.config, `/marketplace/mis-productos/${encodeURIComponent(id)}/retirar`), {});
  }

  listar(f: { estado?: EstadoProducto | ''; tam?: number } = {}): Observable<Pagina<Producto>> {
    return this.http.get<Pagina<Producto>>(apiUrl(this.config, '/marketplace/productos'), { params: params({ ...f }) });
  }

  publicar(id: string, body: PeticionPublicar): Observable<Producto> {
    return this.http.post<Producto>(apiUrl(this.config, `/marketplace/productos/${encodeURIComponent(id)}/publicar`), body);
  }

  rechazar(id: string, motivo: string): Observable<Producto> {
    return this.http.post<Producto>(apiUrl(this.config, `/marketplace/productos/${encodeURIComponent(id)}/rechazar`), { motivo });
  }

  retirar(id: string, motivo: string): Observable<Producto> {
    return this.http.post<Producto>(apiUrl(this.config, `/marketplace/productos/${encodeURIComponent(id)}/retirar`), { motivo });
  }
}

/** Importe en euros para la pantalla (1234 → «12,34 €»). */
export function euros(i: Importe | null | undefined): string {
  if (!i) return '—';
  return (i.centimos / 100).toLocaleString('es-ES', { style: 'currency', currency: i.moneda || 'EUR' });
}

/** Lee un precio escrito por una persona («12,5», «12.50», «12») en céntimos; null si no es válido. */
export function aCentimos(texto: string): number | null {
  const t = texto.trim().replace(/\s|€/g, '').replace(',', '.');
  if (!/^\d+(\.\d{1,2})?$/.test(t)) return null;
  return Math.round(parseFloat(t) * 100);
}
