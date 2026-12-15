import { Injectable, computed, signal } from '@angular/core';
import { ArticuloEscaparate } from './marketplace.api';

export interface LineaCarrito {
  articulo: ArticuloEscaparate;
  cantidad: number;
}

const CLAVE = 'amason.carrito';
const MAX = 99;

/**
 * Carrito del Marketplace (RF-142). Vive en el navegador (localStorage) para que no se pierda al
 * iniciar sesión antes de confirmar; el precio que vale es el que copia el servidor al comprar (RN-22).
 */
@Injectable({ providedIn: 'root' })
export class CarritoService {
  private readonly _lineas = signal<LineaCarrito[]>(leer());
  readonly lineas = this._lineas.asReadonly();
  readonly unidades = computed(() => this._lineas().reduce((s, l) => s + l.cantidad, 0));
  /** Total orientativo con impuestos, en céntimos. */
  readonly totalCentimos = computed(() =>
    this._lineas().reduce((s, l) => s + Math.round(l.articulo.precio_venta.centimos * (1 + l.articulo.porcentaje_impuesto / 100)) * l.cantidad, 0),
  );

  anadir(articulo: ArticuloEscaparate, cantidad = 1): void {
    const actual = this._lineas().find((l) => l.articulo.id === articulo.id)?.cantidad ?? 0;
    this.cambiar(articulo, actual + cantidad);
  }

  /** Fija la cantidad; 0 lo quita. Nunca más de lo que hay libre en almacén. */
  cambiar(articulo: ArticuloEscaparate, cantidad: number): void {
    const tope = Math.min(MAX, articulo.existencias ?? MAX);
    const n = Math.max(0, Math.min(tope, Math.floor(cantidad) || 0));
    const resto = this._lineas().filter((l) => l.articulo.id !== articulo.id);
    const existe = this._lineas().some((l) => l.articulo.id === articulo.id);
    const nuevas = n === 0 ? resto
      : existe ? this._lineas().map((l) => (l.articulo.id === articulo.id ? { articulo, cantidad: n } : l))
      : [...resto, { articulo, cantidad: n }];
    this.guardar(nuevas);
  }

  quitar(articuloId: string): void {
    this.guardar(this._lineas().filter((l) => l.articulo.id !== articuloId));
  }

  vaciar(): void {
    this.guardar([]);
  }

  private guardar(lineas: LineaCarrito[]): void {
    this._lineas.set(lineas);
    try {
      localStorage.setItem(CLAVE, JSON.stringify(lineas));
    } catch {
      // Sin almacenamiento (modo privado): el carrito dura lo que la pestaña.
    }
  }
}

function leer(): LineaCarrito[] {
  try {
    const v = JSON.parse(localStorage.getItem(CLAVE) ?? '[]');
    return Array.isArray(v) ? v.filter((l) => l?.articulo?.id && l.cantidad > 0) : [];
  } catch {
    return [];
  }
}
