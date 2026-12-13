import { User } from '../auth/auth.models';
import { Message, Recipient } from '../../features/mail/data/mail.models';

/**
 * Datos FICTICIOS para el backend simulado (RF-06: nunca datos reales).
 * Credenciales de prueba: ver docs/INTEGRACION.md.
 */
export const MOCK_PASSWORD = 'amason-demo-2026';

/** IDs de paquete ficticios que reconoce el backend simulado. */
export const MOCK_PACKAGES = ['AMS-2041', 'AMS-2038', 'AMS-2017'];

const BASE = ['correo.consultar', 'correo.crear', 'mensajeria.consultar', 'mensajeria.crear', 'documento.consultar'];

/** Mismos roles y permisos (recurso.accion) que amason-db/02_datos.sql, recortados. */
export const MOCK_USERS: User[] = [
  {
    id: 'u-ernesto',
    fullName: 'Ernesto Cazzo Ruiz',
    email: 'ernesto.cazzo@amason.es',
    accountType: 'employee',
    department: 'Administración',
    position: 'Gerente',
    roles: ['ADMIN'],
    roleNames: ['Administrador'],
    level: 90,
    permissions: [...BASE, 'correo.eliminar', 'envio.consultar', 'paquete.consultar', 'ruta.consultar', 'vehiculo.consultar',
      'stock.consultar', 'pedido.consultar', 'compra.consultar', 'factura.consultar', 'cliente.consultar', 'proveedor.consultar',
      'informe.consultar', 'empleado.consultar', 'usuario.consultar', 'auditoria.consultar'],
  },
  {
    id: 'u-lucia',
    fullName: 'Lucía Moreno Prieto',
    email: 'lucia.moreno@amason.es',
    accountType: 'employee',
    department: 'Almacén',
    position: 'Jefa de almacén',
    roles: ['JEFE_DEPTO', 'ALMACEN'],
    roleNames: ['Jefe de departamento · Almacén', 'Almacén'],
    level: 70,
    permissions: [...BASE, 'correo.eliminar', 'paquete.consultar', 'stock.consultar', 'envio.consultar', 'informe.consultar',
      'empleado.consultar', 'usuario.consultar'],
  },
  {
    id: 'u-sergio',
    fullName: 'Sergio Pardo Lozano',
    email: 'sergio.pardo@amason.es',
    accountType: 'employee',
    department: 'Logística',
    position: 'Repartidor',
    roles: ['REPARTIDOR'],
    roleNames: ['Repartidor'],
    level: 20,
    permissions: [...BASE, 'ruta.consultar', 'paquete.consultar', 'envio.consultar'],
  },
  {
    id: 'c-001',
    fullName: 'Laura Prueba Gómez',
    email: 'cliente@ejemplo.test',
    accountType: 'customer',
    department: null,
    position: 'Cliente',
    roles: ['CLIENTE'],
    roleNames: ['Cliente'],
    level: 10,
    permissions: ['envio.consultar', 'pedido.consultar', 'factura.consultar', 'mensajeria.consultar'],
  },
];

/** Resumen de la jerarquía de roles (amason-db/02_datos.sql). Solo los nombres de permiso cuentan para la barra. */
export const MOCK_ROLES = [
  ['SUPERADMIN', 'Superadministrador', 100, 53], ['ADMIN', 'Administrador', 90, 49], ['JEFE_DEPTO', 'Jefe de departamento', 70, 16],
  ['CONTABILIDAD', 'Contabilidad', 50, 15], ['VENTAS', 'Ventas', 50, 15], ['COMPRAS', 'Compras', 50, 14], ['LOGISTICA', 'Logística', 40, 16],
  ['ADMINISTRATIVO', 'Administrativo', 40, 13], ['ALMACEN', 'Almacén', 30, 12], ['REPARTIDOR', 'Repartidor', 20, 9],
  ['COMERCIO', 'Comercio colaborador', 10, 3], ['CLIENTE', 'Cliente', 10, 6],
].map(([code, name, level, n]) => ({
  code: code as string, name: name as string, level: level as number, description: null,
  permissions: Array.from({ length: n as number }, (_, i) => `permiso.${i}`),
}));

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
      subject: 'Pedido #A-2041 preparado en el muelle 2',
      bodyText: 'Hola Ernesto:\n\nEl pedido #A-2041 ya está preparado en el muelle 2. ¿Confirmas que sale hoy en la ruta de la tarde?\n\nUn saludo,\nLucía',
      sentAt: '2026-12-11T09:42:00Z',
    }),
    msg({
      id: 'm-1002',
      from: addr(daniel),
      to: [addr(logistica), addr(ernesto)],
      subject: 'Dirección del pedido #A-2038',
      bodyText: '¿Alguien de Gestión puede confirmar la dirección de entrega del #A-2038? El cliente ha llamado para cambiarla.',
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
      subject: 'Re: Entrega del #A-2017 por la tarde',
      bodyText: 'Anotado, paso el #A-2017 al final de la ruta para entregarlo después de las 16:00.',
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
      subject: 'Entrega del #A-2017 por la tarde',
      bodyText: 'Sergio, el cliente del #A-2017 pide la entrega después de las 16:00. ¿Puedes reorganizar la ruta?',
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
