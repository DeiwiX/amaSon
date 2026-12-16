import { MockFacturacion } from './mock-facturacion';
import { MockPedidos } from './mock-pedidos';
import { MockTerceros } from './mock-terceros';

const CONTA = ['facturacion.facturas_ver', 'facturacion.facturas_rectificar', 'facturacion.pagos_ver', 'facturacion.pagos_registrar', 'facturacion.albaranes_ver'];
const CLIENTE = ['facturacion.mis_facturas_ver', 'facturacion.mis_pagos_realizar'];
const q = (s = '') => new URLSearchParams(s);
type Pagina = { datos: { id: string; codigo: string; estado_pago: string; cliente_id: string }[]; total: number };

/** Facturación simulada con el contrato del backend (PI-66, PI-102, PI-104). */
describe('MockFacturacion', () => {
  let m: MockFacturacion;
  beforeEach(() => {
    const terceros = new MockTerceros();
    m = new MockFacturacion(new MockPedidos(terceros), terceros);
  });

  it('los pedidos ya salidos tienen su factura pagada y su albarán ligado', () => {
    const f = m.handle('GET', '/facturacion/facturas', q(), null, CONTA, '2')?.body as Pagina;
    expect(f.total).toBeGreaterThan(0);
    expect(f.datos.every((x) => x.estado_pago === 'pagada' && /^A\d{4}-\d{6}$/.test(x.codigo))).toBe(true);
    const a = m.handle('GET', '/facturacion/albaranes', q(), null, CONTA, '2')?.body as { datos: { factura_id: string | null }[] };
    expect(a.datos.every((x) => x.factura_id)).toBe(true);
  });

  it('cobrar un pedido emite su factura una sola vez; sin permiso, 403', () => {
    expect(m.handle('POST', '/facturacion/pedidos/3/cobro', q(), { modalidad: 'tarjeta' }, CLIENTE, '7')?.status).toBe(403);
    expect(m.handle('POST', '/facturacion/pedidos/3/cobro', q(), { modalidad: 'trueque' }, CONTA, '2')?.status).toBe(422);
    const r = m.handle('POST', '/facturacion/pedidos/3/cobro', q(), { modalidad: 'tarjeta' }, CONTA, '2');
    expect(r?.status).toBe(201);
    expect(m.handle('POST', '/facturacion/pedidos/3/cobro', q(), { modalidad: 'tarjeta' }, CONTA, '2')?.status).toBe(409);
    expect(m.handle('POST', '/facturacion/pedidos/7/cobro', q(), { modalidad: 'tarjeta' }, CONTA, '2')?.status).toBe(409);
  });

  it('la rectificativa va en la serie R, en negativo, y no se repite', () => {
    const id = (m.handle('GET', '/facturacion/facturas', q(), null, CONTA, '2')?.body as Pagina).datos[0].id;
    const ruta = `/facturacion/facturas/${id}/rectificar`;
    expect(m.handle('POST', ruta, q(), { motivo: ' ' }, CONTA, '2')?.status).toBe(422);
    const r = m.handle('POST', ruta, q(), { motivo: 'Devuelto' }, CONTA, '2')?.body as { codigo: string; total: { centimos: number } };
    expect(r.codigo).toMatch(/^R\d{4}-000001$/);
    expect(r.total.centimos).toBeLessThan(0);
    expect(m.handle('POST', ruta, q(), { motivo: 'Otra' }, CONTA, '2')?.status).toBe(409);
  });

  it('el cliente solo ve sus facturas y no las de otros', () => {
    const mias = m.handle('GET', '/facturacion/mis-facturas', q(), null, CLIENTE, '7')?.body as Pagina;
    expect(mias.total).toBeGreaterThan(0);
    expect(new Set(mias.datos.map((f) => f.cliente_id))).toEqual(new Set(['1']));
    const todas = (m.handle('GET', '/facturacion/facturas', q(), null, CONTA, '2')?.body as Pagina).datos;
    const ajena = todas.find((f) => f.cliente_id !== '1')!;
    expect(m.handle('GET', `/facturacion/mis-facturas/${ajena.id}`, q(), null, CLIENTE, '7')?.status).toBe(404);
    expect(m.handle('GET', '/facturacion/facturas', q(), null, CLIENTE, '7')?.status).toBe(403);
  });
});
