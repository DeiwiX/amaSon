import { MockPedidos } from './mock-pedidos';

const GESTION = ['pedidos.pedidos_ver', 'pedidos.pedidos_crear', 'pedidos.pedidos_modificar', 'pedidos.pedidos_dar_baja'];
const CLIENTE = ['pedidos.mis_pedidos_ver'];
const q = (s = '') => new URLSearchParams(s);
type Page = { datos: { codigo: string; cliente_id: string; estado: string; momento: string }[]; total: number };

/** Pedidos simulados con el contrato del backend: gestión (HU-09, HU-12) y cliente (HU-10, HU-11). */
describe('MockPedidos', () => {
  let m: MockPedidos;
  beforeEach(() => (m = new MockPedidos()));
  const list = (s: string, perms = GESTION) => m.handle('GET', '/pedidos/pedidos', q(s), null, perms, '2');

  it('gestión busca por número o cliente y filtra por estado y fechas, más recientes primero', () => {
    expect((list('buscar=2038')?.body as Page).datos.map((p) => p.codigo)).toEqual(['PED-2038']);
    expect((list('buscar=taller')?.body as Page).total).toBe(2);
    const recibidos = (list('estado=recibido')?.body as Page).datos;
    expect(recibidos.every((p) => p.estado === 'recibido')).toBe(true);
    const dic = (list('desde=2026-12-01&hasta=2026-12-31')?.body as Page).datos;
    expect(dic.every((p) => p.momento >= '2026-12-01')).toBe(true);
    expect(dic.map((p) => p.momento)).toEqual([...dic.map((p) => p.momento)].sort().reverse());
  });

  it('rechaza un rango de fechas al revés y a quien no tiene permiso', () => {
    expect(list('desde=2026-12-10&hasta=2026-12-01')?.status).toBe(422);
    expect(list('', CLIENTE)?.status).toBe(403);
  });

  it('el cliente solo ve sus pedidos', () => {
    const mios = m.handle('GET', '/pedidos/mis-pedidos', q(), null, CLIENTE, '7')?.body as Page;
    expect(mios.total).toBeGreaterThan(0);
    expect(mios.datos.every((p) => p.cliente_id === '1')).toBe(true);
    // Un pedido de otro cliente no existe para él.
    expect(m.handle('GET', '/pedidos/mis-pedidos/2', q(), null, CLIENTE, '7')?.status).toBe(404);
  });

  it('registra un pedido con sus totales y valida las líneas', () => {
    expect(m.handle('POST', '/pedidos/pedidos', q(), { cliente_id: '1', canal: 'telefono', lineas: [] }, GESTION, '2')?.status).toBe(422);
    const r = m.handle('POST', '/pedidos/pedidos', q(), { cliente_id: '2', canal: 'telefono', lineas: [{ articulo_id: '1', cantidad: 2, descuento_pct: 10 }] }, GESTION, '2');
    expect(r?.status).toBe(201);
    const { id } = r?.body as { id: string };
    const p = m.handle('GET', `/pedidos/pedidos/${id}`, q(), null, GESTION, '2')?.body as { estado: string; importes: { base: { centimos: number }; total: { centimos: number } } };
    expect(p.estado).toBe('en_preparacion');
    expect(p.importes.base.centimos).toBe(Math.round(3999 * 2 * 0.9));
    expect(p.importes.total.centimos).toBe(p.importes.base.centimos + Math.round(p.importes.base.centimos * 0.21));
  });

  it('avanza de estado en orden y cancela con motivo', () => {
    expect(m.handle('POST', '/pedidos/pedidos/3/estado', q(), { estado: 'recibido' }, GESTION, '2')?.status).toBe(409);
    expect(m.handle('POST', '/pedidos/pedidos/3/estado', q(), { estado: 'preparado' }, GESTION, '2')?.status).toBe(204);
    expect(m.handle('POST', '/pedidos/pedidos/3/cancelar', q(), null, GESTION, '2')?.status).toBe(422);
    expect(m.handle('POST', '/pedidos/pedidos/3/cancelar', q('motivo=Lo pide el cliente'), null, GESTION, '2')?.status).toBe(204);
    expect((m.handle('GET', '/pedidos/pedidos/3', q(), null, GESTION, '2')?.body as { estado: string }).estado).toBe('cancelado');
  });
});
