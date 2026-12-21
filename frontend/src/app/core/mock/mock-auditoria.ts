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

export const ACCIONES = [
  'acceso', 'consulta', 'alta', 'modificacion', 'baja', 'eliminacion', 'descarga', 'permiso', 'inicio_sesion', 'fallo_sesion',
  'cierre_sesion', 'envio', 'recepcion',
];

/** Grupos del filtro `tipo`, con las mismas condiciones que nucleo::auditoria::TipoApunte. */
export const TIPOS: Record<string, (a: ApunteSimulado) => boolean> = {
  sesion: (a) => ['inicio_sesion', 'fallo_sesion', 'cierre_sesion'].includes(a.accion),
  correo: (a) => a.modulo === 'correo' && (['envio', 'recepcion'].includes(a.accion) || a.entidad === 'correo_mensaje'),
  ftp: (a) => a.modulo === 'sftp' || a.valores_despues?.['canal'] === 'sftp',
  documentos: (a) => a.modulo === 'docs',
  datos: (a) => ['alta', 'modificacion', 'baja', 'eliminacion'].includes(a.accion),
  permisos: (a) => a.accion === 'permiso',
  consultas: (a) => ['acceso', 'consulta', 'descarga'].includes(a.accion),
};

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
  ['4', 48.5, 'correo', 'envio', 'correo_mensaje', '905', null, 'ok', { canal: 'aplicacion', de: 'luis.romero@amason.es', para: ['ana.garcia@amason.es'], externos: 0, adjuntos: 1 }],
  [null, 48, 'correo', 'recepcion', 'correo_mensaje', '906', null, 'ok', { canal: 'exterior', de: 'proveedor@ejemplo.com', para: ['compras@amason.es'], carpeta: 'entrada' }],
  ['4', 47.8, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', { canal: 'sftp' }],
  ['4', 47.7, 'sftp', 'alta', 'sftp', null, 'LOG', 'ok', { operacion: 'subir', ruta: '/LOG/Rutas/hoja-14-dic.pdf' }],
  ['4', 47.6, 'sftp', 'baja', 'sftp', null, 'LOG', 'denegado', { operacion: 'borrar', ruta: '/LOG/Rutas/inventario-ajeno.xlsx' }],
  ['5', 47, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['5', 46.5, 'pedidos', 'modificacion', 'pedidos_pedido', 'PED-2017', 'LOG', 'ok', { estado: 'preparado' }],
  ['5', 46, 'terceros', 'consulta', '/terceros/clientes/7', null, null, 'denegado', { ruta: '/terceros/clientes/7', permiso: 'terceros.clientes_ver' }],
  ['2', 28.5, 'terceros', 'consulta', 'terceros_cliente', '14', 'VENT', 'ok', null],
  ['2', 27, 'ident', 'cierre_sesion', 'ident_sesion', null, null, 'ok', { canal: 'web' }],
  ['2', 30, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['2', 29.5, 'ident', 'permiso', 'ident_usuario_rol', '5', 'LOG', 'ok', { rol: 'LOGISTICA', departamento: 'LOG' }],
  ['2', 29, 'terceros', 'alta', 'terceros_cliente', '14', null, 'ok', { codigo: 'CLI-0014', nombre: 'Transportes Ficticios S.L.' }],
  ['3', 26, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['3', 25.5, 'docs', 'alta', 'docs_documento', '44', 'ALM', 'ok', { nombre: 'Inventario semanal.xlsx', version: 1 }],
  ['3', 25, 'correo', 'recepcion', 'correo_mensaje', null, null, 'denegado', { canal: 'exterior', de: 'desconocido@ejemplo.com', motivo: 'remitente sin dar de alta' }],
  ['4', 6, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['4', 5.5, 'docs', 'consulta', 'docs_documento', '31', 'LOG', 'ok', null],
  ['3', 3, 'ident', 'inicio_sesion', 'ident_sesion', null, null, 'ok', null],
  ['3', 2.5, 'almacen', 'baja', 'almacen_ubicacion', '9', 'ALM', 'ok', { motivo: 'Estantería retirada' }],
  [null, 1, 'notif', 'modificacion', 'notif_aviso', '77', null, 'ok', { estado: 'enviado' }],
];

/**
 * Auditoría del backend simulado (RF-106, PI-94), con las reglas de backend/modulos/ident/src/auditoria.rs:
 *   - solo administración (superadministrador o rol ADMIN) ve y exporta los apuntes, aunque otro rol
 *     tenga el permiso (P-11, cambiada en la hoja del cliente el 21 dic 2026);
 *   - filtros combinables por tipo, usuario, fechas, módulo, acción, departamento y resultado
 *     («fallido» = denegado o error);
 *   - cada consulta queda, a su vez, apuntada (P-05), después de leer.
 * Del correo se guardan remitente y destinatarios, nunca asunto ni contenido (PI-112). Estado solo en
 * memoria; datos ficticios.
 */
export class MockAuditoria {
  private apuntes: ApunteSimulado[] = [];
  private seq = 0;

  constructor(private readonly usuarios: () => MockAccount[]) {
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

  /** GET /ident/auditoria y GET /ident/auditoria/exportar. null si la ruta no es de aquí. */
  handle(method: string, route: string, q: URLSearchParams, actor: ActorAuditoria): Result | null {
    if (method !== 'GET') return null;
    if (route === '/ident/auditoria/exportar') return this.exportar(q, actor);
    if (route !== '/ident/auditoria') return null;
    const pagina = Number(q.get('pagina') ?? 1);
    const tam = Number(q.get('tam') ?? 50);
    if (!Number.isInteger(pagina) || pagina < 1) return validacion('pagina', 'Debe ser 1 o mayor');
    if (!Number.isInteger(tam) || tam < 1 || tam > 200) return validacion('tam', 'Entre 1 y 200');
    const filas = this.filtrar(q, actor, 'consulta', { pagina });
    if (!Array.isArray(filas)) return filas;
    const datos = filas.slice((pagina - 1) * tam, pagina * tam).map((a) => structuredClone(a));
    // P-05: la propia consulta queda apuntada, después de leer para no verse a sí misma.
    this.registrar(actor.id, 'ident', 'consulta', 'nucleo_auditoria', { despues: { ...this.pedido(q), pagina } });
    return { status: 200, body: { datos, pagina, tam, total: filas.length } };
  }

  /**
   * GET /ident/auditoria/exportar?formato=csv|pdf (hoja del cliente, 21 dic 2026): los mismos filtros,
   * hasta 10.000 apuntes, y la descarga queda apuntada. El PDF simulado solo lleva el resumen.
   */
  private exportar(q: URLSearchParams, actor: ActorAuditoria): Result {
    const formato = (q.get('formato') ?? 'csv').trim().toLowerCase();
    if (formato !== 'csv' && formato !== 'pdf') return validacion('formato', 'csv o pdf');
    const filas = this.filtrar(q, actor, 'descarga', { formato: 'exportación' });
    if (!Array.isArray(filas)) return filas;
    const lista = filas.slice(0, 10_000);
    this.registrar(actor.id, 'ident', 'descarga', 'nucleo_auditoria', { despues: { ...this.pedido(q), formato: 'exportación' } });
    if (formato === 'pdf') return { status: 200, body: new Blob([pdfSimulado(`amaSon - Auditoria (simulada): ${lista.length} apuntes`)], { type: 'application/pdf' }) };
    const celda = (v: unknown): string => {
      let t = v === null || v === undefined ? '' : typeof v === 'string' ? v : JSON.stringify(v);
      if (/^[=+\-@\t]/.test(t)) t = "'" + t;
      return /[;"\n\r]/.test(t) ? `"${t.replace(/"/g, '""')}"` : t;
    };
    const cab = 'id;momento_utc;usuario_id;usuario;modulo;accion;entidad;entidad_id;departamento;resultado;ip;valores';
    const lineas = lista.map((a) => [
      a.id, a.momento, a.usuario?.id ?? '', a.usuario?.nombre_visible ?? a.usuario?.correo ?? '', a.modulo, a.accion, a.entidad,
      a.entidad_id ?? '', a.departamento ?? '', a.resultado, a.ip ?? '',
      a.valores_antes || a.valores_despues ? { antes: a.valores_antes, despues: a.valores_despues } : '',
    ].map(celda).join(';'));
    return { status: 200, body: new Blob(['\uFEFF' + [cab, ...lineas].join('\r\n') + '\r\n'], { type: 'text/csv;charset=utf-8' }) };
  }

  private pedido(q: URLSearchParams): Record<string, unknown> {
    return {
      desde: q.get('desde'), hasta: q.get('hasta'), usuario: texto(q.get('usuario')), modulo: texto(q.get('modulo')),
      accion: texto(q.get('accion')), departamento: texto(q.get('departamento')), resultado: texto(q.get('resultado')),
      tipo: texto(q.get('tipo')),
    };
  }

  /** Comprueba filtros y permisos y devuelve los apuntes que ve `actor`, del más reciente al más antiguo. */
  private filtrar(q: URLSearchParams, actor: ActorAuditoria, apunte: 'consulta' | 'descarga', extra: Record<string, unknown>): Result | ApunteSimulado[] {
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
    if (resultado && !['ok', 'denegado', 'error', 'fallido'].includes(resultado)) return validacion('resultado', 'Debe ser ok, denegado, error o fallido');
    const tipo = texto(q.get('tipo'));
    if (tipo && !(tipo in TIPOS)) return validacion('tipo', 'Debe ser sesion, correo, ftp, documentos, datos, permisos o consultas');
    const pedido = { ...this.pedido(q), ...extra };

    const administracion = actor.isSuperAdmin || actor.roleAssignments.some((r) => r.role === 'ADMIN');
    if (!actor.permissions.includes('ident.auditoria_ver') || !administracion) {
      this.registrar(actor.id, 'ident', apunte, 'nucleo_auditoria', { resultado: 'denegado', despues: pedido });
      return { status: 403, body: { type: 'about:blank', title: 'No tienes permiso para esta acción', status: 403, detail: 'Solo administración puede consultar la auditoría', codigo: 'prohibido' } };
    }

    return this.apuntes
      .filter((a) => desde === null || Date.parse(a.momento) >= desde)
      .filter((a) => hasta === null || Date.parse(a.momento) < hasta)
      .filter((a) => !usuario || a.usuario?.id === usuario)
      .filter((a) => !modulo || a.modulo === modulo)
      .filter((a) => !accion || a.accion === accion)
      .filter((a) => !departamento || a.departamento === departamento)
      .filter((a) => !resultado || a.resultado === resultado || (resultado === 'fallido' && a.resultado !== 'ok'))
      .filter((a) => !tipo || TIPOS[tipo](a))
      .sort((a, b) => b.momento.localeCompare(a.momento) || Number(b.id) - Number(a.id));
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

/** PDF de una página con una línea de texto (solo ASCII): basta para la demo. */
function pdfSimulado(linea: string): string {
  const flujo = `BT /F1 14 Tf 60 520 Td (${linea.replace(/[()\\]/g, '')}) Tj ET`;
  const objetos = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 842 595] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>',
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>',
    `<< /Length ${flujo.length} >>\nstream\n${flujo}\nendstream`,
  ];
  let pdf = '%PDF-1.4\n';
  const offsets: number[] = [];
  objetos.forEach((o, i) => {
    offsets.push(pdf.length);
    pdf += `${i + 1} 0 obj\n${o}\nendobj\n`;
  });
  const xref = pdf.length;
  pdf += `xref\n0 ${objetos.length + 1}\n0000000000 65535 f \n`;
  for (const o of offsets) pdf += `${String(o).padStart(10, '0')} 00000 n \n`;
  return pdf + `trailer\n<< /Size ${objetos.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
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
