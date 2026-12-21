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

    // Logística la ve en su bandeja, «recibida», y la mueve. La guía la tiene el vendedor, así que la
    // orden entera sale «desde el vendedor» y empieza por la recogida (PI-120).
    const bandeja = b.envios.handle('GET', '/envios/ordenes', q('q=PED-2042'), null, LOGISTICA, 'Nerea')?.body as { datos: { id: string; estado: string }[] };
    expect(bandeja.datos).toHaveLength(1);
    expect(bandeja.datos[0].estado).toBe('recibida');
    const id = bandeja.datos[0].id;
    expect(b.envios.handle('POST', `/envios/ordenes/${id}/estado`, q(), { estado: 'entregada' }, LOGISTICA, 'Nerea')?.status).toBe(409);
    expect(b.envios.handle('POST', `/envios/ordenes/${id}/estado`, q(), { estado: 'incidencia', nota: '' }, LOGISTICA, 'Nerea')?.status).toBe(422);
    expect(b.envios.handle('POST', `/envios/ordenes/${id}/estado`, q(), { estado: 'en_preparacion', nota: null }, LOGISTICA, 'Nerea')?.status).toBe(409);
    const ficha = b.envios.handle('GET', `/envios/ordenes/${id}`, q(), null, LOGISTICA, 'Nerea')?.body as { recorrido: string; siguientes: string[]; recogidas: { unidades: number }[] };
    expect(ficha.recorrido).toBe('desde_vendedor');
    expect(ficha.siguientes[0]).toBe('recogida_pendiente');
    expect(ficha.recogidas).toEqual([expect.objectContaining({ unidades: 1 })]);
    expect(b.envios.handle('POST', `/envios/ordenes/${id}/estado`, q(), { estado: 'recogida_pendiente', nota: null }, LOGISTICA, 'Nerea')?.status).toBe(200);

    // El comprador lo ve en «Mis compras» y en el seguimiento público.
    const mias = b.marketplace.handle('GET', '/marketplace/mis-compras', null, CLIENTE, '7')?.body as MisCompras;
    expect(mias.datos[0]).toMatchObject({ pedido_codigo: 'PED-2042', estado_envio: 'recogida_pendiente', orden_codigo: c.orden_codigo });
    const seg = b.handlePublic('GET', '/envios/seguimiento/ped-2042')?.body as { estado: string; eventos: object[] };
    expect(seg.estado).toBe('recogida_pendiente');
    expect(seg.eventos.every((e) => !('nota' in e))).toBe(true);

    // Y el pedido comercial es distinto de la orden (RN-22), con canal «marketplace».
    const ped = b.pedidos.handle('GET', '/pedidos/mis-pedidos', q(), null, ['pedidos.mis_pedidos_ver'], '7')?.body as { datos: { codigo: string; canal: string }[] };
    expect(ped.datos.find((p) => p.codigo === 'PED-2042')?.canal).toBe('marketplace');
  });

  it('devuelve una compra entregada dentro del plazo, una sola vez (RF-73, PI-112)', () => {
    const c = comprar([{ articulo_id: '5', cantidad: 1 }])?.body as Compra & { pedido_id: string };
    const devolver = () => b.marketplace.handle('POST', `/marketplace/compras/${c.pedido_id}/devolucion`, { motivo: 'No me sirve' }, CLIENTE, '7');
    expect(devolver()?.status).toBe(409);
    const id = (b.envios.handle('GET', '/envios/ordenes', q(`q=${c.pedido_codigo}`), null, LOGISTICA, 'Nerea')?.body as { datos: { id: string }[] }).datos[0].id;
    for (const estado of ['en_preparacion', 'en_transito', 'en_reparto', 'entregada']) {
      expect(b.envios.handle('POST', `/envios/ordenes/${id}/estado`, q(), { estado }, LOGISTICA, 'Nerea')?.status).toBe(200);
    }
    const antes = (b.marketplace.handle('GET', '/marketplace/mis-compras', null, CLIENTE, '7')?.body as MisCompras).datos[0] as Record<string, unknown>;
    expect(antes['puede_devolver']).toBe(true);
    const r = devolver();
    expect(r?.status).toBe(201);
    expect(r?.body).toMatchObject({ pago_vuelta: 'simulado', devolucion_codigo: expect.stringMatching(/^DEV-/) });
    expect(devolver()?.status).toBe(409);
    const despues = (b.marketplace.handle('GET', '/marketplace/mis-compras', null, CLIENTE, '7')?.body as MisCompras).datos[0] as Record<string, unknown>;
    expect(despues).toMatchObject({ estado_devolucion: 'recibida', puede_devolver: false });
    const dev = b.envios.handle('GET', '/envios/ordenes', q('tipo=devolucion'), null, LOGISTICA, 'Nerea')?.body as { datos: { recorrido: string; motivo: string }[] };
    expect(dev.datos).toEqual([expect.objectContaining({ recorrido: 'devolucion', motivo: 'No me sirve' })]);
    // El seguimiento público sigue enseñando la entrega.
    expect((b.handlePublic('GET', `/envios/seguimiento/${c.pedido_codigo}`)?.body as { estado: string }).estado).toBe('entregada');
  });

  it('cada artículo tiene foto; se cambia y se quita con catalogo.articulos_modificar (RF-142)', () => {
    const MODIFICAR = ['catalogo.articulos_ver', 'catalogo.articulos_modificar'];
    const foto = () => (b.handlePublic('GET', '/marketplace/escaparate/3')?.body as { imagen: string | null }).imagen;
    expect((b.handlePublic('GET', '/marketplace/escaparate')?.body as { datos: { imagen: string }[] }).datos
      .every((a) => a.imagen.startsWith('data:image/svg+xml'))).toBe(true);
    const fichero = new Blob(['<svg xmlns="http://www.w3.org/2000/svg"/>'], { type: 'image/svg+xml' });
    expect(b.pedidos.handle('PUT', '/catalogo/articulos/3/imagen', q(), fichero, ['catalogo.articulos_ver'], '1')?.status).toBe(403);
    expect(b.pedidos.handle('PUT', '/catalogo/articulos/3/imagen', q(), fichero, MODIFICAR, '1')?.status).toBe(200);
    expect(foto()).toMatch(/^blob:/);
    expect(b.pedidos.handle('DELETE', '/catalogo/articulos/3/imagen', q(), null, MODIFICAR, '1')?.status).toBe(204);
    expect(foto()).toBeNull();
    expect(b.pedidos.handle('DELETE', '/catalogo/articulos/3/imagen', q(), null, MODIFICAR, '1')?.status).toBe(404);
  });

  it('un artículo marcado «del vendedor» en el catálogo sale con recogida (HU-21, PI-120)', () => {
    const MODIFICAR = ['catalogo.articulos_ver', 'catalogo.articulos_modificar'];
    expect(b.pedidos.handle('PATCH', '/catalogo/articulos/5', q(), { origen_stock: 'vendedor' }, ['catalogo.articulos_ver'], '1')?.status).toBe(403);
    expect(b.pedidos.handle('PATCH', '/catalogo/articulos/5', q(), { origen_stock: 'otro' }, MODIFICAR, '1')?.status).toBe(422);
    expect(b.pedidos.handle('PATCH', '/catalogo/articulos/5', q(), { origen_stock: 'vendedor' }, MODIFICAR, '1')?.status).toBe(200);
    expect((b.handlePublic('GET', '/marketplace/escaparate/5')?.body as { origen_stock: string }).origen_stock).toBe('vendedor');
    const c = comprar([{ articulo_id: '5', cantidad: 2 }])?.body as Compra;
    const orden = (b.envios.handle('GET', '/envios/ordenes', q(`q=${c.pedido_codigo}`), null, LOGISTICA, 'Nerea')?.body as { datos: { origen: string; recorrido: string }[] }).datos[0];
    expect(orden).toMatchObject({ origen: 'vendedor', recorrido: 'desde_vendedor' });
  });

  it('se puede recoger en un punto: el reparto lo deja allí y el comercio lo entrega (RF-63, RF-64)', () => {
    const conPunto = (punto: string) =>
      b.marketplace.handle('POST', '/marketplace/compras', { lineas: [{ articulo_id: '1', cantidad: 1 }], direccion_entrega_id: null, punto_recogida: punto }, CLIENTE, '7');
    expect(conPunto('PUN-999999')?.status).toBe(422);
    // Librería Centro está desactivada: no admite envíos.
    expect(conPunto('PUN-000003')?.status).toBe(409);
    const r = conPunto('PUN-000001');
    expect(r?.status).toBe(201);
    const c = r?.body as Compra;
    const seg = () => b.handlePublic('GET', `/envios/seguimiento/${c.pedido_codigo}`)?.body as {
      estado: string; pasos: string[]; punto_recogida: { codigo: string; nombre_comercio: string } | null; recoger_antes_de: string | null };
    expect(seg().punto_recogida?.codigo).toBe('PUN-000001');
    expect(seg().pasos).toContain('en_punto');
    // Logística la lleva al reparto; el comercio la marca como llegada y la entrega con DNI y firma.
    const orden = (b.envios.handle('GET', '/envios/ordenes', q(`q=${c.orden_codigo}`), null, LOGISTICA, 'Nerea')?.body as { datos: { id: string }[] }).datos[0];
    for (const estado of ['en_preparacion', 'en_transito', 'en_reparto']) {
      expect(b.envios.handle('POST', `/envios/ordenes/${orden.id}/estado`, q(), { estado }, LOGISTICA, 'Nerea')?.status).toBe(200);
    }
    const comercio = { id: '8', permissions: ['puntos.mi_punto_gestionar'] };
    const mi = (ruta: string, body: unknown = null) => b.puntos.handle(ruta.endsWith('paquetes') ? 'GET' : 'POST', `/envios/mi-punto/paquetes${ruta}`, q(), body, comercio);
    expect(mi(`/${c.orden_codigo}/llegada`)?.status).toBe(200);
    expect(seg().estado).toBe('en_punto');
    expect(seg().recoger_antes_de).toBeTruthy();
    expect(mi(`/${c.orden_codigo}/entrega`, { nombre: 'Laura Prueba Gómez', documento: '12345678A', firma: 'data:image/png;base64,AAAA' })?.status).toBe(422);
    expect(mi(`/${c.orden_codigo}/entrega`, { nombre: 'Laura Prueba Gómez', documento: '12345678Z', firma: 'data:image/png;base64,AAAA' })?.status).toBe(200);
    expect(seg().estado).toBe('entregada');
    // Otra cuenta sin el permiso no ve los paquetes del punto.
    expect(b.puntos.handle('GET', '/envios/mi-punto/paquetes', q(), null, { id: '7', permissions: CLIENTE })?.status).toBe(403);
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
