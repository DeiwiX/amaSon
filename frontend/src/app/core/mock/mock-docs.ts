import { DEPARTMENT_NAMES, User } from '../auth/auth.models';
import type { Carpeta, DocumentoListado, Version, Vinculo } from '../../features/docs/docs.api';
import { AccionDoc, puedeDoc } from '../../features/docs/docs-permisos';
import { MockResult, problem } from './mock-backend';

/**
 * Gestión documental simulada con el mismo contrato que el módulo `docs` del backend Rust
 * (backend/crates/api/src/docs.rs): carpetas por departamento (P-16), documentos con versiones y
 * vínculos, búsqueda y papelera de 7 días (PI-93) que solo se vacía a mano (RN-18).
 * Permisos por departamento de la carpeta como en la matriz (ver docs-permisos.ts). Los
 * documentos sensibles solo los ven su departamento, administración y superadministración
 * ([PROVISIONAL], PI-112, igual que el servidor). Como el servidor, quien sube va por su
 * identificador de usuario, no por su nombre. Datos FICTICIOS (RF-06), en memoria.
 */

/** Quién hace la petición, con lo que hace falta para decidir permisos. */
export type ActorDocs = Pick<User, 'id' | 'permissions' | 'isSuperAdmin' | 'roles' | 'roleAssignments'>;

const DIAS_PAPELERA = 7;
const DIA_MS = 86_400_000;

interface CarpetaMock extends Carpeta {}

interface VersionMock extends Version {
  contenido: Blob;
}

interface DocumentoMock extends Omit<DocumentoListado, 'departamento'> {
  versiones: VersionMock[];
  vinculos: Vinculo[];
}

const DOCX = 'application/vnd.openxmlformats-officedocument.wordprocessingml.document';
const XLSX = 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet';
const PDF = 'application/pdf';

export class MockDocs {
  private carpetas: CarpetaMock[] = [];
  private documentos: DocumentoMock[] = [];
  private seq = 100;

  constructor() {
    this.reset();
  }

  reset(): void {
    this.seq = 100;
    const c = (id: string, nombre: string, padre: string | null, departamento: string | null): CarpetaMock => ({
      id, nombre, carpeta_padre_id: padre, departamento, estado: 'activa', creado_en: '2026-12-01T08:00:00Z',
    });
    this.carpetas = [
      c('1', 'Administración general', null, 'ADM'),
      c('2', 'Contratos', '1', 'ADM'),
      c('3', 'Recursos humanos', '1', 'ADM'),
      c('4', 'Ventas', null, 'VENT'),
      c('5', 'Clientes', '4', 'VENT'),
      c('6', 'Almacén', null, 'ALM'),
      c('7', 'Inventarios', '6', 'ALM'),
      c('8', 'Contabilidad', null, 'CONT'),
      c('9', 'Facturas recibidas', '8', 'CONT'),
      c('10', 'Logística', null, 'LOG'),
      c('11', 'Compras', null, 'COMP'),
    ];
    const v = (numero: number, fecha: string, por: string, texto: string, comentario: string | null = null): VersionMock => {
      const contenido = new Blob([texto], { type: 'text/plain' });
      return { numero, tamano_bytes: contenido.size * 900, hash_sha256: fakeHash(texto), subido_por: por, comentario, creado_en: fecha, contenido };
    };
    const d = (id: string, nombre: string, carpeta: string, tipo: string, versiones: VersionMock[], extra: Partial<DocumentoMock> = {}): DocumentoMock => ({
      id, nombre, carpeta_id: carpeta, tipo_mime: tipo, sensible: false, propiedades: null,
      version_actual: versiones[0].numero, tamano_bytes: versiones[0].tamano_bytes, estado: 'activo',
      creado_en: versiones[versiones.length - 1].creado_en, creado_por: versiones[versiones.length - 1].subido_por,
      actualizado_en: versiones.length > 1 ? versiones[0].creado_en : null, versiones, vinculos: [], ...extra,
    });
    this.documentos = [
      d('1', 'Contrato alquiler nave Dos Hermanas.docx', '2', DOCX, [
        v(2, '2026-12-09T10:12:00Z', '2', 'Contrato ficticio (v2)', 'Cláusula de renovación corregida'),
        v(1, '2026-11-20T09:00:00Z', '2', 'Contrato ficticio (v1)'),
      ]),
      d('2', 'Plantilla contrato de colaborador.docx', '2', DOCX, [v(1, '2026-12-02T11:30:00Z', '1', 'Plantilla ficticia')]),
      d('3', 'Calendario de vacaciones 2027.xlsx', '3', XLSX, [v(1, '2026-12-10T08:45:00Z', '2', 'Calendario ficticio')], { sensible: true }),
      d('4', 'Condiciones Taller Demo Norte.pdf', '5', PDF, [v(1, '2026-12-05T16:20:00Z', '1', 'Condiciones ficticias')], {
        vinculos: [{ id: '1', entidad: 'terceros_cliente', entidad_id: '2', creado_en: '2026-12-05T16:21:00Z' }],
        propiedades: { cliente: 'CLI-000002', año: '2026' },
      }),
      d('5', 'Tarifas 2027.xlsx', '4', XLSX, [v(1, '2026-12-11T12:00:00Z', '1', 'Tarifas ficticias')]),
      d('6', 'Inventario diciembre 2026.xlsx', '7', XLSX, [
        v(3, '2026-12-13T18:05:00Z', '3', 'Inventario ficticio (v3)', 'Recuento del pasillo C'),
        v(2, '2026-12-08T18:00:00Z', '3', 'Inventario ficticio (v2)'),
        v(1, '2026-12-01T18:00:00Z', '3', 'Inventario ficticio (v1)'),
      ]),
      d('7', 'Factura proveedor F-2026-118.pdf', '9', PDF, [v(1, '2026-12-12T09:10:00Z', '1', 'Factura ficticia')], {
        vinculos: [{ id: '2', entidad: 'terceros_proveedor', entidad_id: '1', creado_en: '2026-12-12T09:11:00Z' }],
      }),
      d('8', 'Inventario noviembre (borrador).xlsx', '7', XLSX, [v(1, '2026-11-30T17:00:00Z', '3', 'Borrador ficticio')], {
        estado: 'papelera', en_papelera_desde: '2026-12-12T10:00:00Z',
      }),
    ];
  }

  /** Rutas de /docs. null si la ruta no es de aquí. */
  handle(method: string, route: string, q: URLSearchParams, body: unknown, contentType: string | null, actor: ActorDocs): MockResult | null {
    if (!route.startsWith('/docs/')) return null;
    if (!actor.permissions.includes('docs.documentos_ver')) return prohibido();

    if (route === '/docs/carpetas') {
      if (method === 'GET') return this.listarCarpetas(q.get('padre_id'), actor);
      if (method === 'POST') return this.crearCarpeta(body as { nombre?: string; carpeta_padre_id?: string | null; departamento?: string | null }, actor);
    }
    let m = route.match(/^\/docs\/carpetas\/([^/]+)(\/(restaurar|eliminar))?$/);
    if (m) {
      const c = this.carpetas.find((x) => x.id === m![1]);
      if (!c || !this.puede(actor, 'ver', c.departamento)) return noEncontrado('La carpeta no existe');
      const accion = m[3];
      if (method === 'GET' && !accion) return this.fichaCarpeta(c);
      if (method === 'PATCH' && !accion) return this.modificarCarpeta(c, body as { nombre?: string }, actor);
      if (method === 'DELETE' && !accion) return this.carpetaAPapelera(c, actor);
      if (method === 'POST' && accion === 'restaurar') return this.restaurar(c, actor, 'dar_baja');
      if (method === 'POST' && accion === 'eliminar') return this.eliminarCarpeta(c, actor);
    }

    if (route === '/docs/documentos') {
      if (method === 'GET') return this.buscar(q, actor);
      if (method === 'POST') return this.subir(q, body, contentType, actor);
    }
    m = route.match(/^\/docs\/documentos\/([^/]+)(\/(contenido|versiones|restaurar|eliminar|vinculos)(\/([^/]+))?)?$/);
    if (m) {
      const d = this.documentos.find((x) => x.id === m![1]);
      if (!d || !this.visible(d, actor)) return noEncontrado('El documento no existe');
      const dept = this.dept(d);
      const sub = m[3];
      if (!sub && method === 'GET') return { status: 200, body: this.ficha(d) };
      if (!sub && method === 'PATCH') return this.modificarDoc(d, body as Record<string, unknown>, actor);
      if (!sub && method === 'DELETE') {
        if (!this.puede(actor, 'dar_baja', dept)) return prohibido();
        if (d.estado === 'papelera') return conflicto('Ya está en la papelera');
        d.estado = 'papelera';
        d.en_papelera_desde = new Date().toISOString();
        return { status: 204 };
      }
      if (sub === 'contenido' && method === 'GET') {
        const n = q.get('version') ? Number(q.get('version')) : d.version_actual;
        const ver = d.versiones.find((x) => x.numero === n);
        if (!ver) return noEncontrado('Esa versión no existe');
        return { status: 200, body: ver.contenido };
      }
      if (sub === 'versiones' && method === 'POST') {
        if (!this.puede(actor, 'modificar', dept)) return prohibido();
        if (d.estado !== 'activo') return conflicto('El documento está en la papelera');
        const contenido = asBlob(body);
        if (!contenido.size) return validacion('fichero', 'El fichero está vacío');
        const numero = d.version_actual + 1;
        const ahora = new Date().toISOString();
        d.versiones.unshift({ numero, tamano_bytes: contenido.size, hash_sha256: fakeHash(String(contenido.size) + ahora), subido_por: actor.id, comentario: q.get('comentario'), creado_en: ahora, contenido });
        d.version_actual = numero;
        d.tamano_bytes = contenido.size;
        if (contentType && contentType !== 'application/octet-stream') d.tipo_mime = contentType;
        d.actualizado_en = ahora;
        return { status: 201, body: { numero } };
      }
      if (sub === 'restaurar' && method === 'POST') return this.restaurar(d, actor, 'dar_baja');
      if (sub === 'eliminar' && method === 'POST') {
        if (!this.puede(actor, 'eliminar', dept)) return prohibido();
        if (d.estado !== 'papelera') return conflicto('Solo se elimina lo que está en la papelera');
        this.documentos = this.documentos.filter((x) => x !== d);
        return { status: 204 };
      }
      if (sub === 'vinculos') {
        if (!this.puede(actor, 'modificar', dept)) return prohibido();
        if (method === 'POST' && !m[5]) {
          const b = body as { entidad?: string; entidad_id?: string };
          if (!/^[a-z]+_[a-z_]+$/.test(b?.entidad ?? '')) return validacion('entidad', 'debe ser el nombre de la tabla del registro, como terceros_cliente');
          if (!/^\d+$/.test(String(b?.entidad_id ?? ''))) return validacion('entidad_id', 'debe ser un número');
          if (d.vinculos.some((x) => x.entidad === b.entidad && x.entidad_id === String(b.entidad_id))) return conflicto('Ya está vinculado a ese registro');
          const id = this.nextId();
          d.vinculos.push({ id, entidad: b.entidad!, entidad_id: String(b.entidad_id), creado_en: new Date().toISOString() });
          return { status: 201, body: { id } };
        }
        if (method === 'DELETE' && m[5]) {
          const antes = d.vinculos.length;
          d.vinculos = d.vinculos.filter((x) => x.id !== m![5]);
          return d.vinculos.length < antes ? { status: 204 } : noEncontrado('El vínculo no existe');
        }
      }
    }

    if (route === '/docs/papelera' && method === 'GET') return this.papelera(actor);
    if (route === '/docs/papelera/vaciar' && method === 'POST') return this.vaciar(q.get('todo') === 'true', actor);
    return null;
  }

  // ------------------------------------------------------------------ Permisos

  private puede(actor: ActorDocs, accion: AccionDoc, dept: string | null | undefined): boolean {
    return puedeDoc({ ...actor, fullName: '', email: '', department: null, mustChangePassword: false }, accion, dept);
  }

  /** Departamento propietario: el de la carpeta raíz de su ruta (P-16). */
  private deptCarpeta(id: string | null | undefined): string | null {
    let c = this.carpetas.find((x) => x.id === id);
    while (c?.carpeta_padre_id) c = this.carpetas.find((x) => x.id === c!.carpeta_padre_id);
    return c?.departamento ?? null;
  }

  private dept(d: DocumentoMock): string | null {
    return this.deptCarpeta(d.carpeta_id);
  }

  /** Sensibles: su departamento, ADMIN y SUPERADMIN. [PROVISIONAL] PI-112, como el servidor. */
  private visible(d: DocumentoMock, actor: ActorDocs): boolean {
    const dept = this.dept(d);
    if (!this.puede(actor, 'ver', dept)) return false;
    if (!d.sensible || actor.isSuperAdmin || actor.roles.includes('ADMIN')) return true;
    return actor.roleAssignments.some((a) => a.department === dept);
  }

  // ------------------------------------------------------------------ Carpetas

  private conDept(c: CarpetaMock): Carpeta {
    return { ...c, departamento: this.deptCarpeta(c.id) };
  }

  private listarCarpetas(padre: string | null, actor: ActorDocs): MockResult {
    if (padre) {
      const p = this.carpetas.find((x) => x.id === padre);
      if (!p || !this.puede(actor, 'ver', this.deptCarpeta(p.id))) return noEncontrado('La carpeta no existe');
    }
    const lista = this.carpetas
      .filter((c) => c.estado === 'activa' && (c.carpeta_padre_id ?? null) === (padre ?? null) && this.puede(actor, 'ver', this.deptCarpeta(c.id)))
      .map((c) => this.conDept(c))
      .sort((a, b) => a.nombre.localeCompare(b.nombre, 'es'));
    return { status: 200, body: lista };
  }

  private fichaCarpeta(c: CarpetaMock): MockResult {
    const ruta: { id: string; nombre: string }[] = [];
    let x: CarpetaMock | undefined = c;
    while (x) {
      ruta.unshift({ id: x.id, nombre: x.nombre });
      x = this.carpetas.find((y) => y.id === x!.carpeta_padre_id);
    }
    return {
      status: 200,
      body: {
        ...this.conDept(c), ruta,
        subcarpetas: this.carpetas.filter((y) => y.carpeta_padre_id === c.id && y.estado === 'activa').length,
        documentos: this.documentos.filter((d) => d.carpeta_id === c.id && d.estado === 'activo').length,
      },
    };
  }

  private crearCarpeta(b: { nombre?: string; carpeta_padre_id?: string | null; departamento?: string | null }, actor: ActorDocs): MockResult {
    const nombre = (b?.nombre ?? '').trim();
    if (!nombre) return validacion('nombre', 'no puede estar vacío');
    const padre = b.carpeta_padre_id ?? null;
    let dept: string | null;
    if (padre) {
      const p = this.carpetas.find((x) => x.id === padre && x.estado === 'activa');
      if (!p) return noEncontrado('La carpeta no existe');
      dept = this.deptCarpeta(p.id);
    } else {
      dept = b.departamento ?? null;
      if (!dept) return validacion('departamento', 'es obligatorio en una carpeta raíz');
      if (!DEPARTMENT_NAMES[dept]) return validacion('departamento', 'no existe');
    }
    if (!this.puede(actor, 'crear', dept)) return prohibido();
    if (this.carpetas.some((x) => x.estado === 'activa' && (x.carpeta_padre_id ?? null) === padre && x.nombre.toLowerCase() === nombre.toLowerCase() && (padre || x.departamento === dept))) {
      return conflicto('ya hay una carpeta con ese nombre en ese sitio');
    }
    const id = this.nextId();
    this.carpetas.push({ id, nombre, carpeta_padre_id: padre, departamento: padre ? null : dept, estado: 'activa', creado_en: new Date().toISOString() });
    return { status: 201, body: { id } };
  }

  private modificarCarpeta(c: CarpetaMock, b: { nombre?: string }, actor: ActorDocs): MockResult {
    if (!this.puede(actor, 'modificar', this.deptCarpeta(c.id))) return prohibido();
    const nombre = (b?.nombre ?? '').trim();
    if (b?.nombre !== undefined && !nombre) return validacion('nombre', 'no puede estar vacío');
    if (nombre) c.nombre = nombre;
    return { status: 204 };
  }

  private carpetaAPapelera(c: CarpetaMock, actor: ActorDocs): MockResult {
    if (!this.puede(actor, 'dar_baja', this.deptCarpeta(c.id))) return prohibido();
    if (c.estado === 'papelera') return conflicto('Ya está en la papelera');
    const llena = this.carpetas.some((x) => x.carpeta_padre_id === c.id && x.estado === 'activa') || this.documentos.some((d) => d.carpeta_id === c.id && d.estado === 'activo');
    if (llena) return conflicto('la carpeta tiene contenido: envíalo antes a la papelera o muévelo');
    c.estado = 'papelera';
    c.en_papelera_desde = new Date().toISOString();
    return { status: 204 };
  }

  private eliminarCarpeta(c: CarpetaMock, actor: ActorDocs): MockResult {
    if (!this.puede(actor, 'eliminar', this.deptCarpeta(c.id))) return prohibido();
    if (c.estado !== 'papelera') return conflicto('Solo se elimina lo que está en la papelera');
    if (this.carpetas.some((x) => x.carpeta_padre_id === c.id) || this.documentos.some((d) => d.carpeta_id === c.id)) return conflicto('La carpeta aún contiene elementos');
    this.carpetas = this.carpetas.filter((x) => x !== c);
    return { status: 204 };
  }

  private restaurar(x: CarpetaMock | DocumentoMock, actor: ActorDocs, accion: AccionDoc): MockResult {
    const dept = 'versiones' in x ? this.dept(x) : this.deptCarpeta(x.id);
    if (!this.puede(actor, accion, dept)) return prohibido();
    if (x.estado !== 'papelera') return conflicto('No está en la papelera');
    if (!recuperableHasta(x.en_papelera_desde)) return conflicto('ha vencido el plazo para restaurar');
    if ('versiones' in x) x.estado = 'activo';
    else x.estado = 'activa';
    x.en_papelera_desde = null;
    return { status: 204 };
  }

  // ------------------------------------------------------------------ Documentos

  private listado(d: DocumentoMock): DocumentoListado {
    const { versiones: _v, vinculos: _l, ...rest } = d;
    return { ...rest, departamento: this.dept(d), recuperable_hasta: d.estado === 'papelera' ? recuperableHasta(d.en_papelera_desde) : null };
  }

  private ficha(d: DocumentoMock) {
    return { ...this.listado(d), versiones: d.versiones.map(({ contenido: _c, ...v }) => v), vinculos: d.vinculos };
  }

  private buscar(q: URLSearchParams, actor: ActorDocs): MockResult {
    const carpeta = q.get('carpeta_id');
    const texto = (q.get('buscar') ?? '').trim().toLowerCase();
    const tipo = q.get('tipo_mime') ?? '';
    const estado = q.get('estado') ?? 'activo';
    const dept = q.get('departamento');
    const entidad = q.get('entidad');
    const entidadId = q.get('entidad_id');
    if (carpeta && !this.carpetas.some((c) => c.id === carpeta && this.puede(actor, 'ver', this.deptCarpeta(c.id)))) return noEncontrado('La carpeta no existe');
    const hits = this.documentos
      .filter((d) => d.estado === estado && this.visible(d, actor))
      .filter((d) => !carpeta || d.carpeta_id === carpeta)
      .filter((d) => !dept || this.dept(d) === dept)
      .filter((d) => !texto || d.nombre.toLowerCase().includes(texto))
      .filter((d) => !tipo || d.tipo_mime.startsWith(tipo))
      .filter((d) => !entidad || d.vinculos.some((v) => v.entidad === entidad && (!entidadId || v.entidad_id === entidadId)))
      .sort((a, b) => a.nombre.localeCompare(b.nombre, 'es'))
      .map((d) => this.listado(d));
    const pagina = Math.max(1, Number(q.get('pagina') ?? 1));
    const tam = Math.min(200, Math.max(1, Number(q.get('tam') ?? 50)));
    return { status: 200, body: { datos: hits.slice((pagina - 1) * tam, pagina * tam), pagina, tam, total: hits.length } };
  }

  private subir(q: URLSearchParams, body: unknown, contentType: string | null, actor: ActorDocs): MockResult {
    const carpeta = this.carpetas.find((c) => c.id === q.get('carpeta_id') && c.estado === 'activa');
    if (!carpeta) return validacion('carpeta_id', 'la carpeta no existe');
    const dept = this.deptCarpeta(carpeta.id);
    if (!this.puede(actor, 'crear', dept)) return prohibido();
    const nombre = (q.get('nombre') ?? '').trim();
    if (!nombre) return validacion('nombre', 'no puede estar vacío');
    if (this.documentos.some((d) => d.carpeta_id === carpeta.id && d.estado === 'activo' && d.nombre.toLowerCase() === nombre.toLowerCase())) {
      return conflicto('ya hay un documento con ese nombre en la carpeta: sube una versión nueva o cambia el nombre');
    }
    const contenido = asBlob(body);
    const ahora = new Date().toISOString();
    const id = this.nextId();
    this.documentos.push({
      id, nombre, carpeta_id: carpeta.id, tipo_mime: contentType || 'application/octet-stream', sensible: q.get('sensible') === 'true',
      propiedades: q.get('propiedades') ? JSON.parse(q.get('propiedades')!) : null, version_actual: 1, tamano_bytes: contenido.size,
      estado: 'activo', creado_en: ahora, creado_por: actor.id, actualizado_en: null, vinculos: [],
      versiones: [{ numero: 1, tamano_bytes: contenido.size, hash_sha256: fakeHash(nombre + ahora), subido_por: actor.id, comentario: q.get('comentario'), creado_en: ahora, contenido }],
    });
    return { status: 201, body: { id } };
  }

  private modificarDoc(d: DocumentoMock, b: Record<string, unknown>, actor: ActorDocs): MockResult {
    if (!this.puede(actor, 'modificar', this.dept(d))) return prohibido();
    if (b?.['nombre'] !== undefined) {
      const nombre = String(b['nombre'] ?? '').trim();
      if (!nombre) return validacion('nombre', 'no puede estar vacío');
      d.nombre = nombre;
    }
    if (typeof b?.['sensible'] === 'boolean') d.sensible = b['sensible'] as boolean;
    if (b?.['propiedades'] !== undefined) d.propiedades = (b['propiedades'] as Record<string, unknown>) ?? null;
    if (typeof b?.['carpeta_id'] === 'string') {
      const destino = this.carpetas.find((c) => c.id === b['carpeta_id'] && c.estado === 'activa');
      if (!destino) return validacion('carpeta_id', 'la carpeta no existe');
      if (!this.puede(actor, 'crear', this.deptCarpeta(destino.id))) return prohibido();
      d.carpeta_id = destino.id;
    }
    d.actualizado_en = new Date().toISOString();
    return { status: 204 };
  }

  // ------------------------------------------------------------------ Papelera

  private papelera(actor: ActorDocs): MockResult {
    return {
      status: 200,
      body: {
        dias: DIAS_PAPELERA,
        carpetas: this.carpetas
          .filter((c) => c.estado === 'papelera' && this.puede(actor, 'ver', this.deptCarpeta(c.id)))
          .map((c) => ({ ...this.conDept(c), recuperable_hasta: recuperableHasta(c.en_papelera_desde) })),
        documentos: this.documentos.filter((d) => d.estado === 'papelera' && this.visible(d, actor)).map((d) => this.listado(d)),
      },
    };
  }

  private vaciar(todo: boolean, actor: ActorDocs): MockResult {
    if (!actor.permissions.includes('docs.documentos_eliminar')) return prohibido();
    const borrable = (estado: string, desde: string | null | undefined, dept: string | null) =>
      estado === 'papelera' && this.puede(actor, 'eliminar', dept) && (todo || !recuperableHasta(desde));
    const docs = this.documentos.filter((d) => borrable(d.estado, d.en_papelera_desde, this.dept(d)));
    this.documentos = this.documentos.filter((d) => !docs.includes(d));
    const carpetas = this.carpetas.filter(
      (c) => borrable(c.estado, c.en_papelera_desde, this.deptCarpeta(c.id)) && !this.carpetas.some((x) => x.carpeta_padre_id === c.id) && !this.documentos.some((d) => d.carpeta_id === c.id),
    );
    this.carpetas = this.carpetas.filter((c) => !carpetas.includes(c));
    return { status: 200, body: { documentos: docs.length, carpetas: carpetas.length } };
  }

  private nextId(): string {
    return String(++this.seq);
  }
}

/** Hasta cuándo se puede recuperar; null si ya pasó el plazo (PI-93). */
function recuperableHasta(desde: string | null | undefined): string | null {
  if (!desde) return null;
  const hasta = new Date(new Date(desde).getTime() + DIAS_PAPELERA * DIA_MS);
  return hasta.getTime() > Date.now() ? hasta.toISOString() : null;
}

function asBlob(body: unknown): Blob {
  if (body instanceof Blob) return body;
  if (typeof body === 'string') return new Blob([body]);
  return new Blob([]);
}

/** Huella de mentira con forma de SHA-256 (el simulado no calcula la real). */
function fakeHash(s: string): string {
  let h = 0;
  for (const ch of s) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return h.toString(16).padStart(8, '0').repeat(8);
}

const prohibido = () => problem(403, 'No tienes permiso para esta acción', 'prohibido');
const noEncontrado = (t: string) => problem(404, t, 'no_encontrado');
const conflicto = (t: string) => problem(409, t, 'conflicto');
const validacion = (campo: string, detalle: string) => problem(422, 'Datos no válidos', 'validacion', { [campo]: [detalle] }, campo);
