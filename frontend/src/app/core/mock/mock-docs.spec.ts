import { TODOS_LOS_PERMISOS } from '../auth/matriz-permisos';
import { ActorDocs, MockDocs } from './mock-docs';

const q = (s = '') => new URLSearchParams(s);
const DOCS = ['docs.documentos_ver', 'docs.documentos_crear', 'docs.documentos_modificar', 'docs.documentos_dar_baja'];
const as = (r: { body?: unknown } | null) => r?.body as never;
type Lista = { datos: { id: string; nombre: string; departamento: string; sensible: boolean }[]; total: number };

const ADMIN: ActorDocs = { id: '9', permissions: [...DOCS, 'docs.documentos_eliminar'], isSuperAdmin: false, roles: ['ADMIN'], roleAssignments: [{ role: 'ADMIN', department: 'ADM' }] };
const JEFE_ALM: ActorDocs = {
  id: '3', permissions: [...DOCS, 'docs.documentos_eliminar'], isSuperAdmin: false, roles: ['JEFE_DEPTO', 'ALMACEN'],
  roleAssignments: [{ role: 'JEFE_DEPTO', department: 'ALM' }, { role: 'ALMACEN', department: 'ALM' }],
};
const VENTAS: ActorDocs = { id: '9', permissions: DOCS, isSuperAdmin: false, roles: ['VENTAS'], roleAssignments: [{ role: 'VENTAS', department: 'VENT' }] };
const SIN: ActorDocs = { id: '9', permissions: [], isSuperAdmin: false, roles: ['REPARTIDOR'], roleAssignments: [{ role: 'REPARTIDOR', department: 'LOG' }] };

/** Gestión documental simulada: permisos por departamento de la carpeta (P-16, P-03), versiones y papelera (PI-93). */
describe('MockDocs', () => {
  let m: MockDocs;
  beforeEach(() => (m = new MockDocs()));
  const raices = (a: ActorDocs) => (as(m.handle('GET', '/docs/carpetas', q(), null, null, a)) as { departamento: string }[]).map((c) => c.departamento);

  it('cada uno ve las carpetas de su departamento; el jefe y administración, todas', () => {
    expect(raices(VENTAS)).toEqual(['VENT']);
    expect(raices(JEFE_ALM).length).toBe(6);
    expect(raices(ADMIN).length).toBe(6);
    expect(m.handle('GET', '/docs/carpetas', q(), null, null, SIN)?.status).toBe(403);
  });

  it('el jefe consulta otros departamentos pero solo modifica el suyo, y no ve los sensibles ajenos', () => {
    expect(m.handle('PATCH', '/docs/documentos/5', q(), { nombre: 'x.xlsx' }, null, JEFE_ALM)?.status).toBe(403);
    expect(m.handle('PATCH', '/docs/documentos/6', q(), { nombre: 'Inventario.xlsx' }, null, JEFE_ALM)?.status).toBe(204);
    const todos = as(m.handle('GET', '/docs/documentos', q('tam=200'), null, null, JEFE_ALM)) as Lista;
    expect(todos.datos.some((d) => d.sensible)).toBe(false);
    const admin = as(m.handle('GET', '/docs/documentos', q('tam=200'), null, null, ADMIN)) as Lista;
    expect(admin.datos.some((d) => d.sensible)).toBe(true);
  });

  it('busca por nombre y tipo en todo lo que puede ver', () => {
    const r = as(m.handle('GET', '/docs/documentos', q('buscar=inventario'), null, null, ADMIN)) as Lista;
    expect(r.datos.map((d) => d.nombre)).toEqual(['Inventario diciembre 2026.xlsx']);
    const pdf = as(m.handle('GET', '/docs/documentos', q('tipo_mime=application/pdf'), null, null, ADMIN)) as Lista;
    expect(pdf.total).toBe(2);
  });

  it('sube un documento, una versión nueva y descarga cualquiera de ellas', () => {
    const creado = m.handle('POST', '/docs/documentos', q('carpeta_id=5&nombre=Oferta.docx'), new Blob(['hola']), 'application/msword', VENTAS);
    expect(creado?.status).toBe(201);
    const id = (creado?.body as { id: string }).id;
    expect(m.handle('POST', '/docs/documentos', q('carpeta_id=5&nombre=oferta.docx'), new Blob(['x']), null, VENTAS)?.status).toBe(409);
    expect(m.handle('POST', `/docs/documentos/${id}/versiones`, q('comentario=Precio corregido'), new Blob(['hola de nuevo']), null, VENTAS)?.body).toEqual({ numero: 2 });
    const ficha = as(m.handle('GET', `/docs/documentos/${id}`, q(), null, null, VENTAS)) as { version_actual: number; versiones: { numero: number; comentario: string }[] };
    expect(ficha.version_actual).toBe(2);
    expect(ficha.versiones.map((v) => v.numero)).toEqual([2, 1]);
    expect((m.handle('GET', `/docs/documentos/${id}/contenido`, q('version=1'), null, null, VENTAS)?.body as Blob).size).toBe(4);
    expect(m.handle('POST', '/docs/documentos', q('carpeta_id=7&nombre=No.docx'), new Blob(['x']), null, VENTAS)?.status).toBe(403);
  });

  it('papelera: enviar, recuperar y eliminar para siempre solo con permiso', () => {
    expect(m.handle('DELETE', '/docs/documentos/5', q(), null, null, VENTAS)?.status).toBe(204);
    const pap = as(m.handle('GET', '/docs/papelera', q(), null, null, VENTAS)) as { documentos: { id: string; recuperable_hasta: string }[]; dias: number };
    expect(pap.dias).toBe(7);
    expect(pap.documentos.map((d) => d.id)).toEqual(['5']);
    expect(pap.documentos[0].recuperable_hasta).toBeTruthy();
    expect(m.handle('POST', '/docs/documentos/5/eliminar', q(), null, null, VENTAS)?.status).toBe(403);
    expect(m.handle('POST', '/docs/documentos/5/restaurar', q(), null, null, VENTAS)?.status).toBe(204);
    expect(m.handle('POST', '/docs/documentos/8/eliminar', q(), null, null, JEFE_ALM)?.status).toBe(204);
    expect(m.handle('GET', '/docs/documentos/8', q(), null, null, JEFE_ALM)?.status).toBe(404);
  });

  it('una carpeta solo va a la papelera vacía; la raíz necesita departamento', () => {
    expect(m.handle('DELETE', '/docs/carpetas/7', q(), null, null, JEFE_ALM)?.status).toBe(409);
    expect(m.handle('POST', '/docs/carpetas', q(), { nombre: 'Nueva' }, null, ADMIN)?.status).toBe(422);
    const r = m.handle('POST', '/docs/carpetas', q(), { nombre: 'Nueva', departamento: 'ALM' }, null, JEFE_ALM);
    expect(r?.status).toBe(201);
    const id = (r?.body as { id: string }).id;
    expect(m.handle('DELETE', `/docs/carpetas/${id}`, q(), null, null, JEFE_ALM)?.status).toBe(204);
    const vaciado = m.handle('POST', '/docs/papelera/vaciar', q('todo=true'), null, null, { ...ADMIN, permissions: [...TODOS_LOS_PERMISOS] });
    expect(vaciado?.body).toEqual({ documentos: 1, carpetas: 1 });
  });
});
