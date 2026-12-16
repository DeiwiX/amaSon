import { MockBackend } from './mock-backend';

const CLIENTE = ['envios.mis_envios_ver', 'envios.mis_envios_contratar'];
const LOGISTICA = ['envios.envios_ver', 'envios.envios_modificar'];
const q = (s = '') => new URLSearchParams(s);
type Ficha = { id: string; codigo_seguimiento: string; estado: string; pagado: boolean; precio: { centimos: number }; pasos: unknown[] };

/** Envíos de particulares con el simulado: cotizar → contratar → pagar → Logística → seguimiento (HU-87). */
describe('MockParticulares', () => {
  let b: MockBackend;
  beforeEach(() => (b = new MockBackend()));
  const peticion = {
    tipo_paquete: 'PAQ_PEQ', peso_g: 1500,
    destinatario: { nombre: 'Luis Destino' },
    destino: { linea1: 'Calle Falsa 1', codigo_postal: '28001', localidad: 'Madrid', provincia: 'Madrid' },
  };

  it('tipos y cotización son públicos y validan el peso', () => {
    expect((b.handlePublic('GET', '/envios/tipos-paquete')?.body as unknown[]).length).toBe(4);
    const c = b.handlePublic('POST', '/envios/cotizacion', { tipo_paquete: 'PAQ_PEQ', peso_g: 1500, codigo_postal_origen: '41010', codigo_postal_destino: '41003' });
    expect(c?.status).toBe(200);
    expect(c?.body).toMatchObject({ precio: { centimos: 595 }, dias_laborables: 1 });
    expect(b.handlePublic('POST', '/envios/cotizacion', { tipo_paquete: 'CARTA', peso_g: 900, codigo_postal_origen: '41010', codigo_postal_destino: '28001' })?.status).toBe(422);
  });

  it('contrata, paga una vez, Logística lo entrega y se sigue por código', () => {
    expect(b.particulares.handle('POST', '/envios/mis-envios', q(), peticion, [], '7', 'Cliente')?.status).toBe(403);
    const r = b.particulares.handle('POST', '/envios/mis-envios', q(), peticion, CLIENTE, '7', 'Cliente');
    expect(r?.status).toBe(201);
    const f = r?.body as Ficha;
    expect(f).toMatchObject({ estado: 'solicitado', pagado: false, precio: { centimos: 595 } });
    expect(b.particulares.handle('POST', `/envios/mis-envios/${f.id}/pago`, q(), null, CLIENTE, '7', 'Cliente')?.status).toBe(200);
    expect(b.particulares.handle('POST', `/envios/mis-envios/${f.id}/pago`, q(), null, CLIENTE, '7', 'Cliente')?.status).toBe(409);
    const estado = (e: string, nota: string | null = null) =>
      b.particulares.handle('POST', `/envios/envios/${f.id}/estado`, q(), { estado: e, nota }, LOGISTICA, '3', 'Nerea')?.status;
    expect(estado('entregado')).toBe(409);
    expect(estado('incidencia')).toBe(422);
    for (const e of ['recogido', 'en_almacen', 'en_reparto', 'entregado']) expect(estado(e)).toBe(200);
    const s = b.handlePublic('GET', `/envios/seguimiento-envio/${f.codigo_seguimiento}`)?.body as { estado: string; pasos: unknown[] };
    expect(s.estado).toBe('entregado');
    expect(s.pasos.length).toBe(5);
  });
});
