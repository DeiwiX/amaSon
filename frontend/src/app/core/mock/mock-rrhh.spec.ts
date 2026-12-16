import { ActorRrhh, MockRrhh, diasLaborables, errorDeTurnos, hoyMas } from './mock-rrhh';

const ADMIN: ActorRrhh = {
  id: '2', isSuperAdmin: false, roleAssignments: [{ role: 'ADMIN', department: 'ADM' }],
  permissions: ['rrhh.empleados_ver', 'rrhh.empleados_crear', 'rrhh.empleados_modificar', 'rrhh.empleados_dar_baja', 'rrhh.empleados_eliminar',
    'rrhh.horarios_ver', 'rrhh.horarios_gestionar', 'rrhh.ausencias_ver', 'rrhh.ausencias_gestionar', 'rrhh.mi_ficha_ver', 'rrhh.mis_ausencias_solicitar'],
};
const JEFE_ALM: ActorRrhh = {
  id: '3', isSuperAdmin: false, roleAssignments: [{ role: 'JEFE_DEPTO', department: 'ALM' }, { role: 'ALMACEN', department: 'ALM' }],
  permissions: ['rrhh.horarios_ver', 'rrhh.horarios_gestionar', 'rrhh.mi_ficha_ver', 'rrhh.mis_ausencias_solicitar'],
};
const REPARTIDOR: ActorRrhh = {
  id: '4', isSuperAdmin: false, roleAssignments: [{ role: 'REPARTIDOR', department: 'LOG' }],
  permissions: ['rrhh.mi_ficha_ver', 'rrhh.mis_ausencias_solicitar'],
};
const q = (s = '') => new URLSearchParams(s);
type Pag<T> = { datos: T[]; total: number };

const NUEVO = {
  nombre: 'Paula', apellidos: 'Prueba Ficticia', documento_identidad: '12345678Z', email_corporativo: 'paula.prueba@amason.es',
  telefono: '600111222', departamento: 'LOG', es_repartidor: true, permiso_conducir: 'B',
  direccion: { linea1: 'Calle Demo 1', codigo_postal: '41001', localidad: 'Sevilla', provincia: 'Sevilla' },
};

/** RR. HH. simulado con las reglas del módulo `rrhh` del servidor. [PROVISIONAL · PI-112] */
describe('MockRrhh', () => {
  let m: MockRrhh;
  beforeEach(() => (m = new MockRrhh()));

  it('administración ve toda la plantilla y busca por nombre; el repartidor no', () => {
    const todos = m.handle('GET', '/rrhh/empleados', q(), null, ADMIN)?.body as Pag<{ codigo: string; documento_identidad?: string }>;
    expect(todos.total).toBe(13);
    expect((m.handle('GET', '/rrhh/empleados', q('estado=alta'), null, ADMIN)?.body as Pag<unknown>).total).toBe(12);
    // El listado no lleva el DNI: solo la ficha.
    expect(todos.datos[0].documento_identidad).toBeUndefined();
    const sergio = m.handle('GET', '/rrhh/empleados', q('buscar=pardo'), null, ADMIN)?.body as Pag<{ codigo: string }>;
    expect(sergio.datos.map((e) => e.codigo)).toEqual(['EMP-000003']);
    expect(m.handle('GET', '/rrhh/empleados', q(), null, REPARTIDOR)?.status).toBe(403);
  });

  it('da de alta con validaciones: DNI con letra, permiso del repartidor y duplicados', () => {
    expect(m.handle('POST', '/rrhh/empleados', q(), { ...NUEVO, documento_identidad: '12345678A' }, ADMIN)?.status).toBe(422);
    const sinPermiso = m.handle('POST', '/rrhh/empleados', q(), { ...NUEVO, permiso_conducir: '' }, ADMIN);
    expect(sinPermiso?.status).toBe(422);
    expect((sinPermiso?.body as { campo: string }).campo).toBe('permiso_conducir');
    const r = m.handle('POST', '/rrhh/empleados', q(), NUEVO, ADMIN);
    expect(r?.status).toBe(201);
    expect((r?.body as { codigo: string }).codigo).toBe('EMP-000014');
    expect(m.handle('POST', '/rrhh/empleados', q(), NUEVO, ADMIN)?.status).toBe(409);
  });

  it('la baja se conserva y se deshace; solo se elimina de baja y sin documentos', () => {
    expect(m.handle('POST', '/rrhh/empleados/8/eliminar', q(), null, ADMIN)?.status).toBe(409);
    expect(m.handle('DELETE', '/rrhh/empleados/8', q('motivo=Fin de contrato'), null, ADMIN)?.status).toBe(204);
    expect((m.handle('GET', '/rrhh/empleados/8', q(), null, ADMIN)?.body as { estado: string }).estado).toBe('baja');
    expect(m.handle('POST', '/rrhh/empleados/8/reactivar', q(), null, ADMIN)?.status).toBe(204);
    // Sergio tiene contrato y nómina archivados (RNF-08).
    m.handle('DELETE', '/rrhh/empleados/3', q(), null, ADMIN);
    expect(m.handle('POST', '/rrhh/empleados/3/eliminar', q(), null, ADMIN)?.status).toBe(409);
    m.handle('DELETE', '/rrhh/empleados/8', q(), null, ADMIN);
    expect(m.handle('POST', '/rrhh/empleados/8/eliminar', q(), null, ADMIN)?.status).toBe(204);
  });

  it('el jefe ve y cambia los horarios de su departamento, no los de otros', () => {
    const suyos = m.handle('GET', '/rrhh/horarios', q(), null, JEFE_ALM)?.body as Pag<{ departamento: string }>;
    expect(suyos.total).toBe(2);
    expect(suyos.datos.every((h) => h.departamento === 'ALM')).toBe(true);
    const turnos = [{ dia_semana: 1, hora_inicio: '06:00', hora_fin: '14:00' }];
    expect(m.handle('PUT', '/rrhh/empleados/11/horario', q(), { vigente_desde: hoyMas(1), turnos }, JEFE_ALM)?.status).toBe(204);
    expect(m.handle('PUT', '/rrhh/empleados/3/horario', q(), { vigente_desde: hoyMas(1), turnos }, JEFE_ALM)?.status).toBe(403);
    expect(m.handle('PUT', '/rrhh/empleados/11/horario', q(), { vigente_desde: hoyMas(-1), turnos }, JEFE_ALM)?.status).toBe(422);
    expect(m.handle('GET', '/rrhh/empleados', q(), null, JEFE_ALM)?.status).toBe(403);
  });

  it('el empleado pide vacaciones, administración las aprueba y salen en el calendario', () => {
    const r = m.handle('POST', '/rrhh/mi-ficha/ausencias', q(), { tipo: 'vacaciones', desde: hoyMas(40), hasta: hoyMas(42) }, REPARTIDOR);
    expect(r?.status).toBe(201);
    const id = (r?.body as { id: string }).id;
    // Se solapa con la que ya tiene pedida.
    expect(m.handle('POST', '/rrhh/mi-ficha/ausencias', q(), { tipo: 'permiso', desde: hoyMas(41), hasta: hoyMas(41) }, REPARTIDOR)?.status).toBe(409);
    expect(m.handle('POST', '/rrhh/mi-ficha/ausencias', q(), { tipo: 'vacaciones', desde: hoyMas(-3), hasta: hoyMas(-1) }, REPARTIDOR)?.status).toBe(422);
    expect(m.handle('POST', `/rrhh/ausencias/${id}/aprobar`, q(), null, REPARTIDOR)?.status).toBe(403);
    expect(m.handle('POST', `/rrhh/ausencias/${id}/aprobar`, q(), null, ADMIN, 'Ernesto')?.status).toBe(204);
    expect(m.handle('POST', `/rrhh/ausencias/${id}/rechazar`, q(), null, ADMIN)?.status).toBe(409);
    expect(m.handle('DELETE', `/rrhh/mi-ficha/ausencias/${id}`, q(), null, REPARTIDOR)?.status).toBe(409);
    const cal = m.handle('GET', '/rrhh/calendario', q(`desde=${hoyMas(35)}&hasta=${hoyMas(45)}`), null, ADMIN)?.body as { datos: { codigo: string; tipo: string }[] };
    expect(cal.datos).toContainEqual(expect.objectContaining({ codigo: 'EMP-000003', tipo: 'vacaciones' }));
  });

  it('el calendario no dice el motivo de una ausencia y limita el rango', () => {
    const cal = m.handle('GET', '/rrhh/calendario', q(`desde=${hoyMas(-3)}&hasta=${hoyMas(3)}`), null, ADMIN)?.body as { datos: { codigo: string; tipo: string }[] };
    // Andrea está de baja médica: sale como «ausencia».
    expect(cal.datos.find((a) => a.codigo === 'EMP-000006')?.tipo).toBe('ausencia');
    expect(m.handle('GET', '/rrhh/calendario', q(`desde=${hoyMas(0)}&hasta=${hoyMas(120)}`), null, ADMIN)?.status).toBe(422);
    expect(m.handle('GET', '/rrhh/calendario', q(), null, ADMIN)?.status).toBe(400);
  });

  it('«Mi ficha» enseña lo suyo; sin ficha enlazada responde 404', () => {
    const mia = m.handle('GET', '/rrhh/mi-ficha', q(), null, REPARTIDOR)?.body as { empleado: { codigo: string }; horario: { minutos_semanales: number } };
    expect(mia.empleado.codigo).toBe('EMP-000003');
    expect(mia.horario.minutos_semanales).toBe(5 * 360 + 4 * 120);
    expect(m.handle('GET', '/rrhh/mi-ficha', q(), null, { ...REPARTIDOR, id: '99' })?.status).toBe(404);
  });

  it('archiva una nómina con su mes y la descarga', () => {
    const fichero = new Blob(['nómina ficticia'], { type: 'text/plain' });
    expect(m.handle('POST', '/rrhh/empleados/8/documentos', q('tipo=nomina&nombre=n.txt'), fichero, ADMIN)?.status).toBe(422);
    const r = m.handle('POST', '/rrhh/empleados/8/documentos', q('tipo=nomina&nombre=n.txt&periodo=2026-11'), fichero, ADMIN);
    expect(r?.status).toBe(201);
    const docs = m.handle('GET', '/rrhh/empleados/8/documentos', q(), null, ADMIN)?.body as { datos: { documento_id: string; periodo: string }[] };
    expect(docs.datos[0].periodo).toBe('2026-11');
    const d = m.handle('GET', `/rrhh/empleados/8/documentos/${docs.datos[0].documento_id}/contenido`, q(), null, ADMIN);
    expect(d?.body).toBeInstanceOf(Blob);
  });

  it('cuenta días laborables y valida turnos como el servidor', () => {
    expect(diasLaborables('2026-12-14', '2026-12-20')).toBe(5);
    expect(errorDeTurnos([{ dia_semana: 1, hora_inicio: '09:00', hora_fin: '08:00' }])).toContain('antes');
    expect(errorDeTurnos([{ dia_semana: 1, hora_inicio: '08:00', hora_fin: '12:00' }, { dia_semana: 1, hora_inicio: '11:00', hora_fin: '14:00' }])).toContain('solapan');
    expect(errorDeTurnos([{ dia_semana: 8, hora_inicio: '08:00', hora_fin: '12:00' }])).not.toBeNull();
  });
});
