import { MockAlmacen } from './mock-almacen';
import { MockCatalogo } from './mock-catalogo';

const TODO = ['almacen.existencias_ver', 'almacen.movimientos_crear', 'almacen.alertas_gestionar',
  'catalogo.articulos_ver', 'catalogo.articulos_crear', 'catalogo.articulos_modificar', 'catalogo.articulos_dar_baja'];
const q = (o: Record<string, string> = {}) => new URLSearchParams(o);

/** Catálogo y almacén simulados con las reglas del servidor (dominio.rs del módulo almacen). */
describe('MockCatalogo y MockAlmacen', () => {
  let catalogo: MockCatalogo;
  let almacen: MockAlmacen;
  beforeEach(() => {
    catalogo = new MockCatalogo();
    catalogo.reset();
    almacen = new MockAlmacen(catalogo);
  });
  afterEach(() => catalogo.reset());

  const existencias = (articulo: string, alm = '1') =>
    (almacen.handle('GET', '/almacen/existencias', q({ articulo_id: articulo, almacen_id: alm }), null, TODO, '2')!.body as { datos: { cantidad: number; alerta_id?: string | null }[] }).datos[0];
  const mover = (tipo: string, cantidad: number, articulo = '1') =>
    almacen.handle('POST', '/almacen/movimientos', q(), { almacen_id: '1', articulo_id: articulo, tipo, cantidad }, TODO, '2')!;

  it('entradas suman, salidas restan, el inventario es lo contado y nunca queda en negativo', () => {
    expect(existencias('1').cantidad).toBe(42);
    expect(mover('entrada', 8).body).toMatchObject({ existencias: 50, variacion: 8 });
    expect(mover('salida', 10).body).toMatchObject({ existencias: 40, variacion: -10 });
    expect(mover('ajuste', -5).body).toMatchObject({ existencias: 35 });
    expect(mover('inventario', 30).body).toMatchObject({ existencias: 30, variacion: -5 });
    expect(mover('salida', 31).status).toBe(409);
    expect(mover('ajuste', 0).status).toBe(422);
  });

  it('al bajar del mínimo abre una alerta, que se atiende', () => {
    const r = mover('salida', 40);
    expect(r.status).toBe(201);
    const alerta = (r.body as { alerta_id: string }).alerta_id;
    expect(alerta).toBeTruthy();
    expect(almacen.handle('POST', `/almacen/alertas/${alerta}/atender`, q(), null, TODO, '2')!.status).toBe(204);
    expect(almacen.handle('POST', `/almacen/alertas/${alerta}/atender`, q(), null, TODO, '2')!.status).toBe(409);
  });

  it('sin permiso para registrar, el servidor lo rechaza aunque la pantalla no lo enseñe (RNF-05)', () => {
    expect(almacen.handle('POST', '/almacen/movimientos', q(), { almacen_id: '1', articulo_id: '1', tipo: 'entrada', cantidad: 1 }, ['almacen.existencias_ver'], '2')!.status).toBe(403);
  });

  it('el catálogo da de alta, valida, da de baja con motivo y reactiva', () => {
    expect(catalogo.handle('POST', '/catalogo/articulos', q(), { nombre: '', precio_venta: { centimos: -1, moneda: 'EUR' }, impuesto: 'X' }, TODO)!.status).toBe(422);
    const alta = catalogo.handle('POST', '/catalogo/articulos', q(), { nombre: 'Funda de prueba', precio_venta: { centimos: 1250, moneda: 'EUR' }, impuesto: 'IVA_GENERAL' }, TODO)!;
    expect(alta.status).toBe(201);
    const { id } = alta.body as { id: string };
    expect(catalogo.handle('DELETE', `/catalogo/articulos/${id}`, q(), null, TODO)!.status).toBe(422);
    expect(catalogo.handle('DELETE', `/catalogo/articulos/${id}`, q({ motivo: 'Descatalogado' }), null, TODO)!.status).toBe(204);
    const lista = catalogo.handle('GET', '/catalogo/articulos', q({ estado: 'alta', buscar: 'Funda de prueba' }), null, TODO)!.body as { total: number };
    expect(lista.total).toBe(0);
    expect(catalogo.handle('POST', `/catalogo/articulos/${id}/reactivar`, q(), null, TODO)!.status).toBe(204);
  });
});
