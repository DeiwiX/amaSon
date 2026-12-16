import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { ArticuloListado, Pagina } from '../pedidos/pedidos.api';

/** Dónde está la mercancía del artículo (HU-21, RL2 §5). [PROVISIONAL · PI-119, PI-120] */
export type OrigenStock = 'almacen_propio' | 'vendedor';

export interface ArticuloCatalogo extends ArticuloListado {
  origen_stock: OrigenStock;
}

/**
 * Artículos del catálogo (módulo `catalogo`): listado y cambio de dónde está la mercancía. El resto de
 * la ficha del artículo todavía no tiene pantalla.
 */
@Injectable({ providedIn: 'root' })
export class CatalogoApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** catalogo.articulos_ver */
  articulos(f: { buscar?: string; pagina?: number; tam?: number }): Observable<Pagina<ArticuloCatalogo>> {
    let p = new HttpParams();
    for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== '') p = p.set(k, String(v));
    return this.http.get<Pagina<ArticuloCatalogo>>(apiUrl(this.config, '/catalogo/articulos'), { params: p });
  }

  /** catalogo.articulos_modificar. Con «vendedor», la compra sale con recogida en su proveedor preferente. */
  cambiarOrigen(id: string, origen_stock: OrigenStock): Observable<unknown> {
    return this.http.patch(apiUrl(this.config, `/catalogo/articulos/${encodeURIComponent(id)}`), { origen_stock });
  }
}
