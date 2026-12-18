import { MockCompras } from './mock-compras';
import { MockPedidos } from './mock-pedidos';
import { MockTerceros } from './mock-terceros';

const COMP = ['compras.pedidos_ver', 'compras.pedidos_crear', 'compras.pedidos_modificar', 'compras.pedidos_dar_baja', 'compras.pedidos_eliminar'];
const CONT = ['compras.facturas_ver', 'compras.facturas_gestionar', 'compras.pagos_ver', 'compras.pagos_registrar'];
const q = (s = '') => new URLSearchParams(s);
type Pagina = { datos: { id: string; estado: string }[]; total: number };

/** Compras simuladas con el contrato del módulo `compras` (HU-49). */
describe('MockCompras', () => {
  let m: MockCompras;
  beforeEach(() => {
    const terceros = new MockTerceros();
    m = new MockCompras(terceros, new MockPedidos(terceros));
  });

  it('lista los pedidos de compra y pide permiso', () => {
    const p = m.handle('GET', '/compras/pedidos', q(), null, COMP, '2')?.body as Pagina;
    expect(p.total).toBe(4);
    expect(m.handle('GET', '/compras/pedidos', q(), null, [], '2')?.status).toBe(403);
    expect(m.handle('GET', '/pedidos/pedidos', q(), null, COMP, '2')).toBeNull();
  });

  it('crea un borrador, lo envía y no deja recibir más de lo pedido', () => {
    const r = m.handle('POST', '/compras/pedidos', q(), { proveedor_id: '1', almacen_destino_id: '1', lineas: [{ articulo_id: '1', cantidad: 5 }] }, COMP, '2');
    expect(r?.status).toBe(201);
    const id = (r?.body as { id: string }).id;
    expect(m.handle('POST', `/compras/pedidos/${id}/recepciones`, q(), { albaran_proveedor: 'A1', lineas: [{ linea: 1, cantidad: 1 }] }, COMP, '2')?.status).toBe(409);
    expect(m.handle('POST', `/compras/pedidos/${id}/enviar`, q(), null, COMP, '2')?.status).toBe(204);
    expect(m.handle('POST', `/compras/pedidos/${id}/recepciones`, q(), { albaran_proveedor: 'A1', lineas: [{ linea: 1, cantidad: 6 }] }, COMP, '2')?.status).toBe(409);
    expect(m.handle('POST', `/compras/pedidos/${id}/recepciones`, q(), { albaran_proveedor: 'A1', lineas: [{ linea: 1, cantidad: 5 }] }, COMP, '2')?.status).toBe(201);
    const f = m.handle('GET', `/compras/pedidos/${id}`, q(), null, COMP, '2')?.body as { estado: string };
    expect(f.estado).toBe('recibido');
  });

  it('una factura cuyo desglose no cuadra se rechaza y un pago no supera lo pendiente', () => {
    const mal = m.handle('POST', '/compras/facturas', q(), {
      proveedor_id: '1', numero_proveedor: 'X-1', fecha: '2026-12-01', total: { centimos: 12_100, moneda: 'EUR' },
      impuestos: [{ porcentaje: 21, base_cent: 10_000, cuota_cent: 2_000 }],
    }, CONT, '2');
    expect(mal?.status).toBe(422);
    const ok = m.handle('POST', '/compras/facturas', q(), {
      proveedor_id: '1', numero_proveedor: 'X-1', fecha: '2026-12-01', total: { centimos: 12_100, moneda: 'EUR' },
      impuestos: [{ porcentaje: 21, base_cent: 10_000, cuota_cent: 2_100 }],
    }, CONT, '2');
    expect(ok?.status).toBe(201);
    const id = (ok?.body as { id: string }).id;
    const pago = (c: number) => m.handle('POST', `/compras/facturas/${id}/pagos`, q(), { importe: { centimos: c, moneda: 'EUR' }, metodo: 'transferencia' }, CONT, '2');
    expect(pago(20_000)?.status).toBe(409);
    expect(pago(12_100)?.status).toBe(201);
    const f = m.handle('GET', `/compras/facturas/${id}`, q(), null, CONT, '2')?.body as { estado_pago: string };
    expect(f.estado_pago).toBe('pagada');
  });

  it('el IVA soportado suma por tipo en el trimestre', () => {
    const r = m.handle('GET', '/compras/iva', q('anio=2026&trimestre=4'), null, CONT, '2');
    expect(r?.status).toBe(200);
    expect(m.handle('GET', '/compras/iva', q('anio=2026&trimestre=5'), null, CONT, '2')?.status).toBe(422);
  });
});
