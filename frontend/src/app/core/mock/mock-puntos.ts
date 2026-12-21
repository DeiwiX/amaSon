import type { Direccion, PuntoFicha, Turno } from '../../features/puntos/puntos.api';
import { MockResult, problem } from './mock-backend';
import type { MockAccount } from './mock-data';
import type { MockEnvios, PuntoDeEntregaMock } from './mock-envios';
import { MockTerceros, documentoFiscal } from './mock-terceros';

/**
 * Puntos de recogida simulados con el contrato del módulo `puntos` del servidor (/puntos/...):
 * gestión (RF-58), alta al aceptar la solicitud del comercio (RN-13), cuenta del comercio y «Mi punto»
 * (P-14) y los puntos disponibles, públicos (RF-63, [PROPUESTA]). Mismas reglas que
 * backend/modulos/puntos/src (permisos, estados, validaciones, 404/409/422).
 * Datos FICTICIOS (RF-06), en memoria: se reinician al recargar.
 */

const CAPACIDAD_MAXIMA = 10_000;
const DIAS_CUSTODIA_MAXIMOS = 30;
const DIAS_CUSTODIA_POR_DEFECTO = 3;
const HHMM = /^([01]\d|2[0-3]):[0-5]\d$/;

interface PuntoMock extends Omit<PuntoFicha, 'direccion'> {
  direccion: Direccion;
}

/** Quien hace la petición: su cuenta y sus permisos vigentes. */
export interface ActorPuntos {
  id: string;
  permissions: string[];
}

const prohibido = (permiso: string) => problem(403, 'No tienes permiso para esta acción', 'prohibido', undefined, undefined, `falta el permiso ${permiso}`);
const noEncontrado = (que = 'punto de recogida') => problem(404, 'No se ha encontrado', 'no_encontrado', undefined, undefined, `no encontrado: ${que}`);
const conflicto = (detalle: string) => problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, detalle);
const validacion = (campo: string, detalle: string) =>
  problem(422, 'Revisa los datos del formulario', 'validacion', { [campo]: [`dato no válido en «${campo}»: ${detalle}`] }, campo, `dato no válido en «${campo}»: ${detalle}`);

const malaga = (linea1: string, codigo_postal: string, localidad = 'Málaga'): Direccion => ({ linea1, linea2: null, codigo_postal, localidad, provincia: 'Málaga', pais: 'ES' });
const t = (dia_semana: number, apertura: string, cierre: string): Turno => ({ dia_semana, apertura, cierre });
/** Lunes a viernes mañana y tarde, y el sábado por la mañana. */
const comercial = (): Turno[] => [1, 2, 3, 4, 5].flatMap((d) => [t(d, '09:30', '14:00'), t(d, '17:00', '20:30')]).concat(t(6, '10:00', '14:00'));

function semilla(): PuntoMock[] {
  const p = (id: number, extra: Partial<PuntoMock> & Pick<PuntoMock, 'nombre_comercio' | 'documento_fiscal' | 'email' | 'direccion'>): PuntoMock => ({
    id: String(id), codigo: `PUN-${String(id).padStart(6, '0')}`, persona_contacto: null, telefono: null, solicitud_id: String(100 + id),
    usuario_id: null, capacidad_maxima: 40, dias_custodia: DIAS_CUSTODIA_POR_DEFECTO, comision: { centimos: 50, moneda: 'EUR' }, activo: true,
    estado: 'alta', fecha_alta: '2026-12-14', fecha_baja: null, motivo_baja: null, horarios: comercial(), ...extra,
  });
  return [
    p(1, { nombre_comercio: 'Estanco Teatinos (ficticio)', documento_fiscal: 'B00000011', email: 'estanco@teatinos.example', telefono: '952000111',
      persona_contacto: 'Rocío Ejemplo', direccion: malaga('Avenida de Ejemplo, 12', '29010'), usuario_id: '8', capacidad_maxima: 60 }),
    p(2, { nombre_comercio: 'Kiosco El Palo (ficticio)', documento_fiscal: 'B00000022', email: 'kiosco@elpalo.example', telefono: '952000222',
      direccion: malaga('Calle de Prueba, 3', '29017'), capacidad_maxima: 25, horarios: [1, 2, 3, 4, 5, 6, 7].map((d) => t(d, '08:00', '13:30')) }),
    p(3, { nombre_comercio: 'Librería Centro (ficticia)', documento_fiscal: 'B00000033', email: 'libreria@centro.example', telefono: '952000333',
      direccion: malaga('Plaza Ficticia, 7', '29008'), activo: false, comision: { centimos: 60, moneda: 'EUR' } }),
    p(4, { nombre_comercio: 'Ferretería Churriana (ficticia)', documento_fiscal: 'B00000044', email: 'ferreteria@churriana.example',
      direccion: malaga('Camino Inventado, 21', '29140', 'Churriana'), estado: 'baja', activo: false, fecha_baja: '2026-12-16',
      motivo_baja: 'Cierra el local por reforma.' }),
  ];
}

const texto = (v: unknown): string | null => (typeof v === 'string' && v.trim() ? v.trim() : null);

function comprobarHorario(v: unknown): Turno[] | MockResult {
  if (!Array.isArray(v)) return validacion('horarios', 'debe ser una lista de turnos');
  const turnos: Turno[] = [];
  for (const x of v as Record<string, unknown>[]) {
    const dia = Number(x?.['dia_semana']);
    const apertura = String(x?.['apertura'] ?? '');
    const cierre = String(x?.['cierre'] ?? '');
    if (!Number.isInteger(dia) || dia < 1 || dia > 7) return validacion('horarios', 'el día de la semana va del 1 (lunes) al 7 (domingo)');
    if (!HHMM.test(apertura) || !HHMM.test(cierre)) return validacion('horarios', 'debe ser una hora con el formato HH:MM');
    if (cierre <= apertura) return validacion('horarios', 'la hora de cierre debe ser posterior a la de apertura');
    turnos.push({ dia_semana: dia, apertura, cierre });
  }
  turnos.sort((a, b) => a.dia_semana - b.dia_semana || a.apertura.localeCompare(b.apertura));
  for (let i = 1; i < turnos.length; i++) {
    if (turnos[i].dia_semana === turnos[i - 1].dia_semana && turnos[i].apertura < turnos[i - 1].cierre) return validacion('horarios', 'hay turnos que se solapan en el mismo día');
  }
  for (let d = 1; d <= 7; d++) if (turnos.filter((x) => x.dia_semana === d).length > 4) return validacion('horarios', 'un día admite como mucho 4 turnos');
  return turnos;
}

function comprobarDireccion(v: unknown): Direccion | MockResult {
  const d = (v ?? {}) as Record<string, unknown>;
  for (const campo of ['linea1', 'codigo_postal', 'localidad', 'provincia'] as const) {
    if (!texto(d[campo])) return validacion(campo === 'linea1' ? 'direccion' : campo, 'es obligatorio');
  }
  return {
    linea1: texto(d['linea1'])!, linea2: texto(d['linea2']), codigo_postal: texto(d['codigo_postal'])!, localidad: texto(d['localidad'])!,
    provincia: texto(d['provincia'])!, pais: (texto(d['pais']) ?? 'ES').toUpperCase(),
  };
}

function comprobarCapacidad(v: unknown): number | MockResult {
  const n = Number(v);
  return Number.isInteger(n) && n >= 1 && n <= CAPACIDAD_MAXIMA ? n : validacion('capacidad_maxima', `debe estar entre 1 y ${CAPACIDAD_MAXIMA} paquetes`);
}

function comprobarCustodia(v: unknown): number | MockResult {
  const n = Number(v);
  return Number.isInteger(n) && n >= 1 && n <= DIAS_CUSTODIA_MAXIMOS ? n : validacion('dias_custodia', `debe estar entre 1 y ${DIAS_CUSTODIA_MAXIMOS} días`);
}

function comprobarComision(v: unknown, moneda: string): { centimos: number; moneda: string } | MockResult {
  const c = (v ?? {}) as Record<string, unknown>;
  const centimos = Number(c['centimos']);
  if (!Number.isInteger(centimos)) return validacion('comision', 'debe ser un número entero de céntimos');
  if (centimos < 0) return validacion('comision', 'la comisión no puede ser negativa');
  const m = texto(c['moneda'])?.toUpperCase() ?? moneda;
  if (!/^[A-Z]{3}$/.test(m)) return validacion('comision', 'la moneda debe ser un código ISO 4217, como EUR');
  return { centimos, moneda: m };
}

const esError = (v: unknown): v is MockResult => typeof v === 'object' && v !== null && 'status' in v && typeof (v as MockResult).status === 'number';

export class MockPuntos {
  private puntos: PuntoMock[] = semilla();
  private seq = 100;

  constructor(
    private readonly terceros: MockTerceros,
    private readonly cuentas: () => MockAccount[],
    private readonly envios?: MockEnvios,
  ) {}

  /** Ya se han dejado los paquetes de ejemplo del comercio en el simulado de envíos. */
  private sembrado = false;

  reset(): void {
    this.puntos = semilla();
    this.seq = 100;
    this.sembrado = false;
  }

  /**
   * Paquetes ficticios del punto del comercio de ejemplo (PUN-000001). Se dejan la primera vez que el
   * comercio abre sus paquetes, para no cambiar la bandeja de Logística del resto de la demo.
   */
  private sembrarPaquetes(): void {
    const p = this.puntos.find((x) => x.codigo === 'PUN-000001');
    if (this.sembrado || !p || !this.envios) return;
    this.sembrado = true;
    this.envios.sembrarPunto(this.deEntrega(p));
  }

  /** Ficha con los contadores de servicios, entregados y recogidos (hoja del cliente, 21 dic 2026). */
  private conContadores(p: PuntoMock): PuntoMock {
    if (!this.envios) return p;
    return { ...p, contadores: this.envios.contadoresDePunto(p.codigo) };
  }

  private deEntrega(p: PuntoMock): PuntoDeEntregaMock {
    return { codigo: p.codigo, nombre_comercio: p.nombre_comercio, direccion: { ...p.direccion }, dias_custodia: p.dias_custodia, capacidad_maxima: p.capacidad_maxima };
  }

  /**
   * Punto al que se puede mandar un paquete (como envios::interfaz::punto_que_admite): de alta, activo y
   * sin llenar. Devuelve el problema (422 o 409) si no.
   */
  puntoParaEntrega(codigo: string): PuntoDeEntregaMock | MockResult {
    const p = this.puntos.find((x) => x.codigo === codigo.trim().toUpperCase());
    if (!p) return validacion('punto_recogida', 'no existe ese punto de recogida');
    if (p.estado !== 'alta' || !p.activo) return conflicto('ese punto de recogida no admite envíos ahora mismo: elige otro');
    if (this.envios && this.envios.ocupacion(p.codigo) >= p.capacidad_maxima) return conflicto('ese punto de recogida está lleno: elige otro');
    return this.deEntrega(p);
  }

  /** GET /puntos/disponibles: pública (RF-63). null si la ruta no es de aquí. */
  handlePublic(method: string, route: string, q: URLSearchParams): MockResult | null {
    if (method !== 'GET' || route !== '/puntos/disponibles') return null;
    const cp = texto(q.get('codigo_postal'));
    if (cp && (cp.length > 10 || !/^[A-Za-z0-9]+$/.test(cp))) return validacion('codigo_postal', 'debe ser un código postal o su comienzo');
    const loc = texto(q.get('localidad'))?.toLowerCase() ?? null;
    const filas = this.puntos
      .filter((p) => p.estado === 'alta' && p.activo)
      .filter((p) => !cp || p.direccion.codigo_postal.startsWith(cp))
      .filter((p) => !loc || p.direccion.localidad.toLowerCase().includes(loc))
      .sort((a, b) => a.nombre_comercio.localeCompare(b.nombre_comercio))
      .map((p) => ({ codigo: p.codigo, nombre_comercio: p.nombre_comercio, direccion: { ...p.direccion }, horarios: p.horarios.map((x) => ({ ...x })) }));
    return this.pagina(filas, q);
  }

  /** Rutas con sesión de /puntos/... null si la ruta no es de aquí. */
  handle(method: string, route: string, q: URLSearchParams, body: unknown, actor: ActorPuntos): MockResult | null {
    if (route.startsWith('/envios/mi-punto/')) return this.paquetesMiPunto(method, route, (body ?? {}) as Record<string, string>, actor);
    if (!route.startsWith('/puntos/')) return null;
    const r = this.route(method, route, q, (body ?? {}) as Record<string, unknown>, actor);
    // Como por HTTP: cada respuesta es una copia, nunca el objeto guardado.
    return r && r.body !== undefined ? { ...r, body: structuredClone(r.body) } : r;
  }

  /** /envios/mi-punto/paquetes… del comercio (puntos.mi_punto_gestionar; RF-64, P-14). */
  private paquetesMiPunto(method: string, route: string, b: Record<string, string>, actor: ActorPuntos): MockResult | null {
    if (!this.envios) return null;
    if (!actor.permissions.includes('puntos.mi_punto_gestionar')) return prohibido('puntos.mi_punto_gestionar');
    const p = this.puntos.find((x) => x.usuario_id === actor.id);
    if (!p) return noEncontrado('punto de recogida de tu cuenta');
    this.sembrarPaquetes();
    const punto = this.deEntrega(p);
    if (route === '/envios/mi-punto/paquetes' && method === 'GET') return this.envios.paquetesDePunto(punto);
    const m = route.match(/^\/envios\/mi-punto\/paquetes\/([^/]+)\/(llegada|entrega)$/);
    if (!m || method !== 'POST') return null;
    const r = m[2] === 'llegada' ? this.envios.llegadaAPunto(punto, m[1], p.nombre_comercio) : this.envios.entregaEnPunto(punto, m[1], b, p.nombre_comercio);
    return r.body !== undefined ? { ...r, body: structuredClone(r.body) } : r;
  }

  private route(method: string, route: string, q: URLSearchParams, b: Record<string, unknown>, actor: ActorPuntos): MockResult | null {
    const puede = (p: string) => actor.permissions.includes(`puntos.${p}`);
    if (route === '/puntos/mi-punto' && method === 'GET') {
      if (!puede('mi_punto_gestionar')) return prohibido('puntos.mi_punto_gestionar');
      const p = this.puntos.find((x) => x.usuario_id === actor.id);
      return p ? { status: 200, body: this.conContadores(p) } : noEncontrado('la cuenta no está vinculada a ningún punto');
    }
    if (route === '/puntos/puntos') {
      if (method === 'GET') return puede('puntos_ver') ? this.listar(q) : prohibido('puntos.puntos_ver');
      if (method === 'POST') return puede('puntos_crear') ? this.crear(b) : prohibido('puntos.puntos_crear');
      return null;
    }
    const m = route.match(/^\/puntos\/puntos\/([^/]+)(?:\/(reactivar|activar|desactivar|cuenta|eliminar))?$/);
    if (!m) return null;
    const accion = m[2] ?? null;
    const p = this.puntos.find((x) => x.id === decodeURIComponent(m[1]));

    if (!accion && method === 'GET') {
      if (!puede('puntos_ver')) return prohibido('puntos.puntos_ver');
      return p ? { status: 200, body: this.conContadores(p) } : noEncontrado();
    }
    if (!accion && method === 'PATCH') {
      if (!puede('puntos_modificar')) return prohibido('puntos.puntos_modificar');
      return p ? this.modificar(p, b) : noEncontrado();
    }
    if ((!accion && method === 'DELETE') || (accion === 'reactivar' && method === 'POST')) {
      if (!puede('puntos_dar_baja')) return prohibido('puntos.puntos_dar_baja');
      if (!p) return noEncontrado();
      const baja = method === 'DELETE';
      if (baja === (p.estado === 'baja')) return conflicto(baja ? 'el punto ya está dado de baja' : 'el punto no está dado de baja');
      const motivo = texto(q.get('motivo'));
      if (motivo && motivo.length > 255) return validacion('motivo', 'admite hasta 255 caracteres');
      Object.assign(p, baja ? { estado: 'baja', fecha_baja: new Date().toISOString().slice(0, 10), motivo_baja: motivo } : { estado: 'alta', fecha_baja: null, motivo_baja: null });
      return { status: 204 };
    }
    if ((accion === 'activar' || accion === 'desactivar') && method === 'POST') {
      if (!puede('puntos_modificar')) return prohibido('puntos.puntos_modificar');
      if (!p) return noEncontrado();
      if (p.estado === 'baja') return conflicto('el punto está dado de baja: reactívalo antes');
      const activo = accion === 'activar';
      if (p.activo === activo) return conflicto(activo ? 'el punto ya está activo' : 'el punto ya está desactivado');
      p.activo = activo;
      return { status: 204 };
    }
    if (accion === 'cuenta' && (method === 'POST' || method === 'DELETE')) {
      if (!puede('puntos_modificar')) return prohibido('puntos.puntos_modificar');
      if (!p) return noEncontrado();
      if (method === 'DELETE') {
        if (!p.usuario_id) return conflicto('el punto no tenía cuenta vinculada');
        p.usuario_id = null;
        return { status: 204 };
      }
      const id = texto(b['usuario_id']);
      if (!id || !/^\d+$/.test(id)) return validacion('usuario_id', 'debe ser el identificador de una cuenta');
      const cuenta = this.cuentas().find((u) => u.id === id);
      if (!cuenta || cuenta.type !== 'comercio' || cuenta.status !== 'activo') return validacion('usuario_id', 'no es una cuenta de comercio activa');
      const otro = this.puntos.find((x) => x.usuario_id === id);
      if (otro) return conflicto(otro.id === p.id ? 'la cuenta ya está vinculada a este punto' : 'la cuenta ya está vinculada a otro punto');
      p.usuario_id = id;
      return { status: 204 };
    }
    if (accion === 'eliminar' && method === 'POST') {
      if (!puede('puntos_eliminar')) return prohibido('puntos.puntos_eliminar');
      if (!p) return noEncontrado();
      if (p.estado !== 'baja') return conflicto('solo se puede eliminar un punto dado de baja');
      this.puntos = this.puntos.filter((x) => x !== p);
      return { status: 204 };
    }
    return null;
  }

  private pagina<T>(todos: T[], q: URLSearchParams): MockResult {
    const pagina = Number(q.get('pagina') ?? 1);
    const tam = Number(q.get('tam') ?? 50);
    if (!Number.isInteger(pagina) || pagina < 1) return validacion('pagina', 'empieza en 1');
    if (!Number.isInteger(tam) || tam < 1 || tam > 200) return validacion('tam', 'va de 1 a 200');
    return { status: 200, body: { datos: todos.slice((pagina - 1) * tam, pagina * tam), pagina, tam, total: todos.length } };
  }

  private listar(q: URLSearchParams): MockResult {
    const estado = q.get('estado');
    const activo = q.get('activo');
    const buscar = texto(q.get('buscar'))?.toLowerCase() ?? null;
    const filas = this.puntos
      .filter((p) => !estado || p.estado === estado)
      .filter((p) => activo === null || p.activo === (activo === 'true'))
      .filter((p) => !buscar || [p.codigo, p.nombre_comercio, p.email, p.documento_fiscal].some((c) => c.toLowerCase().includes(buscar)))
      .sort((a, b) => a.nombre_comercio.localeCompare(b.nombre_comercio))
      .map((p) => ({
        id: p.id, codigo: p.codigo, nombre_comercio: p.nombre_comercio, email: p.email, telefono: p.telefono, localidad: p.direccion.localidad,
        provincia: p.direccion.provincia, capacidad_maxima: p.capacidad_maxima, activo: p.activo, estado: p.estado,
      }));
    return this.pagina(filas, q);
  }

  /** POST /puntos/puntos: acepta la solicitud pendiente y crea el punto (RN-13). */
  private crear(b: Record<string, unknown>): MockResult {
    const solicitudId = texto(b['solicitud_id']);
    if (!solicitudId) return validacion('solicitud_id', 'es obligatorio');
    const sol = this.terceros.solicitudParaPunto(solicitudId);
    if (esError(sol)) return sol;
    const doc = documentoFiscal(String(b['documento_fiscal'] ?? ''));
    if (!doc) return validacion('documento_fiscal', 'no es un CIF, DNI o NIE válido');
    if (this.puntos.some((p) => p.documento_fiscal === doc)) return conflicto('ya hay un punto con ese documento fiscal');
    const direccion = comprobarDireccion(b['direccion']);
    if (esError(direccion)) return direccion;
    const capacidad = comprobarCapacidad(b['capacidad_maxima']);
    if (esError(capacidad)) return capacidad;
    const dias = b['dias_custodia'] === undefined || b['dias_custodia'] === null ? DIAS_CUSTODIA_POR_DEFECTO : comprobarCustodia(b['dias_custodia']);
    if (esError(dias)) return dias;
    const comision = b['comision'] ? comprobarComision(b['comision'], 'EUR') : { centimos: 0, moneda: 'EUR' };
    if (esError(comision)) return comision;
    const horarios = comprobarHorario(b['horarios'] ?? []);
    if (esError(horarios)) return horarios;
    const id = String(++this.seq);
    const punto: PuntoMock = {
      id, codigo: `PUN-${id.padStart(6, '0')}`, nombre_comercio: texto(b['nombre_comercio']) ?? sol.nombre, documento_fiscal: doc,
      persona_contacto: texto(b['persona_contacto']), email: sol.email, telefono: texto(b['telefono']) ?? sol.telefono, direccion,
      solicitud_id: solicitudId, usuario_id: null, capacidad_maxima: capacidad, dias_custodia: dias, comision, activo: true, estado: 'alta',
      fecha_alta: new Date().toISOString().slice(0, 10), fecha_baja: null, motivo_baja: null, horarios,
    };
    this.puntos.push(punto);
    this.terceros.aceptarComoPunto(solicitudId, texto(b['motivo']));
    return { status: 201, body: { id, codigo: punto.codigo } };
  }

  /** PATCH: solo lo enviado; un texto vacío en contacto o teléfono lo borra. */
  private modificar(p: PuntoMock, b: Record<string, unknown>): MockResult {
    if (!Object.keys(b).length) return validacion('cambios', 'no se ha enviado ningún cambio');
    const c: Partial<PuntoMock> = {};
    if ('nombre_comercio' in b) {
      const n = texto(b['nombre_comercio']);
      if (!n) return validacion('nombre_comercio', 'es obligatorio');
      c.nombre_comercio = n;
    }
    if ('documento_fiscal' in b) {
      const doc = documentoFiscal(String(b['documento_fiscal'] ?? ''));
      if (!doc) return validacion('documento_fiscal', 'no es un CIF, DNI o NIE válido');
      if (this.puntos.some((x) => x !== p && x.documento_fiscal === doc)) return conflicto('ya hay un punto con ese documento fiscal');
      c.documento_fiscal = doc;
    }
    if ('email' in b) {
      const e = texto(b['email']);
      if (!e || !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(e)) return validacion('email', 'no es un correo válido');
      c.email = e.toLowerCase();
    }
    if ('persona_contacto' in b) c.persona_contacto = texto(b['persona_contacto']);
    if ('telefono' in b) c.telefono = texto(b['telefono']);
    if ('direccion' in b) {
      const d = comprobarDireccion(b['direccion']);
      if (esError(d)) return d;
      c.direccion = d;
    }
    if ('capacidad_maxima' in b) {
      const v = comprobarCapacidad(b['capacidad_maxima']);
      if (esError(v)) return v;
      c.capacidad_maxima = v;
    }
    if ('dias_custodia' in b) {
      const v = comprobarCustodia(b['dias_custodia']);
      if (esError(v)) return v;
      c.dias_custodia = v;
    }
    if ('comision' in b) {
      const v = comprobarComision(b['comision'], p.comision.moneda);
      if (esError(v)) return v;
      c.comision = v;
    }
    if ('horarios' in b) {
      const v = comprobarHorario(b['horarios']);
      if (esError(v)) return v;
      c.horarios = v;
    }
    Object.assign(p, c);
    return { status: 204 };
  }
}
