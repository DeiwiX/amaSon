import { MockAccount } from './mock-data';

type Result = { status: number; body?: unknown };

/** Apunte tal como lo devuelve GET /api/v1/ident/auditoria (ApunteApi). */
export interface ApunteSimulado {
  id: string;
  momento: string;
  usuario: { id: string; correo: string | null; nombre_visible: string | null } | null;
  modulo: string;
  accion: string;
  entidad: string;
  entidad_id: string | null;
  departamento: string | null;
  valores_antes: Record<string, unknown> | null;
  valores_despues: Record<string, unknown> | null;
  ip: string | null;
  resultado: 'ok' | 'denegado' | 'error';
}

/** Quien consulta: sus permisos y sus roles con departamento, para saber qué ve. */
export interface ActorAuditoria {
  id: string;
  permissions: string[];
  isSuperAdmin: boolean;
  roleAssignments: { role: string; department: string | null }[];
}

export const ACCIONES = ['acceso', 'consulta', 'alta', 'modificacion', 'baja', 'eliminacion', 'descarga', 'permiso', 'inicio_sesion', 'fallo_sesion'];

/** [autor (id de MOCK_USERS o null), horas atrás, módulo, acción, entidad, id, dpto., resultado, después] */
type Semilla = [string | null, number, string, string, string, string | null, string | null, ApunteSimulado['resultado'], Record<string, unknown> | null];

/** Actividad FICTICIA de los últimos días (RF-06), de varios empleados y módulos. */
const SEMILLAS: Semilla[] = [
  ['3', 70, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['3', 69.5, 'almacen', 'alta', 'almacen_movimiento', '118', 'ALM', 'ok', { tipo: 'entrada', articulo: 'ART-0042', cantidad: 24 }],
  ['3', 69, 'almacen', 'modificacion', 'almacen_ubicacion', '12', 'ALM', 'ok', { pasillo: 'B', estanteria: '04' }],
  ['6', 68, 'ident', 'fallo_sesion', 'ident_sesion', null, null, 'denegado', null],
  ['4', 50, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['4', 49, 'docs', 'descarga', 'docs_documento', '31', 'LOG', 'ok', { nombre: 'Hoja de ruta 12-dic.pdf', version: 1 }],
  ['4', 48.5, 'correo', 'alta', 'correo_mensaje', '905', null, 'ok', null],
  ['5', 47, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['5', 46.5, 'pedidos', 'modificacion', 'pedidos_pedido', 'PED-2017', 'LOG', 'ok', { estado: 'preparado' }],
  ['5', 46, 'terceros', 'consulta', '/terceros/clientes/7', null, null, 'denegado', { ruta: '/terceros/clientes/7', permiso: 'terceros.clientes_ver' }],
  ['2', 28.5, 'terceros', 'consulta', 'terceros_cliente', '14', 'VENT', 'ok', null],
  ['2', 27, 'ident', 'acceso', 'ident_sesion', null, null, 'ok', { evento: 'cierre_sesion' }],
  ['2', 30, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['2', 29.5, 'ident', 'permiso', 'ident_usuario_rol', '5', 'LOG', 'ok', { rol: 'LOGISTICA', departamento: 'LOG' }],
  ['2', 29, 'terceros', 'alta', 'terceros_cliente', '14', null, 'ok', { codigo: 'CLI-0014', nombre: 'Transportes Ficticios S.L.' }],
  ['3', 26, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['3', 25.5, 'docs', 'alta', 'docs_documento', '44', 'ALM', 'ok', { nombre: 'Inventario semanal.xlsx', version: 1 }],
  ['3', 25, 'correo', 'alta', 'correo_mensaje', '911', null, 'denegado', null],
  ['4', 6, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['4', 5.5, 'docs', 'consulta', 'docs_documento', '31', 'LOG', 'ok', null],
  ['3', 3, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['3', 2.5, 'almacen', 'baja', 'almacen_ubicacion', '9', 'ALM', 'ok', { motivo: 'Estantería retirada' }],
  [null, 1, 'notif', 'modificacion', 'notif_aviso', '77', null, 'ok', { estado: 'enviado' }],
];

/**
 * Auditoría del backend simulado (RF-106, PI-94), con las reglas de backend/modulos/ident/src/auditoria.rs:
 *   - administración (superadministrador o rol ADMIN) ve todos los apuntes;
 *   - un jefe de departamento, los de datos de su departamento y los de lo que hacen quienes hoy
 *     tienen un rol en él (P-11);
 *   - cada consulta queda, a su vez, apuntada (P-05), después de leer.
 * Del correo no se guarda contenido ni destinatarios (PI-112). Estado solo en memoria; datos ficticios.
 */
export class MockAuditoria {
  private apuntes: ApunteSimulado[] = [];
  private seq = 0;

  constructor(
    private readonly usuarios: () => MockAccount[],
    /** Roles vigentes de una cuenta (los de MockIdent, que cambian al asignar o retirar). */
    private readonly rolesDe: (u: MockAccount) => { rol: string; departamento: string | null }[] = (u) => u.roles,
  ) {
    this.reset();
  }

  reset(): void {
    this.seq = 0;
    const ahora = Date.now();
    this.apuntes = SEMILLAS.map(([autor, horas, modulo, accion, entidad, entidadId, dpto, resultado, despues]) =>
      this.crear(autor, new Date(ahora - horas * 3600_000).toISOString(), modulo, accion, entidad, entidadId, dpto, resultado, null, despues && structuredClone(despues)),
    );
  }

  /** Apunta una operación hecha en el simulado (alta, cambio, inicio de sesión…). */
  registrar(
    autor: string | null,
    modulo: string,
    accion: string,
    entidad: string,
    opciones: { entidadId?: string | null; departamento?: string | null; resultado?: ApunteSimulado['resultado']; antes?: Record<string, unknown> | null; despues?: Record<string, unknown> | null } = {},
  ): void {
    this.apuntes.push(
      this.crear(autor, new Date().toISOString(), modulo, accion, entidad, opciones.entidadId ?? null, opciones.departamento ?? null,
        opciones.resultado ?? 'ok', opciones.antes ?? null, opciones.despues ?? null),
    );
  }

  /** GET /ident/auditoria. null si la ruta no es de aquí. */
  handle(method: string, route: string, q: URLSearchParams, actor: ActorAuditoria): Result | null {
    if (method !== 'GET' || route !== '/ident/auditoria') return null;
    const pagina = Number(q.get('pagina') ?? 1);
    const tam = Number(q.get('tam') ?? 50);
    if (!Number.isInteger(pagina) || pagina < 1) return validacion('pagina', 'Debe ser 1 o mayor');
    if (!Number.isInteger(tam) || tam < 1 || tam > 200) return validacion('tam', 'Entre 1 y 200');
    const desde = instante(q.get('desde'), false);
    const hasta = instante(q.get('hasta'), true);
    if (desde === undefined) return validacion('desde', 'Fecha no válida');
    if (hasta === undefined) return validacion('hasta', 'Fecha no válida');
    if (desde !== null && hasta !== null && hasta <= desde) return validacion('hasta', 'Debe ser posterior a «desde»');
    const accion = texto(q.get('accion'));
    if (accion && !ACCIONES.includes(accion)) return validacion('accion', 'Acción desconocida');
    const usuario = texto(q.get('usuario'));
    const modulo = texto(q.get('modulo'));
    const departamento = texto(q.get('departamento'));
    const resultado = texto(q.get('resultado'));
    const pedido = { desde: q.get('desde'), hasta: q.get('hasta'), usuario, modulo, accion, departamento, resultado, pagina };

    if (!actor.permissions.includes('ident.auditoria_ver')) {
      this.registrar(actor.id, 'ident', 'consulta', 'nucleo_auditoria', { resultado: 'denegado', despues: pedido });
      return { status: 403, body: { type: 'about:blank', title: 'No tienes permiso para esta acción', status: 403, detail: 'No tienes permiso para esta acción', codigo: 'prohibido' } };
    }
    const todo = actor.isSuperAdmin || actor.roleAssignments.some((r) => r.role === 'ADMIN');
    const propios = actor.roleAssignments.filter((r) => r.role === 'JEFE_DEPTO' && r.department).map((r) => r.department as string);
    if (!todo && departamento && !propios.includes(departamento)) {
      this.registrar(actor.id, 'ident', 'consulta', 'nucleo_auditoria', { resultado: 'denegado', despues: pedido });
      return { status: 403, body: { type: 'about:blank', title: 'No tienes permiso para esta acción', status: 403, detail: 'Solo puedes consultar la auditoría de tu departamento', codigo: 'prohibido' } };
    }
    const miembros = new Set(
      this.usuarios().filter((u) => this.rolesDe(u).some((r) => r.departamento && propios.includes(r.departamento))).map((u) => u.id),
    );

    const filas = this.apuntes
      .filter((a) => todo || (a.departamento !== null && propios.includes(a.departamento)) || (a.usuario !== null && miembros.has(a.usuario.id)))
      .filter((a) => desde === null || Date.parse(a.momento) >= desde)
      .filter((a) => hasta === null || Date.parse(a.momento) < hasta)
      .filter((a) => !usuario || a.usuario?.id === usuario)
      .filter((a) => !modulo || a.modulo === modulo)
      .filter((a) => !accion || a.accion === accion)
      .filter((a) => !departamento || a.departamento === departamento)
      .filter((a) => !resultado || a.resultado === resultado)
      .sort((a, b) => b.momento.localeCompare(a.momento) || Number(b.id) - Number(a.id));
    const datos = filas.slice((pagina - 1) * tam, pagina * tam).map((a) => structuredClone(a));
    // P-05: la propia consulta queda apuntada, después de leer para no verse a sí misma.
    this.registrar(actor.id, 'ident', 'consulta', 'nucleo_auditoria', { despues: pedido });
    return { status: 200, body: { datos, pagina, tam, total: filas.length } };
  }

  private crear(
    autor: string | null, momento: string, modulo: string, accion: string, entidad: string, entidadId: string | null,
    departamento: string | null, resultado: ApunteSimulado['resultado'], antes: Record<string, unknown> | null, despues: Record<string, unknown> | null,
  ): ApunteSimulado {
    const cuenta = autor ? this.usuarios().find((u) => u.id === autor) : undefined;
    return {
      id: String(++this.seq),
      momento,
      usuario: autor ? { id: autor, correo: cuenta?.email ?? null, nombre_visible: cuenta?.fullName ?? null } : null,
      modulo, accion, entidad, entidad_id: entidadId, departamento,
      valores_antes: antes, valores_despues: despues,
      ip: autor ? '10.0.0.' + (Number(autor) + 20) : null,
      resultado,
    };
  }
}

function texto(v: string | null): string | null {
  const t = v?.trim();
  return t ? t : null;
}

/**
 * Como el servidor: una fecha AAAA-MM-DD es en UTC y, en `hasta`, incluye el día entero; una fecha y
 * hora ISO 8601 se toma tal cual. null si no viene; undefined si no se entiende.
 */
function instante(v: string | null, hasta: boolean): number | null | undefined {
  const t = texto(v);
  if (!t) return null;
  if (/^\d{4}-\d{2}-\d{2}$/.test(t)) {
    const ms = Date.parse(`${t}T00:00:00Z`);
    if (Number.isNaN(ms)) return undefined;
    return hasta ? ms + 86_400_000 : ms;
  }
  const ms = Date.parse(t);
  return Number.isNaN(ms) ? undefined : ms;
}

function validacion(campo: string, detail: string): Result {
  return { status: 422, body: { type: 'about:blank', title: 'Datos no válidos', status: 422, detail, codigo: 'validacion', campo } };
}
