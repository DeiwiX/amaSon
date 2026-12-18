import { vi } from 'vitest';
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

/** Gestión documental simulada: privilegios por carpeta (RF-149, ADR-0024), versiones y papelera (PI-93). */
describe('MockDocs', () => {
  let m: MockDocs;
  beforeEach(() => (m = new MockDocs()));
  const raices = (a: ActorDocs) => (as(m.handle('GET', '/docs/carpetas', q(), null, null, a)) as { departamento: string }[]).map((c) => c.departamento);

  it('cada uno ve las carpetas en las que tiene privilegio; administración, todas', () => {
    expect(raices(VENTAS)).toEqual(['VENT']);
    expect(raices(JEFE_ALM)).toEqual(['ALM']);
    expect(raices(ADMIN).length).toBe(6);
    expect(m.handle('GET', '/docs/carpetas', q(), null, null, SIN)?.status).toBe(403);
  });

  it('sin privilegio el documento no existe; con el suyo modifica, y no ve los sensibles ajenos', () => {
    expect(m.handle('GET', '/docs/documentos/5', q(), null, null, JEFE_ALM)?.status).toBe(404);
    expect(m.handle('PATCH', '/docs/documentos/5', q(), { nombre: 'x.xlsx' }, null, JEFE_ALM)?.status).toBe(404);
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
    expect(m.handle('POST', '/docs/documentos', q('carpeta_id=7&nombre=No.docx'), new Blob(['x']), null, VENTAS)?.status).toBe(422);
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

  it('una carpeta solo va a la papelera vacía; la raíz la crea administración y necesita departamento', () => {
    expect(m.handle('DELETE', '/docs/carpetas/7', q(), null, null, JEFE_ALM)?.status).toBe(409);
    expect(m.handle('POST', '/docs/carpetas', q(), { nombre: 'Nueva' }, null, ADMIN)?.status).toBe(422);
    expect(m.handle('POST', '/docs/carpetas', q(), { nombre: 'Nueva', departamento: 'ALM' }, null, JEFE_ALM)?.status).toBe(403);
    const r = m.handle('POST', '/docs/carpetas', q(), { nombre: 'Nueva', carpeta_padre_id: '6' }, null, JEFE_ALM);
    expect(r?.status).toBe(201);
    const id = (r?.body as { id: string }).id;
    expect(m.handle('DELETE', `/docs/carpetas/${id}`, q(), null, null, JEFE_ALM)?.status).toBe(204);
    const vaciado = m.handle('POST', '/docs/papelera/vaciar', q('todo=true'), null, null, { ...ADMIN, permissions: [...TODOS_LOS_PERMISOS] });
    expect(vaciado?.body).toEqual({ documentos: 1, carpetas: 1 });
  });

  it('privilegios: leer deja ver sin cambiar, oculto esconde una rama y lo da quien gestiona', () => {
    // Ventas no gestiona Almacén: no puede dar privilegios ahí (ni sabe que existe).
    expect(m.handle('PUT', '/docs/carpetas/6/privilegios', q(), { usuario_id: '9', nivel: 'leer' }, null, VENTAS)?.status).toBe(404);
    // El jefe de almacén da lectura a una persona de Ventas en Almacén y le oculta Inventarios.
    expect(m.handle('PUT', '/docs/carpetas/6/privilegios', q(), { usuario_id: '9', nivel: 'leer' }, null, JEFE_ALM)?.status).toBe(200);
    expect(raices(VENTAS).sort()).toEqual(['ALM', 'VENT']);
    const ficha = as(m.handle('GET', '/docs/carpetas/6', q(), null, null, VENTAS)) as { nivel: string };
    expect(ficha.nivel).toBe('leer');
    expect(m.handle('POST', '/docs/documentos', q('carpeta_id=6&nombre=No.docx'), new Blob(['x']), null, VENTAS)?.status).toBe(403);
    expect(m.handle('PUT', '/docs/carpetas/7/privilegios', q(), { usuario_id: '9', nivel: 'oculto' }, null, JEFE_ALM)?.status).toBe(200);
    expect(as(m.handle('GET', '/docs/carpetas', q('padre_id=6'), null, null, VENTAS))).toEqual([]);
    expect(m.handle('GET', '/docs/carpetas/7', q(), null, null, VENTAS)?.status).toBe(404);
    const lista = as(m.handle('GET', '/docs/carpetas/7/privilegios', q(), null, null, JEFE_ALM)) as { propios: { id: string; nivel: string }[]; heredados: { rol: string }[] };
    expect(lista.propios.map((p) => p.nivel)).toEqual(['oculto']);
    expect(lista.heredados.some((p) => p.rol === 'JEFE_DEPTO')).toBe(true);
    expect(m.handle('DELETE', `/docs/carpetas/7/privilegios/${lista.propios[0].id}`, q(), null, null, JEFE_ALM)?.status).toBe(204);
    expect(m.handle('GET', '/docs/carpetas/7', q(), null, null, VENTAS)?.status).toBe(200);
  });
  describe('zonas de clientes (RF-150, RN-28)', () => {
    const LAURA: ActorDocs = { id: '7', permissions: ['docs.mi_zona_usar'], isSuperAdmin: false, roles: ['CLIENTE'], roleAssignments: [{ role: 'CLIENTE', department: null }] };
    const OTRO: ActorDocs = { ...LAURA, id: '70' };
    type Zona = { publica_id: string; carpetas: { id: string }[]; archivos: { id: string; nombre: string; cambiable_hasta: string }[] };
    beforeEach(() => {
      m.fichaDeCliente = (f) =>
        f.usuarioId === '7' || f.id === '1' ? { id: '1', codigo: 'CLI-000001', nombre: 'Laura Ejemplo' } : f.usuarioId === '70' ? { id: '2', codigo: 'CLI-000002', nombre: 'Otra' } : null;
    });
    const zona = (a: ActorDocs) => as(m.handle('GET', '/docs/mi-zona', q(), null, null, a)) as Zona;

    it('el cliente sube a su parte pública y solo ve lo suyo', () => {
      const z = zona(LAURA);
      expect(z.archivos).toEqual([]);
      expect(m.handle('POST', '/docs/mi-zona/archivos', q('nombre=Factura.pdf'), new Blob(['x']), 'application/pdf', LAURA)?.status).toBe(201);
      expect(m.handle('POST', '/docs/mi-zona/archivos', q('nombre=factura.pdf'), new Blob(['y']), 'application/pdf', LAURA)?.status).toBe(201);
      expect(zona(LAURA).archivos.map((a) => a.nombre).sort()).toEqual(['Factura.pdf', 'factura (2).pdf']);
      expect(zona(OTRO).archivos).toEqual([]);
      expect(m.handle('GET', '/docs/carpetas', q(), null, null, LAURA)?.status).toBe(403);
    });

    it('la gente de amaSón abre la zona y sus carpetas no se renombran ni van a la papelera', () => {
      const r = as(m.handle('POST', '/docs/clientes/1/zona', q(), null, null, ADMIN)) as { carpeta_id: string; privada_id: string; publica_id: string };
      expect(r.publica_id).toBe(zona(LAURA).publica_id);
      expect(m.handle('PATCH', `/docs/carpetas/${r.privada_id}`, q(), { nombre: 'Otra' }, null, ADMIN)?.status).toBe(409);
      expect(m.handle('POST', '/docs/clientes/1/zona', q(), null, null, VENTAS)?.status).toBe(404);
    });

    it('pasada la media hora ya no lo cambia ni lo borra, pero lo descarga', () => {
      const id = (m.handle('POST', '/docs/mi-zona/archivos', q('nombre=Escaneo.pdf'), new Blob(['x']), null, LAURA)?.body as { id: string }).id;
      expect(m.handle('PATCH', `/docs/mi-zona/archivos/${id}`, q(), { nombre: 'Escaneo 2.pdf' }, null, LAURA)?.status).toBe(204);
      const hace31 = new Date(Date.now() + 31 * 60_000);
      vi.useFakeTimers({ toFake: ['Date'] });
      vi.setSystemTime(hace31);
      try {
        expect(m.handle('DELETE', `/docs/mi-zona/archivos/${id}`, q(), null, null, LAURA)?.status).toBe(409);
        expect(m.handle('GET', `/docs/mi-zona/archivos/${id}/contenido`, q(), null, null, LAURA)?.status).toBe(200);
      } finally {
        vi.useRealTimers();
      }
      expect(m.handle('DELETE', `/docs/mi-zona/archivos/${id}`, q(), null, null, OTRO)?.status).toBe(404);
    });
  });
});
