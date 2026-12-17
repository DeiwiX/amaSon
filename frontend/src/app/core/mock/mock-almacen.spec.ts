import { MockAlmacen, UMBRAL_GENERAL } from './mock-almacen';

const TODO = ['almacen.existencias_ver', 'almacen.movimientos_crear', 'almacen.alertas_gestionar'];
const q = (o: Record<string, string> = {}) => new URLSearchParams(o);

/** Almacén simulado con las reglas del servidor (dominio.rs del módulo almacen). */
describe('MockAlmacen', () => {
  let almacen: MockAlmacen;
  beforeEach(() => {
    almacen = new MockAlmacen();
  });

  type Fila = { cantidad: number; umbral: number; bajo_minimo: boolean; alerta_id?: string | null };
  const existencias = (articulo: string): Fila =>
    (almacen.handle('GET', '/almacen/existencias', q({ articulo_id: articulo, almacen_id: '1' }), null, TODO, '2')!.body as { datos: Fila[] }).datos[0];
  const mover = (tipo: string, cantidad: number, articulo = '1', perms = TODO) =>
    almacen.handle('POST', '/almacen/movimientos', q(), { almacen_id: '1', articulo_id: articulo, tipo, cantidad }, perms, '2')!;

  it('entradas suman, salidas restan, el ajuste lleva signo y nunca queda en negativo (PI-97)', () => {
    expect(existencias('1').cantidad).toBe(142);
    expect(mover('entrada', 8).body).toMatchObject({ existencias: 150, variacion: 8 });
    expect(mover('salida', 10).body).toMatchObject({ existencias: 140, variacion: -10 });
    expect(mover('devolucion', 2).body).toMatchObject({ existencias: 142 });
    expect(mover('merma', 2).body).toMatchObject({ existencias: 140 });
    expect(mover('ajuste', -5).body).toMatchObject({ existencias: 135 });
    expect(mover('salida', 136).status).toBe(409);
    expect(mover('ajuste', 0).status).toBe(422);
    expect(mover('salida', 0).status).toBe(422);
  });

  it('el recuento apunta la diferencia y responde 200 sin movimiento si coincide (PI-22)', () => {
    const r = mover('inventario', 140);
    expect(r.status).toBe(201);
    expect(r.body).toMatchObject({ variacion: -2, existencias: 140 });
    const ultimo = (almacen.handle('GET', '/almacen/movimientos', q({ articulo_id: '1' }), null, TODO, '2')!.body as { datos: { tipo: string; cantidad: number; origen_tipo: string }[] }).datos[0];
    expect(ultimo).toMatchObject({ tipo: 'inventario', cantidad: -2, origen_tipo: 'inventario' });
    const igual = mover('inventario', 140);
    expect(igual.status).toBe(200);
    expect(igual.body).toMatchObject({ id: null, variacion: 0 });
  });

  it('las salidas se guardan con signo, como en el servidor', () => {
    mover('salida', 3);
    const ultimo = (almacen.handle('GET', '/almacen/movimientos', q({ articulo_id: '1' }), null, TODO, '2')!.body as { datos: { cantidad: number }[] }).datos[0];
    expect(ultimo.cantidad).toBe(-3);
  });

  it('al bajar del mínimo abre una sola alerta, que se atiende y no se cierra sola (RF-117)', () => {
    const r = mover('salida', 100);
    expect(r.status).toBe(201);
    const alerta = (r.body as { alerta_id: string }).alerta_id;
    expect(alerta).toBeTruthy();
    expect((mover('salida', 1).body as { alerta_id: string | null }).alerta_id).toBeNull();
    mover('entrada', 200);
    expect(existencias('1').alerta_id).toBe(alerta);
    expect(almacen.handle('POST', `/almacen/alertas/${alerta}/atender`, q(), null, TODO, '2')!.status).toBe(204);
    expect(almacen.handle('POST', `/almacen/alertas/${alerta}/atender`, q(), null, TODO, '2')!.status).toBe(409);
  });

  it('el umbral propio se fija y con null vuelve al general (PI-100)', () => {
    expect(existencias('6').umbral).toBe(10);
    const r = almacen.handle('PUT', '/almacen/umbrales/6', q(), { stock_minimo: 20 }, TODO, '2')!;
    expect(r.status).toBe(200);
    expect((r.body as { alertas_abiertas: string[] }).alertas_abiertas.length).toBe(1);
    expect(existencias('6')).toMatchObject({ umbral: 20, bajo_minimo: true });
    almacen.handle('PUT', '/almacen/umbrales/6', q(), { stock_minimo: null }, TODO, '2');
    expect(existencias('6').umbral).toBe(UMBRAL_GENERAL);
    expect(almacen.handle('PUT', '/almacen/umbrales/6', q(), { stock_minimo: -1 }, TODO, '2')!.status).toBe(422);
  });

  it('filtra existencias por texto y por alerta abierta (RF-114)', () => {
    const lista = (o: Record<string, string>) => (almacen.handle('GET', '/almacen/existencias', q(o), null, TODO, '2')!.body as { total: number }).total;
    expect(lista({})).toBe(6);
    expect(lista({ buscar: 'mochila' })).toBe(1);
    expect(lista({ con_alerta: 'true' })).toBe(2);
  });

  it('sin permiso, el servidor lo rechaza aunque la pantalla no lo enseñe (RNF-05)', () => {
    expect(mover('entrada', 1, '1', ['almacen.existencias_ver']).status).toBe(403);
    expect(almacen.handle('POST', '/almacen/alertas/1/atender', q(), null, ['almacen.existencias_ver'], '2')!.status).toBe(403);
    expect(almacen.handle('GET', '/almacen/existencias', q(), null, [], '2')!.status).toBe(403);
  });
});
