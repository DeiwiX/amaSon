import { TestBed } from '@angular/core/testing';
import { CarritoService } from './carrito.service';
import { ArticuloEscaparate } from './marketplace.api';

const art = (id: string, existencias: number | null, centimos = 1000, iva = 21): ArticuloEscaparate => ({
  id, codigo: `ART-${id}`, nombre: `Artículo ${id}`, descripcion: null, precio_venta: { centimos, moneda: 'EUR' },
  porcentaje_impuesto: iva, disponible: true, existencias, origen_stock: 'almacen_propio',
});

describe('CarritoService', () => {
  beforeEach(() => localStorage.removeItem('amason.carrito'));

  it('suma unidades, respeta las existencias y calcula el total con IVA', () => {
    const c = TestBed.inject(CarritoService);
    c.anadir(art('1', 3));
    c.anadir(art('1', 3), 5);
    expect(c.lineas()[0].cantidad).toBe(3);
    c.anadir(art('2', null, 500, 4), 2);
    expect(c.unidades()).toBe(5);
    expect(c.totalCentimos()).toBe(3 * 1210 + 2 * 520);
    c.cambiar(art('1', 3), 0);
    expect(c.lineas().map((l) => l.articulo.id)).toEqual(['2']);
  });

  it('se guarda en el navegador para sobrevivir al inicio de sesión', () => {
    TestBed.inject(CarritoService).anadir(art('7', null));
    expect(JSON.parse(localStorage.getItem('amason.carrito') ?? '[]')).toHaveLength(1);
    TestBed.inject(CarritoService).vaciar();
    expect(localStorage.getItem('amason.carrito')).toBe('[]');
  });
});
