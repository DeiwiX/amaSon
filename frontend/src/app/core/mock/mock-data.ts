import { Message, Recipient } from '../../features/mail/data/mail.models';

/**
 * Datos FICTICIOS para el backend simulado (RF-06: nunca datos reales).
 * Credenciales de prueba: ver docs/INTEGRACION.md.
 */
export const MOCK_PASSWORD = 'amason-demo-2026';

/** IDs de paquete ficticios que reconoce el backend simulado. */
/** Pedidos de prueba y el envío que los lleva (pedido comercial ≠ envío, RF-18). */
export const MOCK_PEDIDOS: Record<string, string> = { 'PED-2038': 'AMS-2038', 'PED-2017': 'AMS-2017', 'PED-2041': 'AMS-2041' };

/**
 * Cuentas ficticias con los roles y departamentos del backend real (ident_rol, ident_departamento).
 * Los permisos NO se guardan aquí: salen de la matriz aprobada, igual que en el frontend.
 */
export interface MockAccount {
  id: string;
  fullName: string;
  email: string;
  type: 'interno' | 'cliente' | 'comercio';
  status: 'activo' | 'bloqueado' | 'baja';
  superadmin: boolean;
  mustChangePassword: boolean;
  roles: { rol: string; departamento: string | null }[];
}

export const MOCK_USERS: MockAccount[] = [
  { id: '1', fullName: 'Irene Vidal Soto', email: 'irene.vidal@amason.es', type: 'interno', status: 'activo', superadmin: true, mustChangePassword: false,
    roles: [{ rol: 'SUPERADMIN', departamento: null }] },
  { id: '2', fullName: 'Ernesto Cazzo Ruiz', email: 'ernesto.cazzo@amason.es', type: 'interno', status: 'activo', superadmin: false, mustChangePassword: false,
    roles: [{ rol: 'ADMIN', departamento: 'ADM' }] },
  { id: '3', fullName: 'Lucía Moreno Prieto', email: 'lucia.moreno@amason.es', type: 'interno', status: 'activo', superadmin: false, mustChangePassword: false,
    roles: [{ rol: 'JEFE_DEPTO', departamento: 'ALM' }, { rol: 'ALMACEN', departamento: 'ALM' }] },
  { id: '4', fullName: 'Sergio Pardo Lozano', email: 'sergio.pardo@amason.es', type: 'interno', status: 'activo', superadmin: false, mustChangePassword: false,
    roles: [{ rol: 'REPARTIDOR', departamento: 'LOG' }] },
  { id: '5', fullName: 'Nerea Castro Gil', email: 'nerea.castro@amason.es', type: 'interno', status: 'activo', superadmin: false, mustChangePassword: true,
    roles: [{ rol: 'LOGISTICA', departamento: 'LOG' }] },
  { id: '6', fullName: 'Tomás León Vega', email: 'tomas.leon@amason.es', type: 'interno', status: 'baja', superadmin: false, mustChangePassword: false,
    roles: [{ rol: 'ALMACEN', departamento: 'ALM' }] },
  { id: '7', fullName: 'Laura Prueba Gómez', email: 'cliente@ejemplo.test', type: 'cliente', status: 'activo', superadmin: false, mustChangePassword: false,
    roles: [{ rol: 'CLIENTE', departamento: null }] },
  // Cuenta del comercio del punto de recogida PUN-000001 (P-14): entra a «Mi punto».
  { id: '8', fullName: 'Estanco Teatinos', email: 'comercio@ejemplo.test', type: 'comercio', status: 'activo', superadmin: false, mustChangePassword: false,
    roles: [{ rol: 'COMERCIO', departamento: null }] },
];

/** Roles del backend (migración ident_datos_iniciales). */
export const MOCK_ROLES: [string, string, string][] = [
  ['SUPERADMIN', 'Superadministrador', 'Administración general del sistema.'],
  ['ADMIN', 'Administrador', 'Gestión del sistema, permisos y colaboradores.'],
  ['ADMINISTRATIVO', 'Administrativo', 'Información, documentos, clientes y facturas.'],
  ['LOGISTICA', 'Empleado de logística', 'Pedidos, paquetes y operaciones logísticas.'],
  ['ALMACEN', 'Empleado de almacén', 'Inventario, entradas y salidas.'],
  ['REPARTIDOR', 'Repartidor', 'Entregas, recogidas, rutas y confirmaciones.'],
  ['CLIENTE', 'Cliente registrado', 'Envíos, historial, facturas y devoluciones.'],
  ['COMERCIO', 'Comercio colaborador', 'Gestión de paquetes en puntos físicos de recogida.'],
  ['COMPRAS', 'Empleado de compras', 'Artículos, proveedores y compras.'],
  ['VENTAS', 'Empleado de ventas', 'Clientes y pedidos comerciales.'],
  ['CONTABILIDAD', 'Empleado de contabilidad', 'Facturación, albaranes y operaciones económicas.'],
  ['JEFE_DEPTO', 'Jefe de departamento', 'Acceso transversal a documentos de otros departamentos (RN-24).'],
];

/** Módulos que el simulado dice tener activos (el servidor real, de momento, solo `ident`). */
export const MOCK_MODULES = [
  { codigo: 'ident', nombre: 'Identidad y acceso', version: '0.1.0' },
  { codigo: 'correo', nombre: 'Correo interno', version: 'simulado' },
  { codigo: 'envios', nombre: 'Envíos', version: 'simulado' },
  { codigo: 'marketplace', nombre: 'Marketplace', version: 'simulado' },
  { codigo: 'reparto', nombre: 'Reparto', version: 'simulado' },
  { codigo: 'pedidos', nombre: 'Pedidos', version: 'simulado' },
  { codigo: 'terceros', nombre: 'Clientes y proveedores', version: 'simulado' },
  { codigo: 'docs', nombre: 'Gestión documental', version: 'simulado' },
  { codigo: 'rrhh', nombre: 'Recursos humanos', version: 'simulado' },
  { codigo: 'flota', nombre: 'Flota', version: 'simulado' },
  { codigo: 'almacen', nombre: 'Almacén e inventario', version: 'simulado' },
  { codigo: 'facturacion', nombre: 'Facturación y cobros', version: 'simulado' },
  { codigo: 'compras', nombre: 'Compras a proveedores', version: 'simulado' },
  { codigo: 'puntos', nombre: 'Puntos de recogida', version: 'simulado' },
  { codigo: 'notif', nombre: 'Avisos', version: 'simulado' },
];

export const MOCK_RECIPIENTS: Recipient[] = [
  { kind: 'user', id: 'u-ernesto', name: 'Ernesto Cazzo', email: 'ernesto.cazzo@amason.es', department: 'Gestión' },
  { kind: 'user', id: 'u-lucia', name: 'Lucía Moreno', email: 'lucia.moreno@amason.es', department: 'Almacén' },
  { kind: 'user', id: 'u-daniel', name: 'Daniel Ruiz', email: 'daniel.ruiz@amason.es', department: 'Logística' },
  { kind: 'user', id: 'u-marta', name: 'Marta Gil', email: 'marta.gil@amason.es', department: 'Contabilidad' },
  { kind: 'user', id: 'u-sergio', name: 'Sergio Pardo', email: 'sergio.pardo@amason.es', department: 'Reparto' },
  { kind: 'user', id: 'u-ana', name: 'Ana Torres', email: 'ana.torres@amason.es', department: 'Recursos Humanos' },
  { kind: 'department', id: 'd-log', name: 'Logística', email: 'logistica@amason.es', department: 'Logística' },
  { kind: 'department', id: 'd-alm', name: 'Almacén', email: 'almacen@amason.es', department: 'Almacén' },
];

const addr = (r: Recipient) => ({ userId: r.id ?? null, name: r.name, email: r.email });
const [ernesto, lucia, daniel, marta, sergio, ana, logistica, almacen] = MOCK_RECIPIENTS;

function msg(partial: Partial<Message> & Pick<Message, 'id' | 'from' | 'subject' | 'bodyText' | 'sentAt'>): Message {
  return {
    threadId: partial.id,
    folderId: 'inbox',
    to: [addr(ernesto)],
    cc: [],
    snippet: partial.bodyText.slice(0, 140),
    isRead: false,
    isStarred: false,
    hasAttachments: false,
    attachments: [],
    inReplyTo: null,
    bodyHtml: null,
    ...partial,
  };
}

/** Buzón inicial de Ernesto Cazzo (Gestión). Se copia en cada arranque del mock. */
export function seedMessages(): Message[] {
  return [
    msg({
      id: 'm-1001',
      from: addr(lucia),
      subject: 'Pedido PED-2041 preparado en el muelle 2',
      bodyText: 'Hola Ernesto:\n\nEl pedido PED-2041 ya está preparado en el muelle 2. ¿Confirmas que sale hoy en la ruta de la tarde?\n\nUn saludo,\nLucía',
      sentAt: '2026-12-11T09:42:00Z',
    }),
    msg({
      id: 'm-1002',
      from: addr(daniel),
      to: [addr(logistica), addr(ernesto)],
      subject: 'Dirección del pedido PED-2038',
      bodyText: '¿Alguien de Gestión puede confirmar la dirección de entrega del PED-2038? El cliente ha llamado para cambiarla.',
      sentAt: '2026-12-11T09:15:00Z',
    }),
    msg({
      id: 'm-1003',
      from: addr(marta),
      subject: 'Facturas pendientes de la semana',
      bodyText: 'Te adjunto el listado de facturas pendientes. Revísalo cuando puedas, por favor.',
      sentAt: '2026-12-10T16:20:00Z',
      hasAttachments: true,
      attachments: [{ id: 'a-1', fileName: 'facturas-pendientes.xlsx', mimeType: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', sizeBytes: 48213 }],
      isStarred: true,
      cc: [addr(ana)],
    }),
    msg({
      id: 'm-1004',
      from: addr(sergio),
      subject: 'Re: Entrega del PED-2017 por la tarde',
      bodyText: 'Anotado, paso el PED-2017 al final de la ruta para entregarlo después de las 16:00.',
      sentAt: '2026-12-08T11:10:00Z',
      isRead: true,
    }),
    msg({
      id: 'm-1005',
      from: addr(ana),
      subject: 'Turnos de diciembre publicados',
      bodyText: 'Hola:\n\nYa están publicados los turnos de diciembre. Si alguien de tu equipo necesita un cambio, que me escriba antes del viernes.\n\nAna Torres\nRecursos Humanos',
      sentAt: '2026-12-09T12:05:00Z',
      isRead: true,
      hasAttachments: true,
      attachments: [{ id: 'a-2', fileName: 'turnos-diciembre.pdf', mimeType: 'application/pdf', sizeBytes: 190_464 }],
    }),
    msg({
      id: 'm-1006',
      from: addr(daniel),
      subject: 'Resumen semanal de entregas',
      bodyText: 'Resumen de la semana: 212 entregas completadas, 6 incidencias (4 ausencias y 2 direcciones incorrectas) y 3 devoluciones.\n\nEl detalle está en el panel de envíos.',
      sentAt: '2026-12-05T17:30:00Z',
      isRead: true,
      isStarred: true,
    }),
    msg({
      id: 'm-2001',
      folderId: 'sent',
      from: addr(ernesto),
      to: [addr(sergio)],
      subject: 'Entrega del PED-2017 por la tarde',
      bodyText: 'Sergio, el cliente del PED-2017 pide la entrega después de las 16:00. ¿Puedes reorganizar la ruta?',
      sentAt: '2026-12-08T11:04:00Z',
      threadId: 'm-1004',
      isRead: true,
    }),
    msg({
      id: 'm-2002',
      folderId: 'sent',
      from: addr(ernesto),
      to: [addr(logistica), addr(almacen)],
      subject: 'Cambio de horario del muelle 2',
      bodyText: 'A partir del lunes el muelle 2 abre a las 7:00 en lugar de a las 8:00.\n\nErnesto',
      sentAt: '2026-12-04T08:12:00Z',
      isRead: true,
    }),
    msg({
      id: 'd-1',
      folderId: 'drafts',
      from: addr(ernesto),
      to: [addr(marta)],
      subject: 'Cierre de mes',
      bodyText: 'Marta, para el cierre de mes necesitaría…',
      sentAt: '2026-12-10T15:00:00Z',
      isRead: true,
    }),
    msg({
      id: 'a-1001',
      folderId: 'archive',
      from: addr(lucia),
      subject: 'Inventario de noviembre',
      bodyText: 'Inventario de noviembre cerrado sin diferencias.',
      sentAt: '2026-11-30T19:00:00Z',
      isRead: true,
    }),
    msg({
      id: 't-1001',
      folderId: 'trash',
      from: addr(daniel),
      subject: 'Prueba de envío',
      bodyText: 'Mensaje de prueba.',
      sentAt: '2026-12-01T07:01:00Z',
      isRead: true,
    }),
  ].map((m) => (m.id === 'm-1004' ? { ...m, inReplyTo: 'm-2001', threadId: 'm-1004' } : m));
}
