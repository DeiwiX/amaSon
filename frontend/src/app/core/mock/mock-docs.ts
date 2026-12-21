import { DEPARTMENT_NAMES, User } from '../auth/auth.models';
import type { ArchivoDeZona, Carpeta, CarpetaDeZona, DocumentoListado, FacturaDeZona, Version, Vinculo, ZonaCarpeta } from '../../features/docs/docs.api';
import { AccionDoc, AsignacionNivel, Nivel, esAdministracion, nivelEn, puedeDoc } from '../../features/docs/docs-permisos';
import { MockResult, problem } from './mock-backend';
import { docxMinimo } from '../../features/docs/visor/word';
import { xlsxMinimo } from '../../features/docs/visor/excel';
import { zipSinComprimir } from '../../features/docs/visor/zip';

/**
 * Gestión documental simulada con el mismo contrato que el módulo `docs` del backend Rust
 * (backend/crates/api/src/docs.rs): carpetas por departamento (P-16), documentos con versiones y
 * vínculos, búsqueda y papelera de 7 días (PI-93) que solo se vacía a mano (RN-18).
 * Privilegios por carpeta para usuarios y roles, con la misma regla que el servidor (RF-149,
 * ADR-0024; ver docs-permisos.ts): de partida, como la migración del servidor, el jefe de cada
 * departamento gestiona sus carpetas raíz y los empleados escriben en ellas. Los
 * documentos sensibles solo los ven su departamento, administración y superadministración
 * ([PROVISIONAL], PI-112, igual que el servidor). Como el servidor, quien sube va por su
 * identificador de usuario, no por su nombre. Datos FICTICIOS (RF-06), en memoria.
 */

/** Quién hace la petición, con lo que hace falta para decidir permisos. */
export type ActorDocs = Pick<User, 'id' | 'permissions' | 'isSuperAdmin' | 'roles' | 'roleAssignments'>;

const DIAS_PAPELERA = 7;
const DIA_MS = 86_400_000;

interface CarpetaMock extends Carpeta {
  /** Ficha de cliente de la zona (RF-150). */
  cliente_id?: string | null;
}

/** Datos de la ficha de un cliente para su zona de documentos (los pone el simulado de terceros). */
export interface FichaDeZona {
  id: string;
  codigo: string;
  nombre: string;
}

/** Minutos que tiene el cliente para cambiar o borrar lo que sube (RN-28). */
const MINUTOS_ZONA = 30;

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

/** Asignación de privilegio guardada en el simulado. */
interface PrivilegioMock extends AsignacionNivel {
  id: string;
  creado_en: string;
}

/** Roles de empleado que escriben en las carpetas de su departamento al empezar (como la migración). */
/** Explicación del 403 al tocar lo ajeno (la misma idea que el servidor). */
const AJENO = 'El documento es de otra persona: solo su propietario, quien gestiona la carpeta o administración lo renombra, lo mueve o lo manda a la papelera.';

const ROLES_EMPLEADO = ['ADMINISTRATIVO', 'COMPRAS', 'VENTAS', 'CONTABILIDAD', 'LOGISTICA', 'ALMACEN'];

export class MockDocs {
  /** Ficha de cliente por su cuenta o por su identificador; la conecta el simulado general con terceros. */
  fichaDeCliente: (q: { usuarioId?: string; id?: string }) => FichaDeZona | null = () => null;
  private carpetas: CarpetaMock[] = [];
  private privilegios: PrivilegioMock[] = [];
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
    this.privilegios = [];
    for (const raiz of this.carpetas.filter((x) => !x.carpeta_padre_id)) {
      for (const rol of ['JEFE_DEPTO', ...ROLES_EMPLEADO]) {
        this.privilegios.push({
          id: String(this.privilegios.length + 1), carpeta_id: raiz.id, rol, departamento: raiz.departamento ?? null,
          nivel: rol === 'JEFE_DEPTO' ? 'gestionar' : 'escribir', creado_en: '2026-12-17T12:00:00Z',
        });
      }
    }
    // Contenido de verdad (Word, Excel, PDF…) para que el visor y el editor se puedan enseñar en la demo.
    const v = (numero: number, fecha: string, por: string, texto: string, comentario: string | null = null, fichero?: Blob): VersionMock => {
      const contenido = fichero ?? new Blob([texto], { type: 'text/plain' });
      return { numero, tamano_bytes: contenido.size, hash_sha256: fakeHash(texto), subido_por: por, comentario, creado_en: fecha, contenido };
    };
    const word = (parrafos: { texto: string; estilo?: string }[]) => new Blob([zipSinComprimir(docxMinimo(parrafos)) as BlobPart], { type: DOCX });
    const excel = (hoja: string, filas: (string | number)[][]) => new Blob([zipSinComprimir(xlsxMinimo(hoja, filas)) as BlobPart], { type: XLSX });
    const contrato = (version: string) =>
      word([
        { texto: 'Contrato de arrendamiento de nave industrial', estilo: 'Heading1' },
        { texto: `Datos ficticios para la demostración (${version}).` },
        { texto: 'Partes', estilo: 'Heading2' },
        { texto: 'De una parte, Inmuebles Demo S.L. (arrendador), y de otra, amaSón Logística S.L. (arrendataria).' },
        { texto: 'Cláusulas', estilo: 'Heading2' },
        { texto: 'Primera. El arrendador cede el uso de la nave situada en el polígono ficticio de Dos Hermanas.' },
        { texto: version === 'v2' ? 'Segunda. El contrato se renueva cada año salvo aviso con tres meses de antelación.' : 'Segunda. El contrato dura un año.' },
        { texto: 'Tercera. La renta mensual es de 4.200 euros más IVA.' },
      ]);
    const inventario = (version: number) =>
      excel('Inventario', [
        ['SKU', 'Artículo', 'Pasillo', 'Unidades', 'Precio unitario', 'Valor'],
        ['ART-0001', 'Caja de cartón 40x30', 'A', 1200 - version * 50, 0.45, '=D2*E2'],
        ['ART-0002', 'Cinta adhesiva marrón', 'A', 340, 1.2, '=D3*E3'],
        ['ART-0003', 'Etiquetas térmicas 100x150', 'B', 58 + version, 12.9, '=D4*E4'],
        ['ART-0004', 'Film estirable 23 micras', 'C', 24, 18.5, '=D5*E5'],
        ['ART-0005', 'Palé europeo', 'C', 75, 9.75, '=D6*E6'],
        ['', '', '', '', 'Total', '=SUM(F2:F6)'],
      ]);
    const pdf = (titulo: string) => new Blob([pdfMinimo(titulo)], { type: PDF });
    const d = (id: string, nombre: string, carpeta: string, tipo: string, versiones: VersionMock[], extra: Partial<DocumentoMock> = {}): DocumentoMock => ({
      id, nombre, carpeta_id: carpeta, tipo_mime: tipo, sensible: false, propiedades: null,
      version_actual: versiones[0].numero, tamano_bytes: versiones[0].tamano_bytes, estado: 'activo',
      creado_en: versiones[versiones.length - 1].creado_en, creado_por: versiones[versiones.length - 1].subido_por,
      actualizado_en: versiones.length > 1 ? versiones[0].creado_en : null, versiones, vinculos: [], ...extra,
    });
    this.documentos = [
      d('1', 'Contrato alquiler nave Dos Hermanas.docx', '2', DOCX, [
        v(2, '2026-12-09T10:12:00Z', '2', 'Contrato ficticio (v2)', 'Cláusula de renovación corregida', contrato('v2')),
        v(1, '2026-11-20T09:00:00Z', '2', 'Contrato ficticio (v1)', null, contrato('v1')),
      ]),
      d('2', 'Plantilla contrato de colaborador.docx', '2', DOCX, [v(1, '2026-12-02T11:30:00Z', '1', 'Plantilla ficticia', null, word([
        { texto: 'Contrato de colaboración', estilo: 'Heading1' },
        { texto: 'Empresa colaboradora: [nombre]' },
        { texto: 'Objeto: [qué servicio presta a amaSón]' },
      ]))]),
      d('3', 'Calendario de vacaciones 2027.xlsx', '3', XLSX, [v(1, '2026-12-10T08:45:00Z', '2', 'Calendario ficticio', null, excel('Vacaciones', [
        ['Empleado', 'Desde', 'Hasta', 'Días'],
        ['EMP-000003', '02/01/2027', '10/01/2027', 7],
      ]))], { sensible: true }),
      d('4', 'Condiciones Taller Demo Norte.pdf', '5', PDF, [v(1, '2026-12-05T16:20:00Z', '1', 'Condiciones ficticias', null, pdf('Condiciones comerciales Taller Demo Norte (ficticio)'))], {
        vinculos: [{ id: '1', entidad: 'terceros_cliente', entidad_id: '2', creado_en: '2026-12-05T16:21:00Z' }],
        propiedades: { cliente: 'CLI-000002', año: '2026' },
      }),
      d('5', 'Tarifas 2027.xlsx', '4', XLSX, [v(1, '2026-12-11T12:00:00Z', '1', 'Tarifas ficticias', null, excel('Tarifas', [
        ['Servicio', 'Peso hasta (kg)', 'Precio'],
        ['Estándar 48 h', 2, 4.9],
        ['Estándar 48 h', 10, 7.5],
        ['Urgente 24 h', 2, 7.9],
        ['Urgente 24 h', 10, 11.4],
      ]))]),
      d('6', 'Inventario diciembre 2026.xlsx', '7', XLSX, [
        v(3, '2026-12-13T18:05:00Z', '3', 'Inventario ficticio (v3)', 'Recuento del pasillo C', inventario(3)),
        v(2, '2026-12-08T18:00:00Z', '3', 'Inventario ficticio (v2)', null, inventario(2)),
        v(1, '2026-12-01T18:00:00Z', '3', 'Inventario ficticio (v1)', null, inventario(1)),
      ]),
      d('7', 'Factura proveedor F-2026-118.pdf', '9', PDF, [v(1, '2026-12-12T09:10:00Z', '1', 'Factura ficticia', null, pdf('Factura F-2026-118 (ficticia)'))], {
        vinculos: [{ id: '2', entidad: 'terceros_proveedor', entidad_id: '1', creado_en: '2026-12-12T09:11:00Z' }],
      }),
      // En la papelera desde hace dos días, contados desde hoy: con una fecha fija, el plazo de 7 días
      // (PI-93) vencía con el calendario y el documento dejaba de poder recuperarse.
      d('8', 'Inventario noviembre (borrador).xlsx', '7', XLSX, [v(1, '2026-11-30T17:00:00Z', '3', 'Borrador ficticio', null, inventario(0))], {
        estado: 'papelera', en_papelera_desde: new Date(Date.now() - 2 * DIA_MS).toISOString(),
      }),
      d('9', 'Ubicaciones de pasillos.csv', '6', 'text/csv', [
        v(1, '2026-12-14T09:00:00Z', '3', 'Ubicaciones ficticias', null, new Blob(['\ufeffPasillo;Zona;Estanterías;Responsable\r\nA;Embalaje;12;Turno de mañana\r\nB;Etiquetado;8;Turno de mañana\r\nC;Palés y film;6;Turno de tarde\r\n'], { type: 'text/csv' })),
      ]),
      d('10', 'Plano del almacén.svg', '6', 'image/svg+xml', [
        v(1, '2026-12-14T09:30:00Z', '3', 'Plano ficticio', null, new Blob([PLANO_SVG], { type: 'image/svg+xml' })),
      ]),
    ];
  }

  /** Rutas de /docs. null si la ruta no es de aquí. */
  handle(method: string, route: string, q: URLSearchParams, body: unknown, contentType: string | null, actor: ActorDocs): MockResult | null {
    if (!route.startsWith('/docs/')) return null;
    if (route.startsWith('/docs/mi-zona')) return this.miZona(method, route, q, body, contentType, actor);
    if (!actor.permissions.includes('docs.documentos_ver')) return prohibido();
    const z = route.match(/^\/docs\/clientes\/([^/]+)\/zona$/);
    if (z && method === 'POST') return this.zonaDeCliente(z[1], actor);

    if (route === '/docs/carpetas') {
      if (method === 'GET') return this.listarCarpetas(q.get('padre_id'), actor);
      if (method === 'POST') return this.crearCarpeta(body as { nombre?: string; carpeta_padre_id?: string | null; departamento?: string | null }, actor);
    }
    if (route === '/docs/privilegios' && method === 'GET') return this.privilegiosDe(q, actor);
    let m = route.match(/^\/docs\/carpetas\/([^/]+)\/privilegios(\/([^/]+))?$/);
    if (m) {
      const c = this.carpetas.find((x) => x.id === m![1]);
      if (!c || !this.puede(actor, 'ver', c.id)) return noEncontrado('La carpeta no existe');
      if (!this.puede(actor, 'gestionar', c.id)) return prohibido();
      if (method === 'GET' && !m[3]) return this.listarPrivilegios(c);
      if (method === 'PUT' && !m[3]) return this.asignarPrivilegio(c, body as Record<string, unknown>);
      if (method === 'DELETE' && m[3]) return this.retirarPrivilegio(c, m[3]);
    }
    m = route.match(/^\/docs\/carpetas\/([^/]+)(\/(restaurar|eliminar))?$/);
    if (m) {
      const c = this.carpetas.find((x) => x.id === m![1]);
      if (!c || !this.puede(actor, 'ver', c.id)) return noEncontrado('La carpeta no existe');
      const accion = m[3];
      if (method === 'GET' && !accion) return this.fichaCarpeta(c, actor);
      if (method === 'PATCH' && !accion) return this.modificarCarpeta(c, body as { nombre?: string }, actor);
      if (method === 'DELETE' && !accion) return this.carpetaAPapelera(c, actor);
      if (method === 'POST' && accion === 'restaurar') return this.restaurar(c, actor, 'gestionar');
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
      const dept = d.carpeta_id;
      const sub = m[3];
      if (!sub && method === 'GET') return { status: 200, body: this.ficha(d, actor) };
      if (!sub && method === 'PATCH') return this.modificarDoc(d, body as Record<string, unknown>, actor);
      if (!sub && method === 'DELETE') {
        if (!this.puede(actor, 'dar_baja', dept)) return prohibido();
        if (!this.puedeTocar(d, actor)) return prohibido(AJENO);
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

  /** Nivel del actor en la carpeta (RF-149), con la regla del servidor. */
  private nivel(actor: ActorDocs, carpetaId: string | null | undefined): Nivel {
    return nivelEn(actor, carpetaId, (id) => this.carpetas.find((x) => x.id === id)?.carpeta_padre_id, this.privilegios);
  }

  private puede(actor: ActorDocs, accion: AccionDoc, carpetaId: string | null | undefined): boolean {
    return puedeDoc({ ...actor, fullName: '', email: '', department: null, mustChangePassword: false }, accion, this.nivel(actor, carpetaId));
  }

  /** Renombrar, mover o mandar a la papelera: propietario, quien gestiona la carpeta o administración (hoja, bloque 3). */
  private puedeTocar(d: DocumentoMock, actor: ActorDocs): boolean {
    const propietario = d.propietario_id ?? d.creado_por ?? null;
    return propietario === actor.id || esAdministracion(actor) || this.nivel(actor, d.carpeta_id) === 'gestionar';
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
    if (!this.puede(actor, 'ver', d.carpeta_id)) return false;
    if (!d.sensible || actor.isSuperAdmin || actor.roles.includes('ADMIN')) return true;
    return actor.roleAssignments.some((a) => a.department === dept);
  }

  // ------------------------------------------------------------------ Carpetas

  private conDept(c: CarpetaMock, actor: ActorDocs): Carpeta {
    return { ...c, departamento: this.deptCarpeta(c.id), nivel: this.nivel(actor, c.id) };
  }

  /** Sin carpeta: las de primer nivel que ve (las visibles cuya carpeta padre no lo es; RF-149). */
  private listarCarpetas(padre: string | null, actor: ActorDocs): MockResult {
    if (padre) {
      const p = this.carpetas.find((x) => x.id === padre);
      if (!p || !this.puede(actor, 'ver', p.id)) return noEncontrado('La carpeta no existe');
    }
    const ve = (id: string | null | undefined) => !!id && this.puede(actor, 'ver', id);
    const lista = this.carpetas
      .filter((c) => c.estado === 'activa' && ve(c.id) && (padre ? c.carpeta_padre_id === padre : !ve(c.carpeta_padre_id)))
      .map((c) => this.conDept(c, actor))
      .sort((a, b) => a.nombre.localeCompare(b.nombre, 'es'));
    return { status: 200, body: lista };
  }

  private fichaCarpeta(c: CarpetaMock, actor: ActorDocs): MockResult {
    const ruta: { id: string; nombre: string }[] = [];
    let x: CarpetaMock | undefined = c;
    // La ruta empieza en la primera carpeta que ve: de las de arriba, ni el nombre (RF-149).
    while (x && this.puede(actor, 'ver', x.id)) {
      ruta.unshift({ id: x.id, nombre: x.nombre });
      x = this.carpetas.find((y) => y.id === x!.carpeta_padre_id);
    }
    return {
      status: 200,
      body: {
        ...this.conDept(c, actor), ruta,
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
      const p = this.carpetas.find((x) => x.id === padre && x.estado === 'activa' && this.puede(actor, 'ver', x.id));
      if (!p) return validacion('carpeta_padre_id', 'la carpeta no existe');
      dept = this.deptCarpeta(p.id);
      if (!this.puede(actor, 'crear', p.id)) return prohibido();
    } else {
      dept = b.departamento ?? null;
      if (!dept) return validacion('departamento', 'es obligatorio en una carpeta raíz');
      if (!DEPARTMENT_NAMES[dept]) return validacion('departamento', 'no existe');
      // Las carpetas raíz solo las crea la administración (RF-149).
      if (!esAdministracion(actor)) return prohibido();
    }
    if (this.carpetas.some((x) => x.estado === 'activa' && (x.carpeta_padre_id ?? null) === padre && x.nombre.toLowerCase() === nombre.toLowerCase() && (padre || x.departamento === dept))) {
      return conflicto('ya hay una carpeta con ese nombre en ese sitio');
    }
    const id = this.nextId();
    this.carpetas.push({ id, nombre, carpeta_padre_id: padre, departamento: padre ? null : dept, estado: 'activa', creado_en: new Date().toISOString() });
    return { status: 201, body: { id } };
  }

  private modificarCarpeta(c: CarpetaMock, b: { nombre?: string }, actor: ActorDocs): MockResult {
    if (!this.puede(actor, 'gestionar', c.id)) return prohibido();
    if (c.zona) return conflicto(ES_DE_ZONA);
    const nombre = (b?.nombre ?? '').trim();
    if (b?.nombre !== undefined && !nombre) return validacion('nombre', 'no puede estar vacío');
    if (nombre) c.nombre = nombre;
    return { status: 204 };
  }

  private carpetaAPapelera(c: CarpetaMock, actor: ActorDocs): MockResult {
    if (!this.puede(actor, 'gestionar', c.id)) return prohibido();
    if (c.zona) return conflicto(ES_DE_ZONA);
    if (c.estado === 'papelera') return conflicto('Ya está en la papelera');
    const llena = this.carpetas.some((x) => x.carpeta_padre_id === c.id && x.estado === 'activa') || this.documentos.some((d) => d.carpeta_id === c.id && d.estado === 'activo');
    if (llena) return conflicto('la carpeta tiene contenido: envíalo antes a la papelera o muévelo');
    c.estado = 'papelera';
    c.en_papelera_desde = new Date().toISOString();
    return { status: 204 };
  }

  private eliminarCarpeta(c: CarpetaMock, actor: ActorDocs): MockResult {
    if (!this.puede(actor, 'eliminar', c.id)) return prohibido();
    if (c.estado !== 'papelera') return conflicto('Solo se elimina lo que está en la papelera');
    if (this.carpetas.some((x) => x.carpeta_padre_id === c.id) || this.documentos.some((d) => d.carpeta_id === c.id)) return conflicto('La carpeta aún contiene elementos');
    this.carpetas = this.carpetas.filter((x) => x !== c);
    return { status: 204 };
  }

  private restaurar(x: CarpetaMock | DocumentoMock, actor: ActorDocs, accion: AccionDoc): MockResult {
    if (!this.puede(actor, accion, 'versiones' in x ? x.carpeta_id : x.id)) return prohibido();
    if (x.estado !== 'papelera') return conflicto('No está en la papelera');
    if (!recuperableHasta(x.en_papelera_desde)) return conflicto('ha vencido el plazo para restaurar');
    if ('versiones' in x) x.estado = 'activo';
    else x.estado = 'activa';
    x.en_papelera_desde = null;
    return { status: 204 };
  }

  // ------------------------------------------------------------------ Documentos

  private listado(d: DocumentoMock, actor: ActorDocs): DocumentoListado {
    const { versiones: _v, vinculos: _l, ...rest } = d;
    const propietario = d.propietario_id ?? d.creado_por ?? null;
    return {
      ...rest, departamento: this.dept(d), nivel: this.nivel(actor, d.carpeta_id), propietario_id: propietario,
      puede_tocar: this.puedeTocar(d, actor), recuperable_hasta: d.estado === 'papelera' ? recuperableHasta(d.en_papelera_desde) : null,
    };
  }

  private ficha(d: DocumentoMock, actor: ActorDocs) {
    return { ...this.listado(d, actor), versiones: d.versiones.map(({ contenido: _c, ...v }) => v), vinculos: d.vinculos };
  }

  private buscar(q: URLSearchParams, actor: ActorDocs): MockResult {
    const carpeta = q.get('carpeta_id');
    const texto = (q.get('buscar') ?? '').trim().toLowerCase();
    const tipo = q.get('tipo_mime') ?? '';
    const estado = q.get('estado') ?? 'activo';
    const dept = q.get('departamento');
    const entidad = q.get('entidad');
    const entidadId = q.get('entidad_id');
    if (carpeta && !this.carpetas.some((c) => c.id === carpeta && this.puede(actor, 'ver', c.id))) return noEncontrado('La carpeta no existe');
    const hits = this.documentos
      .filter((d) => d.estado === estado && this.visible(d, actor))
      .filter((d) => !carpeta || d.carpeta_id === carpeta)
      .filter((d) => !dept || this.dept(d) === dept)
      .filter((d) => !texto || d.nombre.toLowerCase().includes(texto))
      .filter((d) => !tipo || d.tipo_mime.startsWith(tipo))
      .filter((d) => !entidad || d.vinculos.some((v) => v.entidad === entidad && (!entidadId || v.entidad_id === entidadId)))
      .sort((a, b) => a.nombre.localeCompare(b.nombre, 'es'))
      .map((d) => this.listado(d, actor));
    const pagina = Math.max(1, Number(q.get('pagina') ?? 1));
    const tam = Math.min(200, Math.max(1, Number(q.get('tam') ?? 50)));
    return { status: 200, body: { datos: hits.slice((pagina - 1) * tam, pagina * tam), pagina, tam, total: hits.length } };
  }

  private subir(q: URLSearchParams, body: unknown, contentType: string | null, actor: ActorDocs): MockResult {
    const carpeta = this.carpetas.find((c) => c.id === q.get('carpeta_id') && c.estado === 'activa' && this.puede(actor, 'ver', c.id));
    if (!carpeta) return validacion('carpeta_id', 'la carpeta no existe');
    if (!this.puede(actor, 'crear', carpeta.id)) return prohibido();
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
    if (!this.puede(actor, 'modificar', d.carpeta_id)) return prohibido();
    const renombra = b?.['nombre'] !== undefined && String(b['nombre'] ?? '').trim() !== d.nombre;
    const mueve = typeof b?.['carpeta_id'] === 'string' && b['carpeta_id'] !== d.carpeta_id;
    if ((renombra || mueve) && !this.puedeTocar(d, actor)) return prohibido(AJENO);
    if (b?.['nombre'] !== undefined) {
      const nombre = String(b['nombre'] ?? '').trim();
      if (!nombre) return validacion('nombre', 'no puede estar vacío');
      d.nombre = nombre;
    }
    if (typeof b?.['sensible'] === 'boolean') d.sensible = b['sensible'] as boolean;
    if (b?.['propiedades'] !== undefined) d.propiedades = (b['propiedades'] as Record<string, unknown>) ?? null;
    if (typeof b?.['carpeta_id'] === 'string') {
      const destino = this.carpetas.find((c) => c.id === b['carpeta_id'] && c.estado === 'activa' && this.puede(actor, 'ver', c.id));
      if (!destino) return validacion('carpeta_id', 'la carpeta no existe');
      if (!this.puede(actor, 'crear', destino.id)) return prohibido();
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
          .filter((c) => c.estado === 'papelera' && this.puede(actor, 'ver', c.id))
          .map((c) => ({ ...this.conDept(c, actor), recuperable_hasta: recuperableHasta(c.en_papelera_desde) })),
        documentos: this.documentos.filter((d) => d.estado === 'papelera' && this.visible(d, actor)).map((d) => this.listado(d, actor)),
      },
    };
  }

  private vaciar(todo: boolean, actor: ActorDocs): MockResult {
    if (!actor.permissions.includes('docs.documentos_eliminar')) return prohibido();
    const borrable = (estado: string, desde: string | null | undefined, carpetaId: string | null | undefined) =>
      estado === 'papelera' && this.puede(actor, 'eliminar', carpetaId) && (todo || !recuperableHasta(desde));
    const docs = this.documentos.filter((d) => borrable(d.estado, d.en_papelera_desde, d.carpeta_id));
    this.documentos = this.documentos.filter((d) => !docs.includes(d));
    const carpetas = this.carpetas.filter(
      (c) => borrable(c.estado, c.en_papelera_desde, c.id) && !this.carpetas.some((x) => x.carpeta_padre_id === c.id) && !this.documentos.some((d) => d.carpeta_id === c.id),
    );
    this.carpetas = this.carpetas.filter((c) => !carpetas.includes(c));
    return { status: 200, body: { documentos: docs.length, carpetas: carpetas.length } };
  }

  // ------------------------------------------------------------------ Privilegios (RF-149)

  private privilegioApi(p: PrivilegioMock) {
    return {
      id: p.id, carpeta_id: p.carpeta_id, usuario_id: p.usuario_id ?? undefined, rol: p.rol ?? undefined,
      departamento: p.departamento ?? undefined, nivel: p.nivel, creado_en: p.creado_en,
    };
  }

  private listarPrivilegios(c: CarpetaMock): MockResult {
    const arriba: string[] = [];
    let x = this.carpetas.find((y) => y.id === c.carpeta_padre_id);
    while (x) {
      arriba.push(x.id);
      x = this.carpetas.find((y) => y.id === x!.carpeta_padre_id);
    }
    return {
      status: 200,
      body: {
        carpeta_id: c.id,
        propios: this.privilegios.filter((p) => p.carpeta_id === c.id).map((p) => this.privilegioApi(p)),
        heredados: arriba.flatMap((id) => this.privilegios.filter((p) => p.carpeta_id === id).map((p) => this.privilegioApi(p))),
      },
    };
  }

  private asignarPrivilegio(c: CarpetaMock, b: Record<string, unknown>): MockResult {
    const nivel = String(b?.['nivel'] ?? '') as Nivel;
    if (!['oculto', 'leer', 'escribir', 'gestionar'].includes(nivel)) return validacion('nivel', 'debe ser oculto, leer, escribir o gestionar');
    const usuario = String(b?.['usuario_id'] ?? '').trim();
    const rol = String(b?.['rol'] ?? '').trim();
    if (!!usuario === !!rol) return validacion('usuario_id', 'indica un usuario o un rol, no los dos');
    if (usuario && !/^\d+$/.test(usuario)) return validacion('usuario_id', 'debe ser un identificador');
    const departamento = rol ? String(b?.['departamento'] ?? '').trim() || null : null;
    if (departamento && !DEPARTMENT_NAMES[departamento]) return validacion('departamento', 'el departamento no existe');
    const mismo = (p: PrivilegioMock) =>
      p.carpeta_id === c.id && (usuario ? p.usuario_id === usuario : p.rol === rol && (p.departamento ?? null) === departamento);
    const actual = this.privilegios.find(mismo);
    if (actual) {
      actual.nivel = nivel;
      return { status: 200, body: { id: actual.id } };
    }
    const id = this.nextId();
    this.privilegios.push({
      id, carpeta_id: c.id, usuario_id: usuario || null, rol: rol || null, departamento, nivel, creado_en: new Date().toISOString(),
    });
    return { status: 200, body: { id } };
  }

  /** GET /docs/privilegios: los de un usuario o un rol en todo el árbol (solo administración). */
  private privilegiosDe(q: URLSearchParams, actor: ActorDocs): MockResult {
    if (!esAdministracion(actor)) return prohibido();
    const usuario = q.get('usuario_id')?.trim() || null;
    const rol = q.get('rol')?.trim() || null;
    const departamento = q.get('departamento')?.trim() || null;
    if (!!usuario === !!rol) return validacion('usuario_id', 'indica una cuenta (usuario_id) o un rol (rol), no las dos');
    const ruta = (id: string): string => {
      const partes: string[] = [];
      let c = this.carpetas.find((x) => x.id === id);
      let raiz = c;
      while (c) {
        partes.unshift(c.nombre);
        raiz = c;
        c = this.carpetas.find((x) => x.id === c!.carpeta_padre_id);
      }
      if (raiz?.departamento) partes.unshift(raiz.departamento);
      return partes.join(' / ');
    };
    const carpetas = this.carpetas
      .filter((c) => c.estado === 'activa')
      .map((c) => ({ id: c.id, ruta: ruta(c.id) }))
      .sort((a, b) => a.ruta.localeCompare(b.ruta, 'es'));
    const asignaciones = this.privilegios
      .filter((p) => (usuario ? p.usuario_id === usuario : p.rol === rol && (!departamento || p.departamento === departamento)))
      .map((p) => ({ ...this.privilegioApi(p), carpeta_ruta: ruta(p.carpeta_id) }))
      .sort((a, b) => a.carpeta_ruta.localeCompare(b.carpeta_ruta, 'es'));
    return { status: 200, body: { asignaciones, carpetas } };
  }

  private retirarPrivilegio(c: CarpetaMock, id: string): MockResult {
    const antes = this.privilegios.length;
    this.privilegios = this.privilegios.filter((p) => !(p.id === id && p.carpeta_id === c.id));
    return this.privilegios.length < antes ? { status: 204 } : noEncontrado('El privilegio no existe');
  }

  // ------------------------------------------------------------------ Zona del cliente (RF-150, RN-28)

  private carpetaDeZona(zona: ZonaCarpeta, clienteId: string | null): CarpetaMock | undefined {
    return this.carpetas.find((c) => c.zona === zona && (c.cliente_id ?? null) === clienteId);
  }

  private asegurarCarpeta(zona: ZonaCarpeta, clienteId: string | null, padre: string | null, nombre: string): CarpetaMock {
    let c = this.carpetaDeZona(zona, clienteId);
    if (!c) {
      c = { id: this.nextId(), nombre, carpeta_padre_id: padre, departamento: null, zona, cliente_id: clienteId, estado: 'activa', creado_en: new Date().toISOString() };
      this.carpetas.push(c);
    }
    return c;
  }

  /**
   * Al comprar el cliente (21 dic 2026): crea, si falta, la carpeta «Facturas» de su zona y guarda en
   * ella la factura en PDF (ficticia en el simulado). Una factura con el mismo nombre no se repite.
   */
  guardarFacturaDelUsuario(usuarioId: string, nombre: string): void {
    const f = this.fichaDeCliente({ usuarioId });
    if (!f) return;
    const { carpeta } = this.asegurarZona(f);
    const facturas = this.asegurarCarpeta('facturas', f.id, carpeta.id, 'Facturas');
    if (this.documentos.some((d) => d.carpeta_id === facturas.id && d.estado === 'activo' && d.nombre === nombre)) return;
    const contenido = new Blob([pdfMinimo(nombre.replace(/\.pdf$/, ''))], { type: PDF });
    const ahora = new Date().toISOString();
    this.documentos.push({
      id: this.nextId(), nombre, carpeta_id: facturas.id, tipo_mime: PDF, sensible: false, propiedades: null,
      version_actual: 1, tamano_bytes: contenido.size, estado: 'activo', creado_en: ahora, creado_por: null, actualizado_en: null, vinculos: [],
      versiones: [{ numero: 1, tamano_bytes: contenido.size, hash_sha256: fakeHash(nombre + ahora), subido_por: null, comentario: null, creado_en: ahora, contenido }],
    });
  }

  /** Crea, si falta, la zona del cliente: «Clientes y empresas» › «Nombre (CLI-…)» › Privada y Pública. */
  private asegurarZona(f: FichaDeZona): { carpeta: CarpetaMock; privada: CarpetaMock; publica: CarpetaMock } {
    const raiz = this.asegurarCarpeta('clientes', null, null, 'Clientes y empresas');
    const carpeta = this.asegurarCarpeta('cliente', f.id, raiz.id, `${f.nombre} (${f.codigo})`);
    return {
      carpeta,
      privada: this.asegurarCarpeta('privada', f.id, carpeta.id, 'Privada'),
      publica: this.asegurarCarpeta('publica', f.id, carpeta.id, 'Pública'),
    };
  }

  /** La parte pública y sus subcarpetas activas. */
  private carpetasPublicas(publicaId: string): CarpetaDeZona[] {
    const ids = [publicaId];
    for (let i = 0; i < ids.length; i++) {
      for (const c of this.carpetas) if (c.carpeta_padre_id === ids[i] && c.estado === 'activa' && !ids.includes(c.id)) ids.push(c.id);
    }
    return this.carpetas
      .filter((c) => ids.includes(c.id))
      .sort((a, b) => a.nombre.localeCompare(b.nombre, 'es'))
      .map((c) => ({ id: c.id, nombre: c.nombre, carpeta_padre_id: c.id === publicaId ? null : c.carpeta_padre_id }));
  }

  private archivo(d: DocumentoMock): ArchivoDeZona {
    return {
      id: d.id, nombre: d.nombre, carpeta_id: d.carpeta_id ?? '', tipo_mime: d.tipo_mime, tamano_bytes: d.tamano_bytes,
      version_actual: d.version_actual, creado_en: d.creado_en, actualizado_en: d.actualizado_en ?? null,
      cambiable_hasta: new Date(new Date(d.creado_en).getTime() + MINUTOS_ZONA * 60_000).toISOString(),
    };
  }

  private zonaDeCliente(clienteId: string, actor: ActorDocs): MockResult {
    const f = this.fichaDeCliente({ id: clienteId });
    if (!f) return noEncontrado('El cliente no existe');
    const existente = this.carpetaDeZona('cliente', f.id);
    if (existente) {
      if (!this.puede(actor, 'ver', existente.id)) return noEncontrado('La zona de documentos no existe');
    } else {
      const raiz = this.carpetaDeZona('clientes', null);
      if (!esAdministracion(actor) && !(raiz && this.puede(actor, 'crear', raiz.id))) return prohibido();
    }
    const z = this.asegurarZona(f);
    return { status: 200, body: { carpeta_id: z.carpeta.id, privada_id: z.privada.id, publica_id: z.publica.id } };
  }

  private miZona(method: string, route: string, q: URLSearchParams, body: unknown, contentType: string | null, actor: ActorDocs): MockResult | null {
    const f = this.fichaDeCliente({ usuarioId: actor.id });
    if (!f) return noEncontrado('ficha de cliente vinculada a tu cuenta');
    if (!actor.permissions.includes('docs.mi_zona_usar') && !actor.isSuperAdmin) return prohibido();
    const { publica } = this.asegurarZona(f);
    const carpetas = this.carpetasPublicas(publica.id);
    const suyos = () => this.documentos.filter((d) => d.estado === 'activo' && d.creado_por === actor.id && carpetas.some((c) => c.id === d.carpeta_id));
    // Sus facturas (21 dic 2026): las guarda la aplicación al comprar; solo se ven y se descargan.
    const carpetaFacturas = this.carpetaDeZona('facturas', f.id);
    const facturas = () => (carpetaFacturas ? this.documentos.filter((d) => d.estado === 'activo' && d.carpeta_id === carpetaFacturas.id) : []);
    if (route === '/docs/mi-zona' && method === 'GET') {
      const archivos = suyos()
        .sort((a, b) => b.creado_en.localeCompare(a.creado_en))
        .map((d) => this.archivo(d));
      const susFacturas: FacturaDeZona[] = facturas()
        .sort((a, b) => b.creado_en.localeCompare(a.creado_en))
        .map((d) => ({ id: d.id, nombre: d.nombre, tipo_mime: d.tipo_mime, tamano_bytes: d.tamano_bytes, creado_en: d.creado_en }));
      return {
        status: 200,
        body: { publica_id: publica.id, carpetas, archivos, minutos_para_cambiar: MINUTOS_ZONA, facturas_id: carpetaFacturas?.id ?? null, facturas: susFacturas },
      };
    }
    if (route === '/docs/mi-zona/archivos' && method === 'POST') {
      const destino = q.get('carpeta_id') || publica.id;
      if (!carpetas.some((c) => c.id === destino)) return validacion('carpeta_id', 'la carpeta no existe');
      const pedido = (q.get('nombre') ?? '').trim();
      if (!pedido) return validacion('nombre', 'no puede estar vacío');
      const contenido = asBlob(body);
      if (!contenido.size) return validacion('contenido', 'el fichero está vacío');
      const ocupado = (n: string) => this.documentos.some((d) => d.carpeta_id === destino && d.estado === 'activo' && d.nombre.toLowerCase() === n.toLowerCase());
      let nombre = pedido;
      const punto = pedido.lastIndexOf('.');
      const [base, ext] = punto > 0 ? [pedido.slice(0, punto), pedido.slice(punto)] : [pedido, ''];
      for (let n = 2; ocupado(nombre); n++) nombre = `${base} (${n})${ext}`;
      const ahora = new Date().toISOString();
      const id = this.nextId();
      this.documentos.push({
        id, nombre, carpeta_id: destino, tipo_mime: contentType || 'application/octet-stream', sensible: false, propiedades: null,
        version_actual: 1, tamano_bytes: contenido.size, estado: 'activo', creado_en: ahora, creado_por: actor.id, actualizado_en: null, vinculos: [],
        versiones: [{ numero: 1, tamano_bytes: contenido.size, hash_sha256: fakeHash(nombre + ahora), subido_por: actor.id, comentario: 'Subido por el cliente', creado_en: ahora, contenido }],
      });
      return { status: 201, body: { id } };
    }
    const m = route.match(/^\/docs\/mi-zona\/archivos\/([^/]+)(\/contenido)?$/);
    if (!m) return null;
    const factura = facturas().find((x) => x.id === m[1]);
    if (factura) {
      if (m[2] && method === 'GET') return { status: 200, body: factura.versiones.find((v) => v.numero === factura.version_actual)!.contenido };
      return conflicto('las facturas las guarda amaSón: no se pueden cambiar ni borrar');
    }
    const d = suyos().find((x) => x.id === m[1]);
    if (!d) return noEncontrado('El documento no existe');
    if (m[2] && method === 'GET') return { status: 200, body: d.versiones.find((v) => v.numero === d.version_actual)!.contenido };
    // Pasada la media hora, solo un responsable de amaSón (RN-28).
    if (Date.now() > new Date(d.creado_en).getTime() + MINUTOS_ZONA * 60_000) {
      return conflicto(`han pasado más de ${MINUTOS_ZONA} minutos desde que lo subiste: pide el cambio a un responsable de amaSón`);
    }
    const ahora = new Date().toISOString();
    if (!m[2] && method === 'PATCH') {
      const nombre = String((body as { nombre?: string })?.nombre ?? '').trim();
      if (!nombre) return validacion('nombre', 'no puede estar vacío');
      if (this.documentos.some((x) => x !== d && x.carpeta_id === d.carpeta_id && x.estado === 'activo' && x.nombre.toLowerCase() === nombre.toLowerCase())) {
        return conflicto('ese nombre ya está en uso en la carpeta: elige otro');
      }
      d.nombre = nombre;
      d.actualizado_en = ahora;
      return { status: 204 };
    }
    if (m[2] && method === 'PUT') {
      const contenido = asBlob(body);
      if (!contenido.size) return validacion('contenido', 'el fichero está vacío');
      const numero = d.version_actual + 1;
      d.versiones.unshift({ numero, tamano_bytes: contenido.size, hash_sha256: fakeHash(String(contenido.size) + ahora), subido_por: actor.id, comentario: 'Sustituido por el cliente', creado_en: ahora, contenido });
      d.version_actual = numero;
      d.tamano_bytes = contenido.size;
      if (contentType && contentType !== 'application/octet-stream') d.tipo_mime = contentType;
      d.actualizado_en = ahora;
      return { status: 200, body: { numero } };
    }
    if (!m[2] && method === 'DELETE') {
      d.estado = 'papelera';
      d.en_papelera_desde = ahora;
      return { status: 204 };
    }
    return null;
  }

  private nextId(): string {
    return String(++this.seq);
  }
}

const ES_DE_ZONA = 'es una carpeta de las zonas de clientes: no se renombra, ni se mueve, ni va a la papelera';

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

const prohibido = (detalle = 'No tienes permiso para esta acción') => problem(403, 'No tienes permiso para esta acción', 'prohibido', undefined, undefined, detalle);
const noEncontrado = (t: string) => problem(404, t, 'no_encontrado');
const conflicto = (t: string) => problem(409, t, 'conflicto');
const validacion = (campo: string, detalle: string) => problem(422, 'Datos no válidos', 'validacion', { [campo]: [detalle] }, campo);

/** Un PDF de una página con un título, válido para el visor (datos ficticios). */
function pdfMinimo(titulo: string): string {
  const texto = titulo.replace(/[()\\]/g, '');
  const flujo = `BT /F1 20 Tf 60 760 Td (${texto}) Tj ET BT /F1 12 Tf 60 730 Td (Documento ficticio de la demostracion de amaSon.) Tj ET`;
  const objetos = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>',
    `<< /Length ${flujo.length} >>\nstream\n${flujo}\nendstream`,
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>',
  ];
  let pdf = '%PDF-1.4\n';
  const posiciones: number[] = [];
  objetos.forEach((o, i) => {
    posiciones.push(pdf.length);
    pdf += `${i + 1} 0 obj\n${o}\nendobj\n`;
  });
  const xref = pdf.length;
  pdf += `xref\n0 ${objetos.length + 1}\n0000000000 65535 f \n${posiciones.map((p) => `${String(p).padStart(10, '0')} 00000 n \n`).join('')}`;
  pdf += `trailer\n<< /Size ${objetos.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return pdf;
}

const PLANO_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 240" width="800" height="480" font-family="sans-serif" font-size="14">
<rect width="400" height="240" fill="#fff8f1" stroke="#10294d" stroke-width="3"/>
<rect x="20" y="20" width="100" height="160" fill="#e3ecfb" stroke="#10294d"/><text x="70" y="105" text-anchor="middle">Pasillo A</text>
<rect x="150" y="20" width="100" height="160" fill="#e3f5e9" stroke="#10294d"/><text x="200" y="105" text-anchor="middle">Pasillo B</text>
<rect x="280" y="20" width="100" height="160" fill="#fdecec" stroke="#10294d"/><text x="330" y="105" text-anchor="middle">Pasillo C</text>
<rect x="150" y="200" width="100" height="40" fill="#ff9c55"/><text x="200" y="225" text-anchor="middle" fill="#fff">Muelle</text>
</svg>`;
