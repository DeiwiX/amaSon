import { MockBackend } from './mock-backend';
import { diasDeTransporte } from './mock-envios';

const CLIENTE = ['envios.mis_envios_contratar'];
const LOGISTICA = ['envios.ordenes_ver', 'envios.ordenes_gestionar'];
const q = (s = '') => new URLSearchParams(s);
type Ficha = { id: string; codigo: string; tipo: string; pedido_id: string | null; estado: string; pagado: boolean; precio: { centimos: number }; recogidas: object[] };

const DESTINO = { destinatario: 'Marta Ficticia Ruiz', linea1: 'Calle Demo 4', codigo_postal: '29005', localidad: 'Málaga', provincia: 'Málaga' };

/** Envíos directos de particulares y empresas con el simulado (RF-145, PI-124). */
describe('MockEnvios · envíos directos', () => {
  let b: MockBackend;
  beforeEach(() => (b = new MockBackend()));
  const env = (method: string, route: string, body: unknown = null, perms = CLIENTE, usuarioId = '7') =>
    b.envios.handle(method, route, q(), body, perms, 'Laura Prueba Gómez', usuarioId);

  it('tipos de paquete y cotización son públicos y usan el tramo del peso', () => {
    const tipos = b.handlePublic('GET', '/envios/tipos-paquete')?.body as { codigo: string }[];
    expect(tipos.map((t) => t.codigo)).toEqual(['CARTA', 'PAQ_PEQ', 'PAQ_MED', 'PAQ_GRA']);
    const cot = (peso: number, cp = '29005') => b.handlePublic('POST', '/envios/cotizacion',
      { tipo_paquete: 'PAQ_MED', peso_g: peso, codigo_postal_origen: '41010', codigo_postal_destino: cp });
    expect((cot(5000)?.body as { precio: { centimos: number } }).precio.centimos).toBe(895);
    expect((cot(5001)?.body as { precio: { centimos: number }; dias_laborables: number })).toMatchObject({ precio: { centimos: 1195 }, dias_laborables: 3 });
    expect(cot(10001)?.status).toBe(422);
    expect(diasDeTransporte('41010', '41005')).toBe(2);
    expect(diasDeTransporte('41010', '75001', 'FR')).toBe(5);
  });

  it('las medidas tienen que caber en el tipo, aunque sea girado, y quedan en la ficha', () => {
    const contratar = (largo_mm: number, ancho_mm: number, alto_mm: number | null) =>
      env('POST', '/envios/directos', { tipo_paquete: 'PAQ_PEQ', peso_g: 800, largo_mm, ancho_mm, alto_mm, destino: DESTINO });
    expect(contratar(401, 300, 150)?.status).toBe(422);
    expect(contratar(400, 300, null)?.status).toBe(422);
    const r = contratar(150, 400, 300);
    expect(r?.status).toBe(201);
    expect(r?.body).toMatchObject({ largo_mm: 150, ancho_mm: 400, alto_mm: 300 });
  });

  it('contratar, pagar y verlo en la bandeja de Logística sin pedido', () => {
    expect(env('POST', '/envios/directos', { tipo_paquete: 'PAQ_PEQ', peso_g: 800, destino: DESTINO }, [])?.status).toBe(403);
    const r = env('POST', '/envios/directos', { tipo_paquete: 'PAQ_PEQ', peso_g: 800, destino: DESTINO });
    expect(r?.status).toBe(201);
    const f = r?.body as Ficha;
    expect(f).toMatchObject({ tipo: 'directo', pedido_id: null, estado: 'recibida', pagado: false, precio: { centimos: 595 } });
    expect(f.recogidas.length).toBe(1);
    // Otro cliente no lo ve.
    expect(env('GET', `/envios/directos/${f.id}`, null, CLIENTE, '99')?.status).toBe(404);
    expect((env('GET', '/envios/directos')?.body as { total: number }).total).toBe(1);
    expect((env('POST', `/envios/directos/${f.id}/pago`)?.body as Ficha).pagado).toBe(true);
    expect(env('POST', `/envios/directos/${f.id}/pago`)?.status).toBe(409);
    const bandeja = b.envios.handle('GET', '/envios/ordenes', q('tipo=directo'), null, LOGISTICA, 'Nerea')?.body as { datos: { codigo: string }[] };
    expect(bandeja.datos.map((o) => o.codigo)).toEqual([f.codigo]);
    // Se sigue con el número de la orden, sin cuenta.
    expect((b.handlePublic('GET', `/envios/seguimiento/${f.codigo}`)?.body as { estado: string }).estado).toBe('recibida');
  });

  it('solo se cancela antes de la recogida', () => {
    const f = env('POST', '/envios/directos', { tipo_paquete: 'CARTA', peso_g: 100, destino: DESTINO })?.body as Ficha;
    b.envios.handle('POST', `/envios/ordenes/${f.id}/estado`, q(), { estado: 'recogida_pendiente' }, LOGISTICA, 'Nerea');
    b.envios.handle('POST', `/envios/ordenes/${f.id}/estado`, q(), { estado: 'recogida' }, LOGISTICA, 'Nerea');
    expect(env('POST', `/envios/directos/${f.id}/cancelacion`, { motivo: 'Ya no' })?.status).toBe(409);
    const g = env('POST', '/envios/directos', { tipo_paquete: 'CARTA', peso_g: 100, destino: DESTINO })?.body as Ficha;
    expect((env('POST', `/envios/directos/${g.id}/cancelacion`, { motivo: 'Ya no' })?.body as Ficha).estado).toBe('cancelada');
  });

  it('Logística emite y revoca claves de la API (RF-147)', () => {
    const ADMIN = ['envios.credenciales_api_gestionar'];
    const api = (method: string, route: string, body: unknown = null, perms = ADMIN) => b.envios.handle(method, route, q(), body, perms, 'Admin', '2');
    expect(api('POST', '/envios/credenciales-api', { cliente_id: '1', nombre: 'ERP' }, [])?.status).toBe(403);
    const k = api('POST', '/envios/credenciales-api', { cliente_id: '1', nombre: 'ERP' })?.body as { id: string; clave: string; prefijo: string };
    expect(k.clave.slice(0, 8)).toBe(k.prefijo);
    const lista = api('GET', '/envios/credenciales-api')?.body as object[];
    expect(lista.length).toBe(1);
    expect('clave' in lista[0]).toBe(false);
    expect((api('POST', `/envios/credenciales-api/${k.id}/revocacion`)?.body as { estado: string }).estado).toBe('revocada');
    expect(api('POST', `/envios/credenciales-api/${k.id}/revocacion`)?.status).toBe(409);
  });
});
