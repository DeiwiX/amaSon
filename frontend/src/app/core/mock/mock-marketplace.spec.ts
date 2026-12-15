import { MockBackend } from './mock-backend';

const CLIENTE = ['marketplace.comprar'];
const LOGISTICA = ['envios.ordenes_ver', 'envios.ordenes_gestionar'];
const q = (s = '') => new URLSearchParams(s);
type Escaparate = { datos: { id: string; disponible: boolean; existencias: number | null }[]; total: number };
type Compra = { pedido_codigo: string; orden_codigo: string; total: { centimos: number } };
type MisCompras = { datos: { pedido_codigo: string; estado_envio: string; orden_codigo: string }[] };

/** Recorrido de la Sprint Review con el simulado: escaparate → compra → Logística → comprador (RL2). */
describe('MockMarketplace', () => {
  let b: MockBackend;
  beforeEach(() => (b = new MockBackend()));
  const comprar = (lineas: { articulo_id: string; cantidad: number }[], perms = CLIENTE, usuario = '7') =>
    b.marketplace.handle('POST', '/marketplace/compras', { lineas, direccion_entrega_id: null }, perms, usuario);

  it('el escaparate es público, busca y enseña la disponibilidad', () => {
    const todo = b.handlePublic('GET', '/marketplace/escaparate')?.body as Escaparate;
    expect(todo.total).toBe(6);
    expect(todo.datos.find((a) => a.id === '4')).toMatchObject({ disponible: false, existencias: 0 });
    expect(todo.datos.find((a) => a.id === '6')).toMatchObject({ disponible: true, existencias: null });
    const buscar = b.handlePublic('GET', '/marketplace/escaparate', null, q('q=mochila'))?.body as Escaparate;
    expect(buscar.datos.map((a) => a.id)).toEqual(['4']);
    expect(b.handlePublic('GET', '/marketplace/escaparate/1')?.status).toBe(200);
    expect(b.handlePublic('GET', '/marketplace/escaparate/99')?.status).toBe(404);
  });

  it('comprar exige marketplace.comprar y unidades suficientes', () => {
    expect(comprar([{ articulo_id: '1', cantidad: 1 }], [])?.status).toBe(403);
    expect(comprar([])?.status).toBe(422);
    expect(comprar([{ articulo_id: '4', cantidad: 1 }])?.status).toBe(422);
    expect(comprar([{ articulo_id: '3', cantidad: 5 }])?.status).toBe(422);
  });

  it('la compra crea el pedido y la orden de envío con el mismo número en todo el recorrido', () => {
    const r = comprar([{ articulo_id: '1', cantidad: 2 }, { articulo_id: '6', cantidad: 1 }]);
    expect(r?.status).toBe(201);
    const c = r?.body as Compra;
    expect(c.pedido_codigo).toBe('PED-2042');
    expect(c.orden_codigo).toMatch(/^ENV-\d{4}-000004$/);
    // 2 × 39,99 + 21 % y 1 × 15,95 + 4 %
    expect(c.total.centimos).toBe(Math.round(7998 * 1.21) + Math.round(1595 * 1.04));

    // Reserva: quedan 23 auriculares.
    const art = b.handlePublic('GET', '/marketplace/escaparate/1')?.body as { existencias: number };
    expect(art.existencias).toBe(23);

    // Logística la ve en su bandeja, «recibida», y la mueve.
    const bandeja = b.envios.handle('GET', '/envios/ordenes', q('q=PED-2042'), null, LOGISTICA, 'Nerea')?.body as { datos: { id: string; estado: string }[] };
    expect(bandeja.datos).toHaveLength(1);
    expect(bandeja.datos[0].estado).toBe('recibida');
    const id = bandeja.datos[0].id;
    expect(b.envios.handle('POST', `/envios/ordenes/${id}/estado`, q(), { estado: 'entregada' }, LOGISTICA, 'Nerea')?.status).toBe(409);
    expect(b.envios.handle('POST', `/envios/ordenes/${id}/estado`, q(), { estado: 'incidencia', nota: '' }, LOGISTICA, 'Nerea')?.status).toBe(422);
    expect(b.envios.handle('POST', `/envios/ordenes/${id}/estado`, q(), { estado: 'en_preparacion', nota: null }, LOGISTICA, 'Nerea')?.status).toBe(200);

    // El comprador lo ve en «Mis compras» y en el seguimiento público.
    const mias = b.marketplace.handle('GET', '/marketplace/mis-compras', null, CLIENTE, '7')?.body as MisCompras;
    expect(mias.datos[0]).toMatchObject({ pedido_codigo: 'PED-2042', estado_envio: 'en_preparacion', orden_codigo: c.orden_codigo });
    const seg = b.handlePublic('GET', '/envios/seguimiento/ped-2042')?.body as { estado: string; eventos: object[] };
    expect(seg.estado).toBe('en_preparacion');
    expect(seg.eventos.every((e) => !('nota' in e))).toBe(true);

    // Y el pedido comercial es distinto de la orden (RN-22), con canal «marketplace».
    const ped = b.pedidos.handle('GET', '/pedidos/mis-pedidos', q(), null, ['pedidos.mis_pedidos_ver'], '7')?.body as { datos: { codigo: string; canal: string }[] };
    expect(ped.datos.find((p) => p.codigo === 'PED-2042')?.canal).toBe('marketplace');
  });

  it('otro cliente no ve las compras ajenas', () => {
    comprar([{ articulo_id: '5', cantidad: 1 }]);
    const ajenas = b.marketplace.handle('GET', '/marketplace/mis-compras', null, CLIENTE, '99')?.body as MisCompras;
    expect(ajenas.datos).toHaveLength(0);
  });

  it('el seguimiento público limita las consultas (429)', () => {
    for (let i = 0; i < 60; i++) b.envios.seguimiento('PED-2041', 1000);
    expect(b.envios.seguimiento('PED-2041', 1000).status).toBe(429);
    expect(b.envios.seguimiento('PED-2041', 70_000).status).toBe(200);
    expect(b.envios.seguimiento('no-vale', 70_000).status).toBe(404);
  });
});
