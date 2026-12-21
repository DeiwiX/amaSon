import type {
  Asignacion,
  Base,
  Caracteristica,
  Conductor,
  EstadoFlota,
  Mantenimiento,
  Repartidor,
  Situacion,
  Taller,
  TipoMantenimiento,
  Vehiculo,
} from '../../features/flota/flota.api';
import { MockResult, problem } from './mock-backend';
import { ActorRrhh, MockRrhh, hoyMas } from './mock-rrhh';

/**
 * Flota simulada con el contrato del módulo `flota` del servidor (/flota/...): vehículos (PI-24 a
 * PI-26), talleres, mantenimiento con factura (RF-137), asignaciones a repartidores (RF-36, RN-01) y
 * «Mi vehículo», con las mismas reglas (permisos, alcance de Logística, validaciones, 404/409/422).
 * Los repartidores salen de las fichas de RR. HH. simuladas (`MockRrhh`), como en el servidor.
 * Datos FICTICIOS (RF-06), en memoria: se reinician al recargar.
 */

const LOGISTICA = 'LOG';
const CAPACIDAD_DEFECTO = 500;
const HORA = 3_600_000;

/** Concesiones de `flota/src/catalogo.rs`: permiso → rol → ámbito. */
const CONCESIONES: Record<string, Record<string, 'todos' | 'propio'>> = {
  'flota.vehiculos_ver': { ADMIN: 'todos', JEFE_DEPTO: 'todos', LOGISTICA: 'propio' },
  'flota.vehiculos_crear': { ADMIN: 'todos', JEFE_DEPTO: 'propio', LOGISTICA: 'propio' },
  'flota.vehiculos_modificar': { ADMIN: 'todos', JEFE_DEPTO: 'propio', LOGISTICA: 'propio' },
  'flota.vehiculos_dar_baja': { ADMIN: 'todos', JEFE_DEPTO: 'propio', LOGISTICA: 'propio' },
  'flota.vehiculos_eliminar': { ADMIN: 'todos', JEFE_DEPTO: 'propio' },
  'flota.mantenimientos_gestionar': { ADMIN: 'todos', JEFE_DEPTO: 'propio', LOGISTICA: 'propio' },
  'flota.asignaciones_gestionar': { ADMIN: 'todos', JEFE_DEPTO: 'propio', LOGISTICA: 'propio' },
};

interface VehiculoMock {
  id: string;
  matricula: string;
  marca: string | null;
  modelo: string | null;
  carga_max_kg: number;
  volumen_max_m3: number | null;
  caracteristicas: Caracteristica[];
  tipo: 'furgoneta' | 'monovolumen';
  base: string;
  situacion: Situacion;
  kilometros: number;
  taller_id: string | null;
  proxima_revision: string | null;
  proxima_itv: string | null;
  estado: EstadoFlota;
  fecha_alta: string;
  fecha_baja: string | null;
  motivo_baja: string | null;
}

interface MantenimientoMock {
  id: string;
  vehiculo_id: string;
  taller_id: string | null;
  tipo: TipoMantenimiento;
  entrada: string;
  salida: string | null;
  kilometros: number | null;
  coste_cent: number | null;
  moneda: string;
  descripcion: string | null;
  documento_id: string | null;
  factura: { nombre: string; contenido: Blob } | null;
}

interface AsignacionMock {
  id: string;
  vehiculo_id: string;
  empleado_id: string;
  /** Milisegundos. */
  desde: number;
  hasta: number | null;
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

const fechaValida = (s: unknown): s is string =>
  typeof s === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(s) && !Number.isNaN(Date.parse(`${s}T00:00:00Z`));

/** Como `dominio::matricula`: 4 a 10 letras y cifras, con alguna cifra; sin espacios ni guiones, en mayúsculas. */
export function matriculaNormalizada(texto: string): string | null {
  const m = texto.toUpperCase().replace(/[\s-]/g, '');
  return /^[A-Z0-9]{4,10}$/.test(m) && /\d/.test(m) ? m : null;
}

const texto = (v: unknown): string | null => (typeof v === 'string' && v.trim() ? v.trim() : null);
const iso = (ms: number): string => new Date(ms).toISOString().replace(/\.\d{3}Z$/, 'Z');

function seedTalleres(): Taller[] {
  const t = (id: number, nombre: string, nif: string, tel: string, email: string): Taller => ({
    id: String(id), nombre, documento_fiscal: nif, telefono: tel, email, estado: 'alta', fecha_alta: '2025-01-15', fecha_baja: null, motivo_baja: null,
  });
  return [
    t(1, 'Talleres Ficticios del Sur', 'B00000001', '954000101', 'citas@talleres-ficticios.example'),
    t(2, 'ITV Ejemplo Dos Hermanas', 'B00000002', '954000202', 'reservas@itv-ejemplo.example'),
    t(3, 'Neumáticos de Prueba', 'B00000003', '954000303', 'taller@neumaticos-prueba.example'),
  ];
}

function seedVehiculos(): VehiculoMock[] {
  const v = (id: number, matricula: string, modelo: string, km: number, revision: number, itv: number, extra: Partial<VehiculoMock> = {}): VehiculoMock => ({
    id: String(id), matricula, marca: 'Furgoneta Genérica', modelo, carga_max_kg: CAPACIDAD_DEFECTO, volumen_max_m3: 8,
    caracteristicas: [], tipo: 'furgoneta', base: 'MLG', situacion: 'disponible', kilometros: km, taller_id: '1', proxima_revision: hoyMas(revision), proxima_itv: hoyMas(itv),
    estado: 'alta', fecha_alta: '2024-03-01', fecha_baja: null, motivo_baja: null, ...extra,
  });
  // PI-24: diez furgonetas; PI-25: 500 kg cada una.
  return [
    v(1, '1001DMO', 'Modelo L2', 48_210, 40, 180, { situacion: 'en_ruta' }),
    v(2, '1002DMO', 'Modelo L2', 51_870, 6, 210, { situacion: 'en_ruta' }),
    v(3, '1003DMO', 'Modelo L2', 39_400, 95, 12),
    v(4, '1004DMO', 'Modelo L2', 62_050, 120, 300, { situacion: 'en_taller', caracteristicas: ['rampa'] }),
    v(5, '1005DMO', 'Modelo L3', 22_930, 150, 365, { caracteristicas: ['refrigerado', 'isotermo'], volumen_max_m3: 10 }),
    v(6, '1006DMO', 'Modelo L3', 18_400, 170, 400, { volumen_max_m3: 10 }),
    v(7, '1007DMO', 'Modelo L2', 70_120, -3, 90),
    v(8, '1008DMO', 'Modelo L2', 45_600, 60, 240),
    v(9, '1009DMO', 'Modelo L1', 33_010, 80, 150, { volumen_max_m3: 6, tipo: 'monovolumen' }),
    v(10, '1010DMO', 'Modelo L1', 98_700, 200, 30, { estado: 'baja', fecha_baja: '2026-10-31', motivo_baja: 'Averiada sin reparación económica' }),
  ];
}

function seedMantenimientos(): MantenimientoMock[] {
  const m = (id: number, vehiculo: string, taller: string, tipo: TipoMantenimiento, entrada: number, salida: number | null, km: number, coste: number | null, desc: string): MantenimientoMock => ({
    id: String(id), vehiculo_id: vehiculo, taller_id: taller, tipo, entrada: hoyMas(entrada), salida: salida === null ? null : hoyMas(salida),
    kilometros: km, coste_cent: coste, moneda: 'EUR', descripcion: desc, documento_id: null, factura: null,
  });
  const lista = [
    m(1, '1', '1', 'revision', -150, -149, 41_000, 18_050, 'Revisión de los 40.000 km: aceite, filtros y frenos.'),
    m(2, '2', '3', 'averia', -60, -58, 50_100, 32_400, 'Pinchazo y cambio de dos neumáticos.'),
    m(3, '3', '2', 'itv', -353, -353, 30_200, 4_950, 'ITV favorable.'),
    m(4, '4', '1', 'averia', -2, null, 62_050, null, 'Fallo del embrague. Pendiente de pieza.'),
    m(5, '7', '1', 'revision', -370, -369, 58_900, 21_000, 'Revisión anual.'),
  ];
  const f = lista[0];
  f.documento_id = '9501';
  f.factura = { nombre: 'Factura revisión 1001DMO.txt', contenido: new Blob(['Factura ficticia de la demostración.'], { type: 'text/plain' }) };
  return lista;
}

function seedAsignaciones(ahora: number): AsignacionMock[] {
  const hoy8 = new Date(ahora);
  hoy8.setHours(8, 0, 0, 0);
  const t = hoy8.getTime();
  return [
    { id: '1', vehiculo_id: '1', empleado_id: '3', desde: t - 30 * 24 * HORA, hasta: null },
    { id: '2', vehiculo_id: '2', empleado_id: '7', desde: t, hasta: t + 10 * HORA },
    { id: '3', vehiculo_id: '3', empleado_id: '12', desde: t + 24 * HORA, hasta: t + 34 * HORA },
    { id: '4', vehiculo_id: '9', empleado_id: '6', desde: t - 20 * 24 * HORA, hasta: t - 5 * 24 * HORA },
    // Ejemplo para «Mi vehículo» de la superadministradora (ficha 14).
    { id: '5', vehiculo_id: '8', empleado_id: '14', desde: t - 3 * 24 * HORA, hasta: null },
  ];
}

const seedBases = (): Base[] => [
  { id: '1', codigo: 'MLG', nombre: 'Málaga (centro logístico)', direccion: null, vehiculos: 0, rutas: 0, estado: 'alta', fecha_alta: '2026-01-01T08:00:00Z' },
];

export class MockFlota {
  /** Bases (bloque 2 de la hoja del cliente): las cuentas de vehículos se calculan al listar. */
  private bases: Base[] = seedBases();
  private talleres: Taller[] = seedTalleres();
  private vehiculos: VehiculoMock[] = seedVehiculos();
  private mantenimientos: MantenimientoMock[] = seedMantenimientos();
  private asignaciones: AsignacionMock[] = seedAsignaciones(Date.now());

  constructor(private readonly rrhh: MockRrhh) {}

  reset(): void {
    this.bases = seedBases();
    this.talleres = seedTalleres();
    this.vehiculos = seedVehiculos();
    this.mantenimientos = seedMantenimientos();
    this.asignaciones = seedAsignaciones(Date.now());
  }

  /** Atiende /flota/...; null si la ruta no es de este módulo. */
  handle(method: string, route: string, q: URLSearchParams, body: unknown, actor: ActorRrhh): MockResult | null {
    if (!route.startsWith('/flota/')) return null;
    const b = (body ?? {}) as Record<string, unknown>;
    let m: RegExpMatchArray | null;

    if (route === '/flota/vehiculos') {
      if (method === 'GET') return this.listarVehiculos(q, actor);
      if (method === 'POST') return this.crearVehiculo(b, actor);
    }
    if ((m = route.match(/^\/flota\/vehiculos\/([^/]+)$/))) {
      if (method === 'GET') return this.verVehiculo(m[1], actor);
      if (method === 'PATCH') return this.modificarVehiculo(m[1], b, actor);
      if (method === 'DELETE') return this.bajaVehiculo(m[1], q.get('motivo') ?? '', actor);
    }
    if ((m = route.match(/^\/flota\/vehiculos\/([^/]+)\/(reactivar|eliminar)$/)) && method === 'POST') {
      return m[2] === 'reactivar' ? this.reactivarVehiculo(m[1], actor) : this.eliminarVehiculo(m[1], actor);
    }
    if (route === '/flota/bases') {
      if (method === 'GET') return this.listarBases(q, actor);
      if (method === 'POST') return this.crearBase(b, actor);
    }
    if ((m = route.match(/^\/flota\/bases\/([^/]+)$/))) {
      if (method === 'PATCH') return this.modificarBase(m[1], b, actor);
      if (method === 'DELETE') return this.estadoBase(m[1], 'baja', q.get('motivo') ?? '', actor);
    }
    if ((m = route.match(/^\/flota\/bases\/([^/]+)\/(reactivar|eliminar)$/)) && method === 'POST') {
      return m[2] === 'reactivar' ? this.estadoBase(m[1], 'alta', '', actor) : this.eliminarBase(m[1], actor);
    }
    // Rutas fijas: en la demo, solo el listado, vacío.
    if (route === '/flota/rutas-fijas' && method === 'GET') {
      const v = this.veListado(actor, 'flota.vehiculos_ver');
      return v === true || v === false ? { status: 200, body: [] } : v;
    }
    if (route === '/flota/talleres') {
      if (method === 'GET') return this.listarTalleres(q, actor);
      if (method === 'POST') return this.guardarTaller(null, b, actor);
    }
    if ((m = route.match(/^\/flota\/talleres\/([^/]+)$/))) {
      if (method === 'PATCH') return this.guardarTaller(m[1], b, actor);
      if (method === 'DELETE') return this.estadoTaller(m[1], 'baja', actor);
    }
    if ((m = route.match(/^\/flota\/talleres\/([^/]+)\/(reactivar|eliminar)$/)) && method === 'POST') {
      return m[2] === 'reactivar' ? this.estadoTaller(m[1], 'alta', actor) : this.eliminarTaller(m[1], actor);
    }
    if (route === '/flota/mantenimientos') {
      if (method === 'GET') return this.listarMantenimientos(q, actor);
      if (method === 'POST') return this.registrarMantenimiento(b, actor);
    }
    if ((m = route.match(/^\/flota\/mantenimientos\/([^/]+)$/)) && method === 'PATCH') return this.modificarMantenimiento(m[1], b, actor);
    if ((m = route.match(/^\/flota\/mantenimientos\/([^/]+)\/factura$/))) {
      if (method === 'POST') return this.adjuntarFactura(m[1], q, body, actor);
      if (method === 'GET') return this.descargarFactura(m[1], actor);
    }
    if (route === '/flota/asignaciones') {
      if (method === 'GET') return this.listarAsignaciones(q, actor);
      if (method === 'POST') return this.asignar(b, actor);
    }
    if ((m = route.match(/^\/flota\/asignaciones\/([^/]+)\/terminar$/)) && method === 'POST') return this.terminar(m[1], actor);
    if (route === '/flota/repartidores' && method === 'GET') return this.repartidores(actor);
    if (route === '/flota/mi-vehiculo' && method === 'GET') return this.miVehiculo(actor);
    return noEncontrado('ruta');
  }

  // ---------- Bases (bloque 2 de la hoja) ----------

  private conCuentas(b: Base): Base {
    return { ...b, vehiculos: this.vehiculos.filter((v) => v.base === b.codigo && v.estado === 'alta').length, rutas: 0 };
  }

  private listarBases(q: URLSearchParams, actor: ActorRrhh): MockResult {
    const v = this.veListado(actor, 'flota.vehiculos_ver');
    if (v !== true) return v === false ? { status: 200, body: [] } : v;
    const estado = q.get('estado') ?? '';
    return { status: 200, body: this.bases.filter((b) => !estado || b.estado === estado).map((b) => this.conCuentas(b)) };
  }

  private crearBase(b: Record<string, unknown>, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_crear')) return prohibido('flota.vehiculos_crear');
    const codigo = String(b['codigo'] ?? '').trim().toUpperCase();
    if (!/^[A-Z0-9]{2,10}$/.test(codigo)) return validacion('codigo', 'de 2 a 10 letras o cifras, sin espacios');
    const nombre = String(b['nombre'] ?? '').trim();
    if (!nombre) return validacion('nombre', 'es obligatorio');
    if (this.bases.some((x) => x.codigo === codigo)) return conflicto(`ya existe una base con el código ${codigo}`);
    const base: Base = {
      id: String(Math.max(0, ...this.bases.map((x) => Number(x.id))) + 1), codigo, nombre, direccion: (b['direccion'] as Base['direccion']) ?? null,
      vehiculos: 0, rutas: 0, estado: 'alta', fecha_alta: new Date().toISOString(),
    };
    this.bases.push(base);
    return { status: 201, body: this.conCuentas(base) };
  }

  private modificarBase(id: string, b: Record<string, unknown>, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_modificar')) return prohibido('flota.vehiculos_modificar');
    const base = this.bases.find((x) => x.id === id);
    if (!base) return noEncontrado('base');
    if (b['codigo'] !== undefined && String(b['codigo']).trim().toUpperCase() !== base.codigo) return validacion('codigo', 'el código de una base no cambia');
    if (b['nombre'] !== undefined) {
      const nombre = String(b['nombre']).trim();
      if (!nombre) return validacion('nombre', 'es obligatorio');
      base.nombre = nombre;
    }
    if (b['direccion'] !== undefined) base.direccion = (b['direccion'] as Base['direccion']) ?? null;
    return { status: 200, body: this.conCuentas(base) };
  }

  private estadoBase(id: string, estado: EstadoFlota, motivo: string, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_dar_baja')) return prohibido('flota.vehiculos_dar_baja');
    const base = this.bases.find((x) => x.id === id);
    if (!base) return noEncontrado('base');
    if (estado === 'baja') {
      if (base.codigo === 'MLG') return conflicto('la base MLG es la de por defecto: no se puede dar de baja');
      if (this.conCuentas(base).vehiculos) return conflicto(`la base ${base.codigo} tiene vehículos de alta: cámbialos de base o dalos de baja antes`);
      if (!motivo.trim()) return validacion('motivo', 'es obligatorio');
    }
    base.estado = estado;
    base.fecha_baja = estado === 'baja' ? new Date().toISOString() : null;
    base.motivo_baja = estado === 'baja' ? motivo.trim() : null;
    return { status: 204 };
  }

  private eliminarBase(id: string, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_eliminar')) return prohibido('flota.vehiculos_eliminar');
    const base = this.bases.find((x) => x.id === id);
    if (!base) return noEncontrado('base');
    if (base.estado !== 'baja') return conflicto('solo se elimina una base de baja');
    if (this.vehiculos.some((v) => v.base === base.codigo)) return conflicto(`la base ${base.codigo} tiene vehículos: no se puede eliminar`);
    this.bases = this.bases.filter((x) => x.id !== id);
    return { status: 204 };
  }

  // ---------- Permisos: los de Logística, o «todos» (catalogo.rs) ----------

  private puede(actor: ActorRrhh, permiso: string): boolean {
    if (actor.isSuperAdmin) return true;
    if (!actor.permissions.includes(permiso)) return false;
    const c = CONCESIONES[permiso] ?? {};
    return actor.roleAssignments.some((r) => c[r.role] === 'todos' || (c[r.role] === 'propio' && r.department === LOGISTICA));
  }

  /** Para listados: 403 sin el permiso; lista vacía si su ámbito no llega a Logística (como `ve_listado`). */
  private veListado(actor: ActorRrhh, permiso: string): boolean | MockResult {
    if (!actor.isSuperAdmin && !actor.permissions.includes(permiso)) return prohibido(permiso);
    return this.puede(actor, permiso);
  }

  // ---------- Vehículos ----------

  private conductorDe(vehiculoId: string, ahora = Date.now()): Conductor | null {
    const a = this.asignaciones.find((x) => x.vehiculo_id === vehiculoId && x.desde <= ahora && (x.hasta === null || x.hasta > ahora));
    return a ? this.conductor(a.empleado_id) : null;
  }

  private conductor(empleadoId: string): Conductor {
    const e = this.rrhh.breve(empleadoId);
    return { empleado_id: empleadoId, codigo: e?.codigo ?? '', nombre: e?.nombre_completo ?? '' };
  }

  private vehiculoApi(v: VehiculoMock): Vehiculo {
    return { ...v, taller_nombre: this.talleres.find((t) => t.id === v.taller_id)?.nombre ?? null, conductor: this.conductorDe(v.id) };
  }

  private listarVehiculos(q: URLSearchParams, actor: ActorRrhh): MockResult {
    const ve = this.veListado(actor, 'flota.vehiculos_ver');
    if (typeof ve !== 'boolean') return ve;
    const estado = q.get('estado');
    const situacion = q.get('situacion');
    const buscar = (q.get('buscar') ?? '').trim().toUpperCase().replace(/[\s-]/g, '');
    const lista = !ve ? [] : this.vehiculos
      .filter((v) => !estado || v.estado === estado)
      .filter((v) => !situacion || v.situacion === situacion)
      .filter((v) => !buscar || `${v.matricula} ${v.marca ?? ''} ${v.modelo ?? ''}`.toUpperCase().replace(/[\s-]/g, '').includes(buscar))
      .sort((a, b) => a.matricula.localeCompare(b.matricula))
      .map((v) => this.vehiculoApi(v));
    return pagina(lista, q);
  }

  private verVehiculo(id: string, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_ver')) return prohibido('flota.vehiculos_ver');
    const v = this.vehiculos.find((x) => x.id === id);
    return v ? { status: 200, body: this.vehiculoApi(v) } : noEncontrado('vehículo');
  }

  /** Valida y copia los datos del vehículo; devuelve el error o null. */
  private datosVehiculo(d: Record<string, unknown>, v: VehiculoMock, nuevo: boolean): MockResult | null {
    if (nuevo || 'matricula' in d) {
      const m = matriculaNormalizada(String(d['matricula'] ?? ''));
      if (!m) return validacion('matricula', 'de 4 a 10 letras y cifras, con alguna cifra');
      if (this.vehiculos.some((x) => x.matricula === m && x.id !== v.id)) return conflicto('ya existe un vehículo con esa matrícula');
      v.matricula = m;
    }
    for (const k of ['marca', 'modelo'] as const) if (k in d) v[k] = texto(d[k]);
    if ('carga_max_kg' in d && d['carga_max_kg'] !== null) {
      const c = Number(d['carga_max_kg']);
      if (!(c > 0) || c > 99_999.99) return validacion('carga_max_kg', 'debe ser mayor que 0 y como mucho 99.999,99 kg');
      v.carga_max_kg = c;
    }
    if ('volumen_max_m3' in d) {
      const c = d['volumen_max_m3'] === null ? null : Number(d['volumen_max_m3']);
      if (c !== null && (!(c > 0) || c > 999.99)) return validacion('volumen_max_m3', 'debe ser mayor que 0 y como mucho 999,99 m³');
      v.volumen_max_m3 = c;
    }
    if ('caracteristicas' in d) {
      const l = (d['caracteristicas'] ?? []) as string[];
      if (!Array.isArray(l) || l.some((c) => !['refrigerado', 'rampa', 'isotermo'].includes(c))) {
        return validacion('caracteristicas', 'admite refrigerado, rampa e isotermo');
      }
      v.caracteristicas = (['refrigerado', 'rampa', 'isotermo'] as Caracteristica[]).filter((c) => l.includes(c));
    }
    if ('tipo' in d && d['tipo'] !== null) {
      const t = String(d['tipo']).trim().toLowerCase();
      if (t !== 'furgoneta' && t !== 'monovolumen') return validacion('tipo', 'admite solo furgoneta o monovolumen');
      v.tipo = t;
    }
    if ('base' in d && d['base'] !== null) {
      const b = String(d['base']).trim().toUpperCase();
      if (!/^[A-Z0-9]{2,10}$/.test(b)) return validacion('base', 'de 2 a 10 letras o cifras, sin espacios');
      v.base = b;
    }
    if ('kilometros' in d && d['kilometros'] !== null) {
      const k = Number(d['kilometros']);
      if (!Number.isInteger(k) || k < 0) return validacion('kilometros', 'un número entero, 0 o más');
      v.kilometros = k;
    }
    if ('taller_id' in d) {
      const t = texto(d['taller_id']);
      if (t) {
        const taller = this.talleres.find((x) => x.id === t);
        if (!taller) return validacion('taller_id', 'no existe ese taller');
        if (taller.estado === 'baja' && t !== v.taller_id) return validacion('taller_id', 'el taller está de baja');
      }
      v.taller_id = t;
    }
    for (const k of ['proxima_revision', 'proxima_itv'] as const) {
      if (!(k in d)) continue;
      const f = d[k];
      if (f !== null && f !== '' && !fechaValida(f)) return validacion(k, 'formato AAAA-MM-DD');
      v[k] = (f as string | null) || null;
    }
    if ('situacion' in d) {
      const s = d['situacion'] as Situacion;
      if (s === 'en_taller') return validacion('situacion', 'un vehículo entra en el taller registrando un mantenimiento');
      if (v.situacion === 'en_taller') return conflicto(`el vehículo sigue en el taller: registra la salida antes de ponerlo «${s}»`);
      v.situacion = s;
    }
    return null;
  }

  private crearVehiculo(d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_crear')) return prohibido('flota.vehiculos_crear');
    const id = String(this.vehiculos.reduce((m, v) => Math.max(m, Number(v.id)), 0) + 1);
    const v: VehiculoMock = {
      id, matricula: '', marca: null, modelo: null, carga_max_kg: CAPACIDAD_DEFECTO, volumen_max_m3: null, caracteristicas: [],
      tipo: 'furgoneta', base: 'MLG',
      situacion: 'disponible', kilometros: 0, taller_id: null, proxima_revision: null, proxima_itv: null, estado: 'alta',
      fecha_alta: hoyMas(0), fecha_baja: null, motivo_baja: null,
    };
    const { situacion: _s, ...datos } = d;
    const err = this.datosVehiculo(datos, v, true);
    if (err) return err;
    this.vehiculos.push(v);
    return { status: 201, body: { id } };
  }

  private modificarVehiculo(id: string, d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_modificar')) return prohibido('flota.vehiculos_modificar');
    const v = this.vehiculos.find((x) => x.id === id);
    if (!v) return noEncontrado('vehículo');
    if (!Object.keys(d).length) return validacion('cambios', 'no hay nada que cambiar');
    if (v.estado === 'baja') return conflicto('el vehículo está de baja: reactívalo antes de modificarlo');
    const copia = { ...v, caracteristicas: [...v.caracteristicas] };
    const err = this.datosVehiculo(d, copia, false);
    if (err) return err;
    Object.assign(v, copia);
    return { status: 204 };
  }

  private sinTerminar(vehiculoId: string, ahora = Date.now()): boolean {
    return this.asignaciones.some((a) => a.vehiculo_id === vehiculoId && (a.hasta === null || a.hasta > ahora));
  }

  private bajaVehiculo(id: string, motivo: string, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_dar_baja')) return prohibido('flota.vehiculos_dar_baja');
    const v = this.vehiculos.find((x) => x.id === id);
    if (!v) return noEncontrado('vehículo');
    if (v.estado === 'baja') return conflicto('el vehículo ya está de baja');
    if (!motivo.trim()) return validacion('motivo', 'no puede estar vacío');
    if (v.situacion === 'en_taller') return conflicto('el vehículo está en el taller: registra antes la salida');
    if (this.sinTerminar(id)) return conflicto('el vehículo tiene asignaciones sin terminar: termínalas antes de darlo de baja');
    Object.assign(v, { estado: 'baja', fecha_baja: hoyMas(0), motivo_baja: motivo.trim(), situacion: 'disponible' });
    return { status: 204 };
  }

  private reactivarVehiculo(id: string, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_dar_baja')) return prohibido('flota.vehiculos_dar_baja');
    const v = this.vehiculos.find((x) => x.id === id);
    if (!v) return noEncontrado('vehículo');
    if (v.estado !== 'baja') return conflicto('el vehículo no está de baja');
    Object.assign(v, { estado: 'alta', fecha_baja: null, motivo_baja: null });
    return { status: 204 };
  }

  private eliminarVehiculo(id: string, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_eliminar')) return prohibido('flota.vehiculos_eliminar');
    const v = this.vehiculos.find((x) => x.id === id);
    if (!v) return noEncontrado('vehículo');
    if (v.estado !== 'baja') return conflicto('solo se puede eliminar un vehículo dado de baja');
    if (this.mantenimientos.some((x) => x.vehiculo_id === id) || this.asignaciones.some((x) => x.vehiculo_id === id)) {
      return conflicto('el vehículo tiene mantenimientos o asignaciones: no se puede eliminar');
    }
    this.vehiculos = this.vehiculos.filter((x) => x !== v);
    return { status: 204 };
  }

  // ---------- Talleres ----------

  private listarTalleres(q: URLSearchParams, actor: ActorRrhh): MockResult {
    const ve = this.veListado(actor, 'flota.vehiculos_ver');
    if (typeof ve !== 'boolean') return ve;
    const estado = q.get('estado');
    const lista = !ve ? [] : this.talleres.filter((t) => !estado || t.estado === estado).sort((a, b) => a.nombre.localeCompare(b.nombre, 'es'));
    return { status: 200, body: lista };
  }

  private guardarTaller(id: string | null, d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.mantenimientos_gestionar')) return prohibido('flota.mantenimientos_gestionar');
    const actual = id ? this.talleres.find((t) => t.id === id) : undefined;
    if (id && !actual) return noEncontrado('taller');
    if (actual?.estado === 'baja') return conflicto('el taller está de baja: reactívalo antes de modificarlo');
    const nombre = id && !('nombre' in d) ? actual!.nombre : texto(d['nombre']);
    if (!nombre) return validacion('nombre', 'no puede estar vacío');
    const email = texto(d['email']);
    if (email && !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email)) return validacion('email', 'debe ser una dirección de correo');
    const nif = texto(d['documento_fiscal'])?.toUpperCase() ?? null;
    if (nif && this.talleres.some((t) => t.documento_fiscal === nif && t.id !== id)) return conflicto('ya existe un taller con ese documento fiscal');
    const datos = { nombre, documento_fiscal: nif, telefono: texto(d['telefono']), email };
    if (actual) {
      Object.assign(actual, datos);
      return { status: 204 };
    }
    const nuevo = String(this.talleres.reduce((m, t) => Math.max(m, Number(t.id)), 0) + 1);
    this.talleres.push({ id: nuevo, ...datos, estado: 'alta', fecha_alta: hoyMas(0), fecha_baja: null, motivo_baja: null });
    return { status: 201, body: { id: nuevo } };
  }

  private estadoTaller(id: string, estado: EstadoFlota, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.mantenimientos_gestionar')) return prohibido('flota.mantenimientos_gestionar');
    const t = this.talleres.find((x) => x.id === id);
    if (!t) return noEncontrado('taller');
    if (t.estado === estado) return conflicto(estado === 'baja' ? 'el taller ya está de baja' : 'el taller no está de baja');
    Object.assign(t, estado === 'baja' ? { estado, fecha_baja: hoyMas(0) } : { estado, fecha_baja: null, motivo_baja: null });
    return { status: 204 };
  }

  private eliminarTaller(id: string, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.mantenimientos_gestionar')) return prohibido('flota.mantenimientos_gestionar');
    const t = this.talleres.find((x) => x.id === id);
    if (!t) return noEncontrado('taller');
    if (t.estado !== 'baja') return conflicto('solo se puede eliminar un taller dado de baja');
    if (this.vehiculos.some((v) => v.taller_id === id) || this.mantenimientos.some((m) => m.taller_id === id)) {
      return conflicto('el taller figura en vehículos o mantenimientos: no se puede eliminar');
    }
    this.talleres = this.talleres.filter((x) => x !== t);
    return { status: 204 };
  }

  // ---------- Mantenimiento (RF-137) ----------

  private mantenimientoApi(m: MantenimientoMock): Mantenimiento {
    const { factura: _f, ...rest } = m;
    return {
      ...rest,
      matricula: this.vehiculos.find((v) => v.id === m.vehiculo_id)?.matricula ?? '',
      taller_nombre: this.talleres.find((t) => t.id === m.taller_id)?.nombre ?? null,
    };
  }

  private listarMantenimientos(q: URLSearchParams, actor: ActorRrhh): MockResult {
    const ve = this.veListado(actor, 'flota.vehiculos_ver');
    if (typeof ve !== 'boolean') return ve;
    const vehiculo = q.get('vehiculo_id');
    const abiertos = q.get('abiertos') === 'true';
    const lista = !ve ? [] : this.mantenimientos
      .filter((m) => !vehiculo || m.vehiculo_id === vehiculo)
      .filter((m) => !abiertos || m.salida === null)
      .sort((a, b) => b.entrada.localeCompare(a.entrada) || Number(b.id) - Number(a.id))
      .map((m) => this.mantenimientoApi(m));
    return pagina(lista, q);
  }

  /** Valida los datos de una entrada; devuelve el error o null. */
  private datosMantenimiento(d: Record<string, unknown>, m: MantenimientoMock): MockResult | null {
    if ('tipo' in d) {
      if (!['revision', 'averia', 'itv', 'otro'].includes(String(d['tipo']))) return validacion('tipo', 'revision, averia, itv u otro');
      m.tipo = d['tipo'] as TipoMantenimiento;
    }
    if ('entrada' in d) {
      if (!fechaValida(d['entrada'])) return validacion('entrada', 'formato AAAA-MM-DD');
      m.entrada = d['entrada'];
    }
    if ('salida' in d) {
      const s = d['salida'];
      if (s !== null && !fechaValida(s)) return validacion('salida', 'formato AAAA-MM-DD');
      m.salida = (s as string | null) ?? null;
    }
    if (m.salida && m.salida < m.entrada) return validacion('salida', 'no puede ser anterior a la entrada');
    if ('taller_id' in d) {
      const t = texto(d['taller_id']);
      if (t && t !== m.taller_id) {
        const taller = this.talleres.find((x) => x.id === t);
        if (!taller) return validacion('taller_id', 'no existe ese taller');
        if (taller.estado === 'baja') return validacion('taller_id', 'el taller está de baja');
      }
      m.taller_id = t;
    }
    if ('kilometros' in d) {
      const k = d['kilometros'] === null ? null : Number(d['kilometros']);
      if (k !== null && (!Number.isInteger(k) || k < 0)) return validacion('kilometros', 'un número entero, 0 o más');
      m.kilometros = k;
    }
    if ('coste_cent' in d) {
      const c = d['coste_cent'] === null ? null : Number(d['coste_cent']);
      if (c !== null && (!Number.isInteger(c) || c < 0)) return validacion('coste_cent', 'no puede ser negativo');
      m.coste_cent = c;
    }
    if ('descripcion' in d) m.descripcion = texto(d['descripcion']);
    for (const k of ['proxima_revision', 'proxima_itv']) {
      const f = d[k];
      if (f !== undefined && f !== null && f !== '' && !fechaValida(f)) return validacion(k, 'formato AAAA-MM-DD');
    }
    return null;
  }

  /** Tras el taller: kilómetros (nunca bajan), próximas fechas y situación del vehículo. */
  private trasTaller(v: VehiculoMock, m: MantenimientoMock, d: Record<string, unknown>): void {
    if (m.kilometros !== null) v.kilometros = Math.max(v.kilometros, m.kilometros);
    for (const k of ['proxima_revision', 'proxima_itv'] as const) if (fechaValida(d[k])) v[k] = d[k];
    const abiertas = this.mantenimientos.some((x) => x.vehiculo_id === v.id && x.salida === null);
    if (abiertas) v.situacion = 'en_taller';
    else if (v.situacion === 'en_taller') v.situacion = 'disponible';
  }

  private registrarMantenimiento(d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    const v = this.vehiculos.find((x) => x.id === String(d['vehiculo_id'] ?? ''));
    if (!v) return noEncontrado('vehículo');
    if (!this.puede(actor, 'flota.mantenimientos_gestionar')) return prohibido('flota.mantenimientos_gestionar');
    if (v.estado === 'baja') return conflicto('el vehículo está de baja: reactívalo antes de registrar mantenimientos');
    const id = String(this.mantenimientos.reduce((m, x) => Math.max(m, Number(x.id)), 0) + 1);
    const m: MantenimientoMock = {
      id, vehiculo_id: v.id, taller_id: null, tipo: 'revision', entrada: '', salida: null, kilometros: null, coste_cent: null,
      moneda: 'EUR', descripcion: null, documento_id: null, factura: null,
    };
    const err = this.datosMantenimiento({ tipo: 'revision', ...d, entrada: d['entrada'] ?? '' }, m);
    if (err) return err;
    this.mantenimientos.push(m);
    this.trasTaller(v, m, d);
    return { status: 201, body: { id } };
  }

  private modificarMantenimiento(id: string, d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    const m = this.mantenimientos.find((x) => x.id === id);
    if (!m) return noEncontrado('mantenimiento');
    if (!this.puede(actor, 'flota.mantenimientos_gestionar')) return prohibido('flota.mantenimientos_gestionar');
    if (!Object.keys(d).length) return validacion('cambios', 'no hay nada que cambiar');
    const v = this.vehiculos.find((x) => x.id === m.vehiculo_id)!;
    if (v.estado === 'baja') return conflicto('el vehículo está de baja: reactívalo antes de cambiar sus mantenimientos');
    const copia = { ...m };
    const err = this.datosMantenimiento(d, copia);
    if (err) return err;
    Object.assign(m, copia);
    this.trasTaller(v, m, d);
    return { status: 204 };
  }

  private adjuntarFactura(id: string, q: URLSearchParams, body: unknown, actor: ActorRrhh): MockResult {
    const m = this.mantenimientos.find((x) => x.id === id);
    if (!m) return noEncontrado('mantenimiento');
    if (!this.puede(actor, 'flota.mantenimientos_gestionar')) return prohibido('flota.mantenimientos_gestionar');
    const nombre = (q.get('nombre') ?? '').trim();
    if (!nombre) return validacion('nombre', 'no puede estar vacío');
    const contenido = body instanceof Blob ? body : new Blob([typeof body === 'string' ? body : '']);
    if (!contenido.size) return validacion('fichero', 'el fichero está vacío');
    m.documento_id = String(9500 + Number(m.id) * 10 + Math.floor(Math.random() * 9));
    m.factura = { nombre, contenido };
    return { status: 201, body: { id: m.documento_id } };
  }

  private descargarFactura(id: string, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.vehiculos_ver')) return prohibido('flota.vehiculos_ver');
    const m = this.mantenimientos.find((x) => x.id === id);
    if (!m) return noEncontrado('mantenimiento');
    if (!m.factura) return noEncontrado('factura del mantenimiento');
    return { status: 200, body: m.factura.contenido };
  }

  // ---------- Asignaciones (RF-36, RN-01) ----------

  private asignacionApi(a: AsignacionMock, ahora = Date.now()): Asignacion {
    const situacion = a.desde > ahora ? 'futura' : a.hasta !== null && a.hasta <= ahora ? 'terminada' : 'vigente';
    return {
      id: a.id, vehiculo_id: a.vehiculo_id, matricula: this.vehiculos.find((v) => v.id === a.vehiculo_id)?.matricula ?? '',
      empleado: this.conductor(a.empleado_id), desde: iso(a.desde), hasta: a.hasta === null ? null : iso(a.hasta), situacion,
    };
  }

  private listarAsignaciones(q: URLSearchParams, actor: ActorRrhh): MockResult {
    const ve = this.veListado(actor, 'flota.vehiculos_ver');
    if (typeof ve !== 'boolean') return ve;
    const ahora = Date.now();
    const vehiculo = q.get('vehiculo_id');
    const empleado = q.get('empleado_id');
    const sinTerminar = q.get('sin_terminar') === 'true';
    const lista = !ve ? [] : this.asignaciones
      .filter((a) => !vehiculo || a.vehiculo_id === vehiculo)
      .filter((a) => !empleado || a.empleado_id === empleado)
      .filter((a) => !sinTerminar || a.hasta === null || a.hasta > ahora)
      .sort((a, b) => b.desde - a.desde)
      .map((a) => this.asignacionApi(a, ahora));
    return pagina(lista, q);
  }

  private repartidores(actor: ActorRrhh): MockResult {
    const ve = this.veListado(actor, 'flota.asignaciones_gestionar');
    if (typeof ve !== 'boolean') return ve;
    if (!ve) return { status: 200, body: [] };
    const ahora = Date.now();
    const lista: Repartidor[] = this.rrhh.repartidoresDeAlta().map((e) => {
      const a = this.asignaciones.find((x) => x.empleado_id === e.id && x.desde <= ahora && (x.hasta === null || x.hasta > ahora));
      return {
        empleado_id: e.id, codigo: e.codigo, nombre: e.nombre_completo, permiso_conducir: e.permiso_conducir,
        ausente_hoy: this.rrhh.ausente(e.id, hoyMas(0)), vehiculo_actual: a ? (this.vehiculos.find((v) => v.id === a.vehiculo_id)?.matricula ?? null) : null,
      };
    });
    return { status: 200, body: lista };
  }

  private asignar(d: Record<string, unknown>, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.asignaciones_gestionar')) return prohibido('flota.asignaciones_gestionar');
    const v = this.vehiculos.find((x) => x.id === String(d['vehiculo_id'] ?? ''));
    if (!v) return noEncontrado('vehículo');
    if (v.estado === 'baja') return conflicto('el vehículo está de baja');
    if (v.situacion === 'en_taller') return conflicto('el vehículo está en el taller: registra la salida antes de asignarlo');
    const e = this.rrhh.breve(String(d['empleado_id'] ?? ''));
    if (!e) return validacion('empleado_id', 'no existe ese empleado');
    if (!e.de_alta || !e.es_repartidor) return validacion('empleado_id', 'solo se asignan vehículos a repartidores de alta');
    if (!e.permiso_conducir) return validacion('empleado_id', 'el repartidor no tiene permiso de conducir en su ficha (RN-01)');
    const ahora = Date.now();
    const desde = d['desde'] ? Date.parse(String(d['desde'])) : ahora;
    if (Number.isNaN(desde)) return validacion('desde', 'fecha y hora RFC 3339');
    const hasta = d['hasta'] ? Date.parse(String(d['hasta'])) : null;
    if (hasta !== null && (Number.isNaN(hasta) || hasta <= desde)) return validacion('hasta', 'debe ser posterior al inicio');
    const solapa = (a: AsignacionMock) => a.desde < (hasta ?? Infinity) && (a.hasta === null || a.hasta > desde);
    if (this.asignaciones.some((a) => a.vehiculo_id === v.id && solapa(a))) return conflicto('el vehículo ya está asignado en ese periodo');
    if (this.asignaciones.some((a) => a.empleado_id === e.id && solapa(a))) return conflicto('el repartidor ya lleva otro vehículo en ese periodo');
    const id = String(this.asignaciones.reduce((m, a) => Math.max(m, Number(a.id)), 0) + 1);
    this.asignaciones.push({ id, vehiculo_id: v.id, empleado_id: e.id, desde, hasta });
    const dia = new Date(desde);
    const fecha = `${dia.getFullYear()}-${String(dia.getMonth() + 1).padStart(2, '0')}-${String(dia.getDate()).padStart(2, '0')}`;
    return { status: 201, body: { id, repartidor_ausente: this.rrhh.ausente(e.id, fecha) } };
  }

  private terminar(id: string, actor: ActorRrhh): MockResult {
    if (!this.puede(actor, 'flota.asignaciones_gestionar')) return prohibido('flota.asignaciones_gestionar');
    const a = this.asignaciones.find((x) => x.id === id);
    if (!a) return noEncontrado('asignación');
    const ahora = Date.now();
    if (a.hasta !== null && a.hasta <= ahora) return conflicto('la asignación ya ha terminado');
    // Una asignación que aún no ha empezado se borra; la que está en curso se cierra ahora.
    if (a.desde > ahora) this.asignaciones = this.asignaciones.filter((x) => x !== a);
    else a.hasta = ahora;
    return { status: 204 };
  }

  // ---------- Mi vehículo ----------

  private miVehiculo(actor: ActorRrhh): MockResult {
    if (!actor.isSuperAdmin && !actor.permissions.includes('flota.mi_vehiculo_ver')) return prohibido('flota.mi_vehiculo_ver');
    const e = this.rrhh.deUsuario(actor.id);
    if (!e || !e.de_alta) return noEncontrado('ficha de empleado enlazada a tu cuenta');
    const ahora = Date.now();
    const mias = this.asignaciones.filter((a) => a.empleado_id === e.id && (a.hasta === null || a.hasta > ahora)).sort((a, b) => a.desde - b.desde);
    const actual = mias.find((a) => a.desde <= ahora);
    const v = actual ? this.vehiculos.find((x) => x.id === actual.vehiculo_id) : undefined;
    return { status: 200, body: { vehiculo: v ? this.vehiculoApi(v) : null, asignaciones: mias.map((a) => this.asignacionApi(a, ahora)) } };
  }
}
