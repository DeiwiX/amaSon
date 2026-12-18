import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { ArticuloListado, Importe, Pagina } from '../pedidos/pedidos.api';

/** Dónde está la mercancía del artículo (HU-21, RL2 §5). [PROVISIONAL · PI-119, PI-120] */
export type OrigenStock = 'almacen_propio' | 'vendedor';

export interface ArticuloCatalogo extends ArticuloListado {
  origen_stock: OrigenStock;
}

/** Proveedor que sirve un artículo (PI-99). El precio de compra solo llega con `catalogo.articulos_modificar`. */
export interface ProveedorDeArticulo {
  proveedor_id: string;
  codigo: string;
  razon_social: string;
  estado_proveedor: string;
  referencia_proveedor?: string;
  precio_compra?: Importe;
  plazo_entrega_dias?: number;
  preferente: boolean;
}

/** Ficha completa (GET /catalogo/articulos/{id}). */
export interface ArticuloFicha extends ArticuloCatalogo {
  ean?: string | null;
  descripcion?: string | null;
  fabricante?: string | null;
  proveedores: ProveedorDeArticulo[];
}

/** Filtros del listado (RF-114). Los precios, en céntimos. */
export interface FiltroArticulos {
  buscar?: string;
  con_existencias?: boolean;
  precio_desde?: number;
  precio_hasta?: number;
  pagina?: number;
  tam?: number;
}

/** Alta de un artículo (catalogo.articulos_crear). */
export interface PeticionArticulo {
  nombre: string;
  precio_venta: Importe;
  impuesto: string;
  fabricante?: string | null;
}

/**
 * Artículos del catálogo (módulo `catalogo`): listado con filtros, ficha con proveedores, alta,
 * edición y cambio de dónde está la mercancía.
 */
@Injectable({ providedIn: 'root' })
export class CatalogoApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** catalogo.articulos_ver */
  articulos(f: FiltroArticulos): Observable<Pagina<ArticuloCatalogo>> {
    let p = new HttpParams();
    for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== '' && v !== null) p = p.set(k, String(v));
    return this.http.get<Pagina<ArticuloCatalogo>>(apiUrl(this.config, '/catalogo/articulos'), { params: p });
  }

  /** catalogo.articulos_ver */
  ficha(id: string): Observable<ArticuloFicha> {
    return this.http.get<ArticuloFicha>(apiUrl(this.config, `/catalogo/articulos/${encodeURIComponent(id)}`));
  }

  /** catalogo.articulos_crear */
  crear(body: PeticionArticulo): Observable<{ id: string; codigo: string }> {
    return this.http.post<{ id: string; codigo: string }>(apiUrl(this.config, '/catalogo/articulos'), body);
  }

  /** catalogo.articulos_modificar. Solo se envía lo que cambia. */
  modificar(id: string, cambios: Partial<PeticionArticulo>): Observable<unknown> {
    return this.http.patch(apiUrl(this.config, `/catalogo/articulos/${encodeURIComponent(id)}`), cambios);
  }

  /** catalogo.articulos_modificar. Con «vendedor», la compra sale con recogida en su proveedor preferente. */
  cambiarOrigen(id: string, origen_stock: OrigenStock): Observable<unknown> {
    return this.http.patch(apiUrl(this.config, `/catalogo/articulos/${encodeURIComponent(id)}`), { origen_stock });
  }
}
