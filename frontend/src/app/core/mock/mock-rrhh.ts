import type {
  Ausencia,
  AusenciaCalendario,
  Direccion,
  DocumentoEmpleado,
  EmpleadoFicha,
  EstadoAusencia,
  Horario,
  TipoAusencia,
  TipoDocumento,
  Turno,
} from '../../features/rrhh/rrhh.api';
import { DEPARTMENT_NAMES } from '../auth/auth.models';
import { docError } from '../../shared/documento';
import { MockResult, problem } from './mock-backend';

/**
 * Recursos humanos simulados con el contrato del módulo `rrhh` del servidor (/rrhh/...): fichas de
 * empleados, horarios, ausencias, calendario, documentos laborales y «Mi ficha», con las mismas
 * reglas (permisos, alcance por departamento, validaciones, 404/409/422).
 * [PROVISIONAL · PI-112] Datos FICTICIOS (RF-06), en memoria: se reinician al recargar.
 * Las fichas 1 a 5 están enlazadas a las cuentas de la demo (Ernesto, Lucía, Sergio, Nerea y Tomás) y
 * la 14 a la de Irene, la superadministradora.
 */

export interface ActorRrhh {
  id: string;
  permissions: string[];
  isSuperAdmin: boolean;
  roleAssignments: { role: string; department: string | null }[];
}

interface EmpleadoMock extends EmpleadoFicha {
  /** Turnos vigentes y desde cuándo. */
  turnos: Turno[];
  vigente_desde: string | null;
}

interface DocumentoMock extends DocumentoEmpleado {
  empleado_id: string;
  contenido: Blob;
}

const LETRAS = 'TRWAGMYFPDXBNJZSQVHLCKE';
const dni = (n: number): string => `${n}${LETRAS[n % 23]}`;
const DIA = 86_400_000;

/** Fecha AAAA-MM-DD de hoy más `dias`. */
export function hoyMas(dias = 0, desde = new Date()): string {
  return new Date(Date.UTC(desde.getFullYear(), desde.getMonth(), desde.getDate()) + dias * DIA).toISOString().slice(0, 10);
}

function fechaValida(s: unknown): s is string {
  return typeof s === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(s) && !Number.isNaN(Date.parse(`${s}T00:00:00Z`));
}

/** Días de lunes a viernes entre dos fechas, ambas incluidas (como `dominio::dias_laborables`). */
export function diasLaborables(desde: string, hasta: string): number {
  let n = 0;
  for (let t = Date.parse(`${desde}T00:00:00Z`); t <= Date.parse(`${hasta}T00:00:00Z`); t += DIA) {
    const d = new Date(t).getUTCDay();
    if (d !== 0 && d !== 6) n++;
  }
  return n;
}

const minutos = (h: string): number => Number(h.slice(0, 2)) * 60 + Number(h.slice(3, 5));

export function minutosSemanales(turnos: Turno[]): number {
  return turnos.reduce((s, t) => s + minutos(t.hora_fin) - minutos(t.hora_inicio), 0);
}

/** Comprueba los turnos como `dominio::horario`: horas HH:MM, inicio antes que fin, sin solapes, 4 por día. */
export function errorDeTurnos(turnos: unknown): string | null {
  if (!Array.isArray(turnos)) return 'la lista de turnos no es válida';
  const t = turnos as Turno[];
  for (const x of t) {
    if (!Number.isInteger(x.dia_semana) || x.dia_semana < 1 || x.dia_semana > 7) return 'el día de la semana va de 1 (lunes) a 7 (domingo)';
    if (!/^([01]\d|2[0-3]):[0-5]\d$/.test(x.hora_inicio ?? '') || !/^([01]\d|2[0-3]):[0-5]\d$/.test(x.hora_fin ?? '')) return 'las horas van en formato HH:MM';
    if (minutos(x.hora_inicio) >= minutos(x.hora_fin)) return 'cada turno debe empezar antes de acabar';
  }
  for (let d = 1; d <= 7; d++) {
    const del = t.filter((x) => x.dia_semana === d).sort((a, b) => minutos(a.hora_inicio) - minutos(b.hora_inicio));
    if (del.length > 4) return 'como mucho 4 turnos por día';
    for (let i = 1; i < del.length; i++) if (minutos(del[i].hora_inicio) < minutos(del[i - 1].hora_fin)) return 'hay turnos que se solapan';
  }
  return null;
}

const semana = (inicio: string, fin: string, dias = [1, 2, 3, 4, 5]): Turno[] => dias.map((d) => ({ dia_semana: d, hora_inicio: inicio, hora_fin: fin }));
const partido = (): Turno[] => [...semana('08:00', '14:00'), ...semana('16:00', '18:00', [1, 2, 3, 4])];

function dir(linea1: string, cp: string, localidad = 'Sevilla'): Direccion {
  return { linea1, linea2: null, codigo_postal: cp, localidad, provincia: 'Sevilla', pais: 'ES' };
}

function emp(
  id: number, nombre: string, apellidos: string, dep: string, puesto: string, extra: Partial<EmpleadoMock> = {},
): EmpleadoMock {
  const login = `${nombre}.${apellidos.split(' ')[0]}`.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '');
  return {
    id: String(id), codigo: `EMP-${String(id).padStart(6, '0')}`, nombre, apellidos,
    documento_identidad: dni(30_000_000 + id * 7919), email_corporativo: `${login}@amason.es`,
    telefono: `6${String(10_000_000 + id * 4_321_987).slice(-8)}`, direccion: dir(`Calle Ficticia ${id * 3}`, `410${String(id).padStart(2, '0')}`),
    departamento: dep, departamento_nombre: DEPARTMENT_NAMES[dep] ?? dep, sector: null, puesto, es_repartidor: false,
    permiso_conducir: null, usuario_id: null, estado: 'alta', fecha_alta: '2024-03-01', fecha_baja: null, motivo_baja: null,
    turnos: semana('08:00', '15:00'), vigente_desde: '2026-01-01', ...extra,
  };
}

function seedEmpleados(): EmpleadoMock[] {
  return [
    emp(1, 'Ernesto', 'Cazzo Ruiz', 'ADM', 'Administración general', { usuario_id: '2', fecha_alta: '2021-09-01' }),
    emp(2, 'Lucía', 'Moreno Prieto', 'ALM', 'Jefa de almacén', { usuario_id: '3', turnos: semana('07:00', '15:00'), fecha_alta: '2022-02-14' }),
    emp(3, 'Sergio', 'Pardo Lozano', 'LOG', 'Repartidor', { usuario_id: '4', es_repartidor: true, permiso_conducir: 'B', sector: 'Reparto', turnos: partido() }),
    emp(4, 'Nerea', 'Castro Gil', 'LOG', 'Técnica de logística', { usuario_id: '5' }),
    emp(5, 'Tomás', 'León Vega', 'ALM', 'Mozo de almacén', { usuario_id: '6', estado: 'baja', fecha_baja: '2026-11-30', motivo_baja: 'Fin de contrato', turnos: semana('07:00', '15:00') }),
    emp(6, 'Andrea', 'Ruiz Campos', 'LOG', 'Repartidora', { es_repartidor: true, permiso_conducir: 'C1', sector: 'Reparto', turnos: partido() }),
    emp(7, 'Javier', 'Ortega Molina', 'LOG', 'Repartidor', { es_repartidor: true, permiso_conducir: 'B', sector: 'Reparto', turnos: partido() }),
    emp(8, 'Carmen', 'Núñez Vidal', 'VENT', 'Comercial'),
    emp(9, 'Pablo', 'Serrano Díaz', 'COMP', 'Técnico de compras'),
    emp(10, 'Marta', 'Gil Herrera', 'CONT', 'Contable'),
    emp(11, 'Rosa', 'Delgado Peña', 'ALM', 'Mozo de almacén', { turnos: semana('14:00', '22:00') }),
    emp(12, 'Hugo', 'Ramos Ferrer', 'LOG', 'Repartidor', { es_repartidor: true, permiso_conducir: 'B', sector: 'Reparto', turnos: partido() }),
    emp(13, 'Elena', 'Vázquez Soler', 'ADM', 'Técnica de recursos humanos'),
    // La superadministradora también tiene ficha (y furgoneta de ejemplo en flota) para que «Mi ficha»
    // y «Mi vehículo» no salgan vacíos al entrar con ella.
    emp(14, 'Irene', 'Vidal Soto', 'ADM', 'Dirección general', { usuario_id: '1', es_repartidor: true, permiso_conducir: 'B', fecha_alta: '2020-01-13' }),
  ];
}

function seedAusencias(empleados: EmpleadoMock[], hoy: Date): Ausencia[] {
  const a = (id: number, empId: number, tipo: TipoAusencia, desde: number, hasta: number, estado: EstadoAusencia, pedida: boolean): Ausencia => {
    const e = empleados.find((x) => x.id === String(empId))!;
    const d = hoyMas(desde, hoy);
    const h = hoyMas(hasta, hoy);
    return {
      id: String(id), empleado_id: e.id, empleado_codigo: e.codigo, empleado_nombre: e.nombre, empleado_apellidos: e.apellidos,
      departamento: e.departamento, tipo, desde: d, hasta: h, estado, resuelta_por: estado === 'solicitada' ? null : 'Ernesto Cazzo Ruiz',
      dias_laborables: diasLaborables(d, h), registrada_en: new Date(hoy.getTime() - 5 * DIA).toISOString(), pedida_por_el_empleado: pedida,
    };
  };
  return [
    a(1, 3, 'vacaciones', 10, 14, 'aprobada', true),
    a(2, 6, 'baja_medica', -2, 3, 'aprobada', false),
    a(3, 7, 'vacaciones', 20, 24, 'solicitada', true),
    a(4, 8, 'permiso', 5, 5, 'solicitada', true),
    a(5, 2, 'vacaciones', -30, -26, 'aprobada', true),
    a(6, 4, 'vacaciones', 8, 9, 'rechazada', true),
    a(7, 11, 'vacaciones', 1, 2, 'aprobada', true),
  ];
}

function seedDocumentos(): DocumentoMock[] {
  const d = (id: number, empleado: string, tipo: TipoDocumento, nombre: string, periodo: string | null, texto: string): DocumentoMock => {
    const contenido = new Blob([texto], { type: 'text/plain' });
    return {
      documento_id: String(900 + id), empleado_id: empleado, tipo, periodo, descripcion: null, nombre, tipo_mime: 'text/plain',
      tamano_bytes: contenido.size, archivado_en: '2026-12-01T09:00:00Z', contenido,
    };
  };
  return [
    d(1, '3', 'contrato', 'Contrato Sergio Pardo.txt', null, 'Contrato ficticio de la demostración. [PROVISIONAL · PI-112]'),
    d(2, '3', 'nomina', 'Nómina 2026-11 Sergio Pardo.txt', '2026-11', 'Nómina ficticia de noviembre de 2026.'),
    d(3, '1', 'contrato', 'Contrato Ernesto Cazzo.txt', null, 'Contrato ficticio de la demostración.'),
  ];
}

const prohibido = (permiso: string) => problem(403, 'No tienes permiso para esta acción', 'prohibido', undefined, undefined, `falta el permiso ${permiso}`);
const noEncontrado = (que: string) => problem(404, 'No se ha encontrado', 'no_encontrado', undefined, undefined, `no encontrado: ${que}`);
const conflicto = (detalle: string) => problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, detalle);
const validacion = (campo: string, detalle: string) =>
  problem(422, 'Revisa los datos del formulario', 'validacion', { [campo]: [`dato no válido en «${campo}»: ${detalle}`] }, campo, `dato no válido en «${campo}»: ${detalle}`);

function pagina<T>(todos: T[], q: URLSearchParams): MockResult {
  const p = Number(q.get('pagina') ?? 1);
  const tam = Number(q.get('tam') ?? 50);
  if (!Number.isInteger(p) || p < 1) return validacion('pagina', 'empieza en 1');
  if (!Number.isInteger(tam) || tam < 1 || tam > 200) return validacion('tam', 'va de 1 a 200');
  return { status: 200, body: { datos: todos.slice((p - 1) * tam, p * tam), pagina: p, tam, total: todos.length } };
}

const texto = (v: unknown): string => (typeof v === 'string' ? v.trim() : '');

/** Datos de un empleado que usa flota, sin datos sensibles (como `rrhh::interfaz::EmpleadoBreve`). */
export interface EmpleadoBreve {
  id: string;
  codigo: string;
  nombre_completo: string;
  es_repartidor: boolean;
  permiso_conducir: string | null;
  usuario_id: string | null;
  de_alta: boolean;
}

export class MockRrhh {
  private empleados: EmpleadoMock[] = seedEmpleados();
  private ausencias: Ausencia[] = seedAusencias(this.empleados, new Date());
  private documentos: DocumentoMock[] = seedDocumentos();

  reset(): void {
    this.empleados = seedEmpleados();
    this.ausencias = seedAusencias(this.empleados, new Date());
    this.documentos = seedDocumentos();
  }

  /** Atiende /rrhh/...; null si la ruta no es de este módulo. */
  handle(method: string, route: string, q: URLSearchParams, body: unknown, actor: ActorRrhh, nombreActor = ''): MockResult | null {
    if (!route.startsWith('/rrhh/')) return null;
    const b = (body ?? {}) as Record<string, unknown>;
    let m: RegExpMatchArray | null;

    if (route === '/rrhh/empleados') {
      if (method === 'GET') return this.listarEmpleados(q, actor);
      if (method === 'POST') return this.crear(b, actor);
    }
    if ((m = route.match(/^\/rrhh\/empleados\/([^/]+)$/))) {
      if (method === 'GET') return this.ficha(m[1], actor);
      if (method === 'PATCH') return this.modificar(m[1], b, actor);
      if (method === 'DELETE') return this.baja(m[1], q.get('motivo') ?? '', actor);
    }
    if ((m = route.match(/^\/rrhh\/empleados\/([^/]+)\/(reactivar|eliminar)$/)) && method === 'POST') {
      return m[2] === 'reactivar' ? this.reactivar(m[1], actor) : this.eliminar(m[1], actor);
    }
    if ((m = route.match(/^\/rrhh\/empleados\/([^/]+)\/horario$/))) {
      if (method === 'GET') return this.horarioDe(m[1], actor);
      if (method === 'PUT') return this.cambiarHorario(m[1], b, actor);
    }
    if ((m = route.match(/^\/rrhh\/empleados\/([^/]+)\/documentos$/))) {
      if (method === 'GET') return this.documentosDe(m[1], actor);
      if (method === 'POST') return this.archivar(m[1], q, body, actor);
    }
    if ((m = route.match(/^\/rrhh\/empleados\/([^/]+)\/documentos\/([^/]+)\/contenido$/)) && method === 'GET') {
      return this.descargar(m[1], m[2], actor);
    }
    if (route === '/rrhh/horarios' && method === 'GET') return this.horarios(q, actor);
    if (route === '/rrhh/calendario' && method === 'GET') return this.calendario(q, actor);
    if (route === '/rrhh/ausencias') {
      if (method === 'GET') return this.listarAusencias(q, actor);
      if (method === 'POST') return this.registrar(b, actor, nombreActor);
    }
    if ((m = route.match(/^\/rrhh\/ausencias\/([^/]+)$/)) && method === 'DELETE') return this.anular(m[1], actor);
    if ((m = route.match(/^\/rrhh\/ausencias\/([^/]+)\/(aprobar|rechazar)$/)) && method === 'POST') {
      return this.resolver(m[1], m[2] === 'aprobar' ? 'aprobada' : 'rechazada', actor, nombreActor);
    }
    if (route === '/rrhh/mi-ficha' && method === 'GET') return this.miFicha(actor);
    if (route === '/rrhh/mi-ficha/ausencias' && method === 'POST') return this.solicitar(b, actor);
    if ((m = route.match(/^\/rrhh\/mi-ficha\/ausencias\/([^/]+)$/)) && method === 'DELETE') return this.retirar(m[1], actor);
    return noEncontrado('ruta');
  }

  // ---------- Alcance (§8.1): administración todo, el jefe lo de su departamento ----------

  /** Departamentos que el actor puede ver con `permiso`; null = todos; [] = ninguno. */
  private alcance(actor: ActorRrhh, permiso: string): string[] | null {
    if (actor.isSuperAdmin) return null;
    if (!actor.permissions.includes(permiso)) return [];
    // Administración tiene los permisos de RR. HH. con ámbito «todos»; el jefe, «propio» (catalogo.rs).
    if (actor.roleAssignments.some((r) => r.role === 'ADMIN')) return null;
    return actor.roleAssignments.filter((r) => r.role === 'JEFE_DEPTO' && r.department).map((r) => r.department!);
  }

  private puede(actor: ActorRrhh, permiso: string, dep: string): boolean {
    const a = this.alcance(actor, permiso);
    return a === null || a.includes(dep);
  }

  private empleado(id: string): EmpleadoMock | undefined {
    return this.empleados.find((e) => e.id === id);
  }

  private publico(e: EmpleadoMock): EmpleadoFicha {
    const { turnos: _t, vigente_desde: _v, ...f } = e;
    return { ...f };
  }

  // ---------- Empleados ----------

  private listarEmpleados(q: URLSearchParams, actor: ActorRrhh): MockResult {
    const a = this.alcance(actor, 'rrhh.empleados_ver');
    if (a !== null && !a.length) return prohibido('rrhh.empleados_ver');
    const estado = q.get('estado');
    if (estado && estado !== 'alta' && estado !== 'baja') return problem(400, 'Petición no válida', 'consulta_no_valida');
    const buscar = (q.get('buscar') ?? '').trim().toLowerCase();
    const dep = q.get('departamento');
    const rep = q.get('es_repartidor');
    const usuario = q.get('usuario_id');
    if (usuario !== null && !/^\d+$/.test(usuario)) return validacion('usuario_id', 'debe ser el identificador de una cuenta');
    const lista = this.empleados
      .filter((e) => usuario === null || e.usuario_id === usuario)
      .filter((e) => a === null || a.includes(e.departamento))
      .filter((e) => !dep || e.departamento === dep)
      .filter((e) => !estado || e.estado === estado)
      .filter((e) => rep === null || String(e.es_repartidor) === rep)
      .filter((e) => !buscar || `${e.codigo} ${e.nombre} ${e.apellidos} ${e.email_corporativo} ${e.documento_identidad}`.toLowerCase().includes(buscar))
      .sort((x, y) => `${x.apellidos} ${x.nombre}`.localeCompare(`${y.apellidos} ${y.nombre}`, 'es'))
      .map((e) => {
        const { documento_identidad: _d, direccion: _dir, permiso_conducir: _p, fecha_alta: _fa, fecha_baja: _fb, motivo_baja: _mb, ...l } = this.publico(e);
        return l;
      });
    return pagina(lista, q);
  }

  private ficha(id: string, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.empleados_ver', e.departamento)) return prohibido('rrhh.empleados_ver');
    return { status: 200, body: this.publico(e) };
  }

  /** Valida los datos como el servidor; devuelve el error o null. */
  private validar(d: Record<string, unknown>, parcial: boolean, actual?: EmpleadoMock): MockResult | null {
    const obligatorio = (k: string) => !parcial || k in d;
    for (const k of ['nombre', 'apellidos']) if (obligatorio(k) && !texto(d[k])) return validacion(k, 'no puede estar vacío');
    if (obligatorio('documento_identidad')) {
      const doc = texto(d['documento_identidad']).toUpperCase();
      const tipo = /^[XYZ]/.test(doc) ? 'nie' : 'dni';
      if (docError(tipo, doc)) return validacion('documento_identidad', 'debe ser un DNI o NIE con su letra correcta');
    }
    if (obligatorio('email_corporativo') && !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(texto(d['email_corporativo']))) return validacion('email_corporativo', 'no es un correo válido');
    if (obligatorio('telefono') && !/^\+?\d{9,15}$/.test(texto(d['telefono']).replace(/\s/g, ''))) return validacion('telefono', 'debe tener de 9 a 15 cifras');
    if (obligatorio('departamento') && !DEPARTMENT_NAMES[texto(d['departamento'])]) return validacion('departamento', 'no existe ese departamento');
    if (obligatorio('direccion')) {
      const dir = (d['direccion'] ?? {}) as Record<string, unknown>;
      if (!texto(dir['linea1'])) return validacion('linea1', 'no puede estar vacío');
      if (!/^\d{5}$/.test(texto(dir['codigo_postal']))) return validacion('codigo_postal', 'debe tener 5 cifras');
      if (!texto(dir['localidad'])) return validacion('localidad', 'no puede estar vacío');
      if (!texto(dir['provincia'])) return validacion('provincia', 'no puede estar vacío');
    }
    const repartidor = 'es_repartidor' in d ? d['es_repartidor'] === true : actual?.es_repartidor ?? false;
    const permiso = 'permiso_conducir' in d ? texto(d['permiso_conducir']) : actual?.permiso_conducir ?? '';
    if (repartidor && !permiso) return validacion('permiso_conducir', 'un repartidor necesita el permiso de conducir');
    if (permiso && !/^(AM|A1|A2|A|B|BE|C1|C1E|C|CE|D1|D1E|D|DE)(,\s*(AM|A1|A2|A|B|BE|C1|C1E|C|CE|D1|D1E|D|DE))*$/i.test(permiso)) {
      return validacion('permiso_conducir', 'clases de permiso separadas por comas, por ejemplo «B, C1»');
    }
    return null;
  }

  private duplicado(d: Record<string, unknown>, salvo?: string): MockResult | null {
    const doc = texto(d['documento_identidad']).toUpperCase();
    const email = texto(d['email_corporativo']).toLowerCase();
    const usuario = texto(d['usuario_id']);
    for (const e of this.empleados) {
      if (e.id === salvo) continue;
      if (doc && e.documento_identidad === doc) return conflicto('ya hay una ficha con ese documento de identidad');
      if (email && e.email_corporativo.toLowerCase() === email) return conflicto('ya hay una ficha con ese correo corporativo');
      if (usuario && e.usuario_id === usuario) return conflicto('esa cuenta ya está enlazada a otra ficha');
    }
    return null;
  }

  private crear(d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'rrhh.empleados_crear', texto(d['departamento']) || 'ADM')) return prohibido('rrhh.empleados_crear');
    const err = this.validar(d, false) ?? this.duplicado(d);
    if (err) return err;
    const id = String(this.empleados.reduce((m, e) => Math.max(m, Number(e.id)), 0) + 1);
    const dep = texto(d['departamento']);
    const dir = d['direccion'] as Direccion;
    const e: EmpleadoMock = {
      id, codigo: `EMP-${id.padStart(6, '0')}`, nombre: texto(d['nombre']), apellidos: texto(d['apellidos']),
      documento_identidad: texto(d['documento_identidad']).toUpperCase(), email_corporativo: texto(d['email_corporativo']),
      telefono: texto(d['telefono']).replace(/\s/g, ''), direccion: { ...dir, linea2: dir.linea2 || null, pais: dir.pais || 'ES' },
      departamento: dep, departamento_nombre: DEPARTMENT_NAMES[dep], sector: texto(d['sector']) || null, puesto: texto(d['puesto']) || null,
      es_repartidor: d['es_repartidor'] === true, permiso_conducir: texto(d['permiso_conducir']).toUpperCase() || null,
      usuario_id: texto(d['usuario_id']) || null, estado: 'alta', fecha_alta: hoyMas(0), fecha_baja: null, motivo_baja: null,
      turnos: [], vigente_desde: null,
    };
    this.empleados.push(e);
    return { status: 201, body: { id: e.id, codigo: e.codigo } };
  }

  private modificar(id: string, d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.empleados_modificar', e.departamento)) return prohibido('rrhh.empleados_modificar');
    if ('departamento' in d && !this.puede(actor, 'rrhh.empleados_modificar', texto(d['departamento']))) return prohibido('rrhh.empleados_modificar');
    if (e.estado === 'baja') return conflicto('la ficha está de baja: reactívala antes de modificarla');
    const err = this.validar(d, true, e) ?? this.duplicado(d, e.id);
    if (err) return err;
    for (const k of ['nombre', 'apellidos', 'email_corporativo', 'telefono'] as const) if (k in d) e[k] = texto(d[k]);
    if ('documento_identidad' in d) e.documento_identidad = texto(d['documento_identidad']).toUpperCase();
    if ('departamento' in d) {
      e.departamento = texto(d['departamento']);
      e.departamento_nombre = DEPARTMENT_NAMES[e.departamento];
    }
    for (const k of ['sector', 'puesto', 'usuario_id'] as const) if (k in d) e[k] = texto(d[k]) || null;
    if ('permiso_conducir' in d) e.permiso_conducir = texto(d['permiso_conducir']).toUpperCase() || null;
    if ('es_repartidor' in d) e.es_repartidor = d['es_repartidor'] === true;
    if ('direccion' in d) e.direccion = d['direccion'] as Direccion;
    return { status: 204 };
  }

  private baja(id: string, motivo: string, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.empleados_dar_baja', e.departamento)) return prohibido('rrhh.empleados_dar_baja');
    if (motivo.trim().length > 255) return validacion('motivo', 'como mucho 255 caracteres');
    if (e.estado === 'baja') return conflicto('la ficha ya está de baja');
    Object.assign(e, { estado: 'baja', fecha_baja: hoyMas(0), motivo_baja: motivo.trim() || null });
    return { status: 204 };
  }

  private reactivar(id: string, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.empleados_dar_baja', e.departamento)) return prohibido('rrhh.empleados_dar_baja');
    if (e.estado === 'alta') return conflicto('la ficha ya está de alta');
    Object.assign(e, { estado: 'alta', fecha_baja: null, motivo_baja: null });
    return { status: 204 };
  }

  private eliminar(id: string, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.empleados_eliminar', e.departamento)) return prohibido('rrhh.empleados_eliminar');
    if (e.estado !== 'baja') return conflicto('solo se elimina una ficha que ya está de baja');
    if (this.documentos.some((d) => d.empleado_id === id)) return conflicto('la ficha tiene documentos archivados y no se puede eliminar (RNF-08)');
    this.empleados = this.empleados.filter((x) => x !== e);
    this.ausencias = this.ausencias.filter((a) => a.empleado_id !== id);
    return { status: 204 };
  }

  // ---------- Horarios y calendario ----------

  private horarioApi(e: EmpleadoMock, fecha = hoyMas(0)): Horario {
    const vigente = !e.vigente_desde || e.vigente_desde <= fecha;
    const turnos = vigente ? [...e.turnos].sort((a, b) => a.dia_semana - b.dia_semana || a.hora_inicio.localeCompare(b.hora_inicio)) : [];
    return {
      empleado_id: e.id, codigo: e.codigo, nombre: e.nombre, apellidos: e.apellidos, departamento: e.departamento, fecha,
      vigente_desde: vigente ? e.vigente_desde : null, turnos, minutos_semanales: minutosSemanales(turnos),
    };
  }

  private horarios(q: URLSearchParams, actor: ActorRrhh): MockResult {
    const a = this.alcance(actor, 'rrhh.horarios_ver');
    if (a !== null && !a.length) return prohibido('rrhh.horarios_ver');
    const fecha = q.get('fecha') ?? hoyMas(0);
    if (!fechaValida(fecha)) return validacion('fecha', 'formato AAAA-MM-DD');
    const dep = q.get('departamento');
    const lista = this.empleados
      .filter((e) => e.estado === 'alta' && (a === null || a.includes(e.departamento)) && (!dep || e.departamento === dep))
      .sort((x, y) => `${x.apellidos} ${x.nombre}`.localeCompare(`${y.apellidos} ${y.nombre}`, 'es'))
      .map((e) => this.horarioApi(e, fecha));
    return pagina(lista, q);
  }

  private horarioDe(id: string, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.horarios_ver', e.departamento)) return prohibido('rrhh.horarios_ver');
    return { status: 200, body: this.horarioApi(e) };
  }

  private cambiarHorario(id: string, d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.horarios_gestionar', e.departamento)) return prohibido('rrhh.horarios_gestionar');
    if (e.estado === 'baja') return conflicto('la ficha está de baja');
    const desde = d['vigente_desde'];
    if (!fechaValida(desde)) return validacion('vigente_desde', 'formato AAAA-MM-DD');
    if (desde < hoyMas(0)) return validacion('vigente_desde', 'el horario nuevo empieza hoy o más adelante');
    const err = errorDeTurnos(d['turnos']);
    if (err) return validacion('turnos', err);
    e.turnos = (d['turnos'] as Turno[]).map((t) => ({ ...t }));
    e.vigente_desde = desde;
    return { status: 204 };
  }

  private calendario(q: URLSearchParams, actor: ActorRrhh): MockResult {
    const a = this.alcance(actor, 'rrhh.horarios_ver');
    if (a !== null && !a.length) return prohibido('rrhh.horarios_ver');
    const desde = q.get('desde');
    const hasta = q.get('hasta');
    if (!desde || !hasta) return problem(400, 'Petición no válida', 'consulta_no_valida', undefined, undefined, 'Los parámetros de la URL no son válidos: faltan desde y hasta');
    if (!fechaValida(desde)) return validacion('desde', 'formato AAAA-MM-DD');
    if (!fechaValida(hasta) || hasta < desde) return validacion('hasta', 'debe ser igual o posterior a «desde»');
    if ((Date.parse(hasta) - Date.parse(desde)) / DIA > 93) return validacion('hasta', 'como mucho 93 días de una vez');
    const dep = q.get('departamento');
    const datos: AusenciaCalendario[] = this.ausencias
      .filter((x) => x.estado === 'aprobada' && x.desde <= hasta && x.hasta >= desde)
      .filter((x) => (a === null || a.includes(x.departamento)) && (!dep || x.departamento === dep))
      .sort((x, y) => x.desde.localeCompare(y.desde))
      .map((x) => ({
        empleado_id: x.empleado_id, codigo: x.empleado_codigo, nombre: x.empleado_nombre, apellidos: x.empleado_apellidos,
        departamento: x.departamento, desde: x.desde, hasta: x.hasta, tipo: x.tipo === 'vacaciones' ? 'vacaciones' : 'ausencia',
        dias_laborables: x.dias_laborables,
      }));
    return { status: 200, body: { datos } };
  }

  // ---------- Ausencias ----------

  private listarAusencias(q: URLSearchParams, actor: ActorRrhh): MockResult {
    const a = this.alcance(actor, 'rrhh.ausencias_ver');
    if (a !== null && !a.length) return prohibido('rrhh.ausencias_ver');
    const estado = q.get('estado');
    if (estado && !['solicitada', 'aprobada', 'rechazada'].includes(estado)) return problem(400, 'Petición no válida', 'consulta_no_valida');
    const emp = q.get('empleado_id');
    const dep = q.get('departamento');
    const desde = q.get('desde');
    const hasta = q.get('hasta');
    const lista = this.ausencias
      .filter((x) => (a === null || a.includes(x.departamento)) && (!dep || x.departamento === dep))
      .filter((x) => (!emp || x.empleado_id === emp) && (!estado || x.estado === estado))
      .filter((x) => (!desde || x.hasta >= desde) && (!hasta || x.desde <= hasta))
      .sort((x, y) => y.desde.localeCompare(x.desde));
    return pagina(lista, q);
  }

  private nuevaAusencia(e: EmpleadoMock, d: Record<string, unknown>, estado: EstadoAusencia, pedida: boolean, resuelta: string | null): MockResult {
    const tipo = d['tipo'];
    if (!['vacaciones', 'permiso', 'baja_medica', 'otro'].includes(String(tipo))) return validacion('tipo', 'vacaciones, permiso, baja_medica u otro');
    const desde = d['desde'];
    const hasta = d['hasta'];
    if (!fechaValida(desde)) return validacion('desde', 'formato AAAA-MM-DD');
    if (!fechaValida(hasta) || hasta < desde) return validacion('hasta', 'debe ser igual o posterior a «desde»');
    if ((Date.parse(hasta) - Date.parse(desde)) / DIA >= 366) return validacion('hasta', 'como mucho 366 días');
    if (this.ausencias.some((x) => x.empleado_id === e.id && x.estado !== 'rechazada' && x.desde <= hasta && x.hasta >= desde)) {
      return conflicto('ya hay otra ausencia en esas fechas');
    }
    const id = String(this.ausencias.reduce((m, x) => Math.max(m, Number(x.id)), 0) + 1);
    this.ausencias.push({
      id, empleado_id: e.id, empleado_codigo: e.codigo, empleado_nombre: e.nombre, empleado_apellidos: e.apellidos, departamento: e.departamento,
      tipo: tipo as TipoAusencia, desde, hasta, estado, resuelta_por: resuelta, dias_laborables: diasLaborables(desde, hasta),
      registrada_en: new Date().toISOString(), pedida_por_el_empleado: pedida,
    });
    return { status: 201, body: { id } };
  }

  private registrar(d: Record<string, unknown>, actor: ActorRrhh, nombre: string): MockResult {
    const e = this.empleado(texto(d['empleado_id']));
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.ausencias_gestionar', e.departamento)) return prohibido('rrhh.ausencias_gestionar');
    if (e.estado === 'baja') return conflicto('la ficha está de baja');
    return this.nuevaAusencia(e, d, 'aprobada', false, nombre || null);
  }

  private resolver(id: string, estado: EstadoAusencia, actor: ActorRrhh, nombre: string): MockResult {
    const a = this.ausencias.find((x) => x.id === id);
    if (!a) return noEncontrado('ausencia');
    if (!this.puede(actor, 'rrhh.ausencias_gestionar', a.departamento)) return prohibido('rrhh.ausencias_gestionar');
    if (a.estado !== 'solicitada') return conflicto('la solicitud ya está resuelta');
    a.estado = estado;
    a.resuelta_por = nombre || null;
    return { status: 204 };
  }

  private anular(id: string, actor: ActorRrhh): MockResult {
    const a = this.ausencias.find((x) => x.id === id);
    if (!a) return noEncontrado('ausencia');
    if (!this.puede(actor, 'rrhh.ausencias_gestionar', a.departamento)) return prohibido('rrhh.ausencias_gestionar');
    this.ausencias = this.ausencias.filter((x) => x !== a);
    return { status: 204 };
  }

  // ---------- Documentos laborales ----------

  private documentosDe(id: string, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.empleados_ver', e.departamento)) return prohibido('rrhh.empleados_ver');
    const datos = this.documentos.filter((d) => d.empleado_id === id).map(({ contenido: _c, empleado_id: _e, ...d }) => d);
    return { status: 200, body: { datos } };
  }

  private archivar(id: string, q: URLSearchParams, body: unknown, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.empleados_modificar', e.departamento)) return prohibido('rrhh.empleados_modificar');
    const tipo = q.get('tipo');
    if (!['contrato', 'nomina', 'otro'].includes(tipo ?? '')) return validacion('tipo', 'contrato, nomina u otro');
    const nombre = (q.get('nombre') ?? '').trim();
    if (!nombre) return validacion('nombre', 'no puede estar vacío');
    const periodo = q.get('periodo')?.trim() || null;
    if (tipo === 'nomina' && !periodo) return validacion('periodo', 'una nómina necesita su mes (AAAA-MM)');
    if (periodo && !/^\d{4}-(0[1-9]|1[0-2])$/.test(periodo)) return validacion('periodo', 'formato AAAA-MM');
    const contenido = body instanceof Blob ? body : new Blob([typeof body === 'string' ? body : '']);
    if (!contenido.size) return validacion('fichero', 'el fichero está vacío');
    const docId = String(this.documentos.reduce((m, d) => Math.max(m, Number(d.documento_id)), 900) + 1);
    this.documentos.push({
      documento_id: docId, empleado_id: id, tipo: tipo as TipoDocumento, periodo, descripcion: q.get('descripcion')?.trim() || null, nombre,
      tipo_mime: contenido.type || 'application/octet-stream', tamano_bytes: contenido.size, archivado_en: new Date().toISOString(), contenido,
    });
    return { status: 201, body: { id: docId } };
  }

  private descargar(id: string, docId: string, actor: ActorRrhh): MockResult {
    const e = this.empleado(id);
    if (!e) return noEncontrado('empleado');
    if (!this.puede(actor, 'rrhh.empleados_ver', e.departamento)) return prohibido('rrhh.empleados_ver');
    const d = this.documentos.find((x) => x.empleado_id === id && x.documento_id === docId);
    if (!d) return noEncontrado('documento');
    return { status: 200, body: d.contenido };
  }

  // ---------- Para flota (como `rrhh::interfaz`): sin permisos ni datos sensibles ----------

  private breveDe(e: EmpleadoMock): EmpleadoBreve {
    return {
      id: e.id, codigo: e.codigo, nombre_completo: `${e.nombre} ${e.apellidos}`, es_repartidor: e.es_repartidor,
      permiso_conducir: e.permiso_conducir ?? null, usuario_id: e.usuario_id ?? null, de_alta: e.estado === 'alta',
    };
  }

  breve(id: string): EmpleadoBreve | null {
    const e = this.empleado(id);
    return e ? this.breveDe(e) : null;
  }

  deUsuario(usuarioId: string): EmpleadoBreve | null {
    const e = this.empleados.find((x) => x.usuario_id === usuarioId);
    return e ? this.breveDe(e) : null;
  }

  repartidoresDeAlta(): EmpleadoBreve[] {
    return this.empleados
      .filter((e) => e.es_repartidor && e.estado === 'alta')
      .sort((x, y) => `${x.apellidos} ${x.nombre}`.localeCompare(`${y.apellidos} ${y.nombre}`, 'es'))
      .map((e) => this.breveDe(e));
  }

  /** Tiene una ausencia aprobada ese día (sin decir de qué tipo). */
  ausente(empleadoId: string, fecha: string): boolean {
    return this.ausencias.some((a) => a.empleado_id === empleadoId && a.estado === 'aprobada' && a.desde <= fecha && fecha <= a.hasta);
  }

  // ---------- Mi ficha ----------

  private mia(actor: ActorRrhh): EmpleadoMock | undefined {
    return this.empleados.find((e) => e.usuario_id === actor.id);
  }

  private miFicha(actor: ActorRrhh): MockResult {
    if (!actor.isSuperAdmin && !actor.permissions.includes('rrhh.mi_ficha_ver')) return prohibido('rrhh.mi_ficha_ver');
    const e = this.mia(actor);
    if (!e) return noEncontrado('ficha de empleado enlazada a tu cuenta');
    const anio = new Date().getFullYear();
    const ausencias = this.ausencias
      .filter((a) => a.empleado_id === e.id && Number(a.hasta.slice(0, 4)) >= anio && Number(a.desde.slice(0, 4)) <= anio + 1)
      .sort((x, y) => x.desde.localeCompare(y.desde));
    const dias = ausencias
      .filter((a) => a.tipo === 'vacaciones' && a.estado === 'aprobada')
      .reduce((s, a) => {
        const d = a.desde < `${anio}-01-01` ? `${anio}-01-01` : a.desde;
        const h = a.hasta > `${anio}-12-31` ? `${anio}-12-31` : a.hasta;
        return d <= h ? s + diasLaborables(d, h) : s;
      }, 0);
    return { status: 200, body: { empleado: this.publico(e), horario: this.horarioApi(e), ausencias, dias_vacaciones_anio: dias } };
  }

  private solicitar(d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    if (!actor.isSuperAdmin && !actor.permissions.includes('rrhh.mis_ausencias_solicitar')) return prohibido('rrhh.mis_ausencias_solicitar');
    const e = this.mia(actor);
    if (!e) return noEncontrado('ficha de empleado enlazada a tu cuenta');
    if (e.estado === 'baja') return conflicto('tu ficha está de baja');
    if (fechaValida(d['desde']) && d['desde'] < hoyMas(0)) return validacion('desde', 'se piden días de hoy en adelante');
    return this.nuevaAusencia(e, d, 'solicitada', true, null);
  }

  private retirar(id: string, actor: ActorRrhh): MockResult {
    if (!actor.isSuperAdmin && !actor.permissions.includes('rrhh.mis_ausencias_solicitar')) return prohibido('rrhh.mis_ausencias_solicitar');
    const e = this.mia(actor);
    const a = this.ausencias.find((x) => x.id === id && x.empleado_id === e?.id);
    if (!a) return noEncontrado('ausencia');
    if (a.estado !== 'solicitada') return conflicto('solo se retira una solicitud que aún no está resuelta');
    this.ausencias = this.ausencias.filter((x) => x !== a);
    return { status: 204 };
  }
}
