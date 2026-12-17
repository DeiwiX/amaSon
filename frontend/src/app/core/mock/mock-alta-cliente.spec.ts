import { MockBackend } from './mock-backend';

const RESOLVER = ['terceros.solicitudes_ver', 'terceros.solicitudes_resolver'];
const q = () => new URLSearchParams();
const peticion = (email = 'lucia@ejemplo.test', documento = '12345678Z') => ({
  tipo: 'particular', nombre: 'Lucía', apellidos: 'Prueba Alta', documento_fiscal: documento, email, telefono: '600000000',
  direccion: { linea1: 'Calle del Alta 7', codigo_postal: '29001', localidad: 'Málaga', provincia: 'Málaga' },
  contrasena: 'mi-clave-de-cliente', comentario: 'Quiero comprar.',
});

/** Solicitud de alta como cliente en el simulado (PI-68, 17 dic 2026): no hay autorregistro. */
describe('Alta de clientes por solicitud (simulado)', () => {
  let b: MockBackend;
  beforeEach(() => (b = new MockBackend()));

  it('pedir el alta no crea la cuenta y la contraseña no sale en la solicitud', () => {
    const r = b.terceros.solicitarAlta(peticion());
    expect(r.status).toBe(201);
    const id = (r.body as { id: string }).id;
    expect(b.ident.existeCuenta('lucia@ejemplo.test')).toBe(false);
    const s = b.terceros.handle('GET', `/terceros/solicitudes/${id}`, q(), null, RESOLVER)?.body as Record<string, unknown>;
    expect(s['origen']).toBe('alta');
    expect(s['alta_cliente']).toMatchObject({ tipo_cliente: 'particular', apellidos: 'Prueba Alta', documento_fiscal: '12345678Z' });
    expect(JSON.stringify(s)).not.toContain('mi-clave-de-cliente');
  });

  it('valida los datos y no admite duplicados', () => {
    expect(b.terceros.solicitarAlta({ ...peticion(), contrasena: 'corta' }).status).toBe(422);
    expect(b.terceros.solicitarAlta({ ...peticion(), apellidos: null }).status).toBe(422);
    expect(b.terceros.solicitarAlta(peticion()).status).toBe(201);
    expect(b.terceros.solicitarAlta(peticion('lucia@ejemplo.test', '00000000T')).status).toBe(409);
    // Ya hay una cuenta con ese correo.
    expect(b.terceros.solicitarAlta(peticion('irene.vidal@amason.es', '00000000T')).status).toBe(409);
  });

  it('aceptarla crea la ficha y la cuenta CLIENTE vinculadas, con la contraseña elegida', () => {
    const id = (b.terceros.solicitarAlta(peticion()).body as { id: string }).id;
    expect(b.terceros.handle('POST', `/terceros/solicitudes/${id}/aprobar`, q(), { tipo: 'cliente' }, RESOLVER)?.status).toBe(409);
    expect(b.terceros.handle('POST', `/terceros/solicitudes/${id}/aprobar-alta`, q(), {}, [])?.status).toBe(403);
    const r = b.terceros.handle('POST', `/terceros/solicitudes/${id}/aprobar-alta`, q(), { motivo: 'Comprobado' }, RESOLVER);
    expect(r?.status).toBe(200);
    const alta = r?.body as { ficha_id: string; codigo: string; usuario_id: string };
    expect(alta.codigo).toMatch(/^CLI-/);
    const cuenta = b.ident.usuarios.find((u) => u.id === alta.usuario_id);
    expect(cuenta).toMatchObject({ email: 'lucia@ejemplo.test', type: 'cliente', mustChangePassword: false });
    expect(cuenta?.roles).toEqual([{ rol: 'CLIENTE', departamento: null }]);
    expect(b.ident.passwords.get(alta.usuario_id)).toBe('mi-clave-de-cliente');
    expect(b.terceros.clientes.find((c) => c.id === alta.ficha_id)?.usuarioId).toBe(alta.usuario_id);
    expect(b.terceros.handle('POST', `/terceros/solicitudes/${id}/aprobar-alta`, q(), {}, RESOLVER)?.status).toBe(409);
  });
});
