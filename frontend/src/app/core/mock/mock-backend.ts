import {
  HttpErrorResponse,
  HttpEvent,
  HttpInterceptorFn,
  HttpRequest,
  HttpResponse,
} from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, delay, mergeMap, of, throwError, timer } from 'rxjs';
import { API_CONFIG } from '../api/api-config';
import { PeticionSesion, RespuestaSesionActual } from '../auth/ident.models';
import {
  BatchAction,
  DraftRequest,
  MailFolder,
  Message,
  MessagePatch,
  SendMessageRequest,
} from '../../features/mail/data/mail.models';
import { MOCK_MODULES, MOCK_PEDIDOS, MOCK_PASSWORD, MOCK_RECIPIENTS, MockAccount, seedMessages } from './mock-data';
import { MockAuditoria } from './mock-auditoria';
import { MockDocs } from './mock-docs';
import { MockIdent } from './mock-ident';
import { MockPedidos } from './mock-pedidos';
import { MockCompras } from './mock-compras';
import { MockTerceros } from './mock-terceros';
import { MockReparto } from './mock-reparto';
import { MockEnvios } from './mock-envios';
import { MockMarketplace } from './mock-marketplace';
import { MockProductos } from './mock-productos';
import { MockNotif } from './mock-notif';
import { MockRepartoEscaneo } from './mock-reparto-escaneo';
import { MockFacturacion } from './mock-facturacion';
import { MockFlota } from './mock-flota';
import { MockAlmacen } from './mock-almacen';
import { MockPuntos } from './mock-puntos';
import { MockRrhh } from './mock-rrhh';
import { MockParametros } from './mock-parametros';
import { MockImpuestos } from './mock-impuestos';
import { refreshTomTomRoute } from './tomtom';

export type Author = { id: string; fullName: string; email: string };

export interface MockResult {
  status: number;
  body?: unknown;
}

const FOLDER_NAMES: Record<string, string> = {
  inbox: 'Bandeja de entrada',
  starred: 'Destacados',
  sent: 'Enviados',
  drafts: 'Borradores',
  archive: 'Archivo',
  trash: 'Papelera',
};

/**
 * Backend simulado. Sesión e identidad responden como el servidor real (backend/openapi/openapi.json:
 * /ident/sesion, /ident/usuarios, /ident/roles, /modulos); correo y seguimiento siguen la propuesta de
 * docs/api/openapi.yaml, porque el backend aún no tiene esos módulos. Permite trabajar sin el servidor Rust. Se activa con `mockBackend: MOCK_SETUP` (solo en environment.development.ts).
 * Estado solo en memoria: se reinicia al recargar la página.
 */
@Injectable({ providedIn: 'root' })
export class MockBackend {
  latencyMs = 250;
  /** Ruta del repartidor y autorizaciones de entrega (módulo `reparto`, simulado). */
  readonly reparto = new MockReparto();
  /** Clientes y proveedores (módulo `terceros`), con las reglas del servidor. */
  readonly terceros = new MockTerceros();
  /** Pedidos y artículos (módulo `pedidos`, simulado con el contrato del backend); los clientes son los de `terceros`. */
  readonly pedidos = new MockPedidos(this.terceros);
  /** Facturas, albaranes y cobros (módulo `facturacion`): la factura sale al cobrar el pedido (PI-66). */
  readonly facturacion = new MockFacturacion(this.pedidos, this.terceros);
  /** Pedidos a proveedor, recepción, facturas de proveedor, pagos e IVA soportado (módulo `compras`). */
  readonly compras = new MockCompras(this.terceros, this.pedidos);
  /** Roles, permisos y asignaciones (módulo `ident`), con las reglas del servidor. */
  readonly ident = new MockIdent();
  /** La solicitud de alta como cliente (PI-68) consulta y crea cuentas en `ident`, como el servidor. */
  private readonly altaDeClientes = Object.assign(this.terceros, {
    existeCuenta: (email: string) => this.ident.existeCuenta(email),
    crearCuentaDeCliente: (email: string, nombre: string, clave: string) => this.ident.crearCuentaDeCliente(email, nombre, clave),
  });
  /** Auditoría (GET /ident/auditoria): actividad ficticia más lo que se haga en el simulado. */
  readonly auditoria = new MockAuditoria(() => this.ident.usuarios, (u) => this.ident.rolesOf(u));
  /** Carpetas, documentos, versiones y papelera (módulo `docs`, con el contrato del backend). */
  readonly docs = new MockDocs();
  /** Órdenes de envío de Logística y su seguimiento público (módulo `envios`). [PROPUESTA · RL2] */
  readonly envios = new MockEnvios();
  /** Escaparate y compras del Marketplace: crea el pedido y la orden de envío (módulo `marketplace`). [PROPUESTA · RL2] */
  /** Productos que proponen los clientes y que publica administración (RF-146). [PROPUESTA] */
  readonly productos = new MockProductos();
  readonly marketplace = new MockMarketplace(this.terceros, this.pedidos, this.envios, (codigo) => this.puntos.puntoParaEntrega(codigo));
  /** Empleados, horarios, ausencias y documentos laborales (módulo `rrhh`, con su contrato). [PROVISIONAL · PI-112] */
  readonly rrhh = new MockRrhh();
  /** Vehículos, talleres, mantenimiento y asignaciones (módulo `flota`); los repartidores salen de `rrhh`. */
  readonly flota = new MockFlota(this.rrhh);
  /** Existencias, movimientos y alertas de existencias bajas (módulo `almacen`). */
  readonly almacen = new MockAlmacen();
  /** Parámetros del sistema (`/ident/parametros`), solo para el superadministrador (P-07). */
  readonly parametros = new MockParametros();
  /** Tipos de impuesto del catálogo (`/catalogo/impuestos`, PI-104). */
  readonly impuestos = new MockImpuestos();
  /** Puntos de recogida (módulo `puntos`): se dan de alta aceptando solicitudes de `terceros` (RN-13). */
  readonly puntos = new MockPuntos(this.terceros, () => this.ident.usuarios, this.envios);
  /** Avisos del usuario (módulo `notif`); el simulado no tiene WebSocket: la campana consulta el resumen. */
  readonly notif = new MockNotif();

  constructor() {
    // La zona de documentos de cada cliente (RF-150) se nombra con su ficha de `terceros`.
    this.docs.fichaDeCliente = (q) => {
      const c = this.terceros.clientes.find((x) => (q.id !== undefined ? x.id === q.id : x.usuarioId === q.usuarioId));
      return c ? { id: c.id, codigo: c.codigo, nombre: [c.nombre, c.apellidos].filter(Boolean).join(' ') } : null;
    };
    // Como el servidor: cada cambio de estado de la orden avisa al comprador (HU-20). [PROVISIONAL · PI-122]
    this.envios.alCambiarEstado = (o) => {
      // Los envíos directos (RF-145) no tienen pedido: su aviso no sale de aquí.
      if (!o.pedido_id) return;
      const clienteId = this.pedidos.clienteDe(o.pedido_id);
      const usuarioId = this.terceros.clientes.find((c) => c.id === clienteId)?.usuarioId;
      if (!usuarioId) return;
      const estado = o.estado.replace(/_/g, ' ');
      this.notif.avisar(usuarioId, { evento: 'envios.estado_cambiado', titulo: `Tu pedido ${o.pedido_codigo}: ${estado}`,
        cuerpo: `La orden de envío ${o.codigo} ha pasado a «${estado}».`, referencia: { entidad: 'envios_orden', id: o.id } });
    };
  }

  /**
   * Correo de TODOS los buzones simulados. Cada mensaje es la copia de un buzón (`owner`, la dirección
   * en minúsculas): al enviar se guarda la copia de «Enviados» del remitente y una de «Recibidos» para
   * cada destinatario, como hace el módulo `correo` del servidor. El buzón inicial es el de Ernesto.
   */
  private messages: StoredMessage[] = seedMailboxes();
  /** Simula la cookie HttpOnly amason_sesion: usuario con sesión abierta. */
  private sessionUserId: string | null = null;
  private seq = 0;
  /** Hoja de ruta por bultos y lecturas de QR del repartidor (escaneo). [PROPUESTA] */
  readonly escaneo = new MockRepartoEscaneo();

  reset(): void {
    this.messages = seedMailboxes();
    this.sessionUserId = null;
    this.seq = 0;
    this.reparto.reset();
    this.escaneo.reset();
    this.terceros.reset();
    this.pedidos.reset();
    this.ident.reset();
    this.docs.reset();
    this.auditoria.reset();
    this.envios.reset();
    this.marketplace.reset();
    this.productos.reset();
    this.rrhh.reset();
    this.flota.reset();
    this.almacen.reset();
    this.parametros.reset();
    this.impuestos.reset();
    this.puntos.reset();
    this.facturacion.reset();
    this.compras.reset();
    this.notif.reset();
  }

  /** Para pruebas: la sesión caduca, como si el servidor hubiera borrado la cookie. */
  expireSession(): void {
    this.sessionUserId = null;
  }

  handle(req: HttpRequest<unknown>, path: string): MockResult {
    const result = this.route(req, path);
    this.audit(req.method, path.split('?')[0], result);
    return result;
  }

  /**
   * Apunta en la auditoría simulada cada cambio que salga bien (POST, PATCH, PUT, DELETE), como hace
   * cada módulo del servidor. Del correo no se copia contenido ni destinatarios (PI-112).
   */
  private audit(method: string, route: string, result: MockResult): void {
    if (!this.sessionUserId) return;
    if (method === 'GET') {
      // Como el servidor: la lectura denegada queda apuntada con la ruta, salvo la de la auditoría,
      // que ya apunta su propio intento (crates/api/src/denegados.rs).
      if (result.status === 403 && route !== '/ident/auditoria') {
        const modulo = route.split('/')[1] || 'api';
        this.auditoria.registrar(this.sessionUserId, modulo === 'mail' ? 'correo' : modulo, 'consulta', route, { resultado: 'denegado', despues: { ruta: route } });
      }
      // Abrir la ficha de un cliente o proveedor queda apuntado (PI-94).
      const ficha = route.match(/^\/terceros\/(clientes|proveedores)\/([^/]+)$/);
      if (ficha && result.status === 200) {
        this.auditoria.registrar(this.sessionUserId, 'terceros', 'consulta', ficha[1] === 'clientes' ? 'terceros_cliente' : 'terceros_proveedor',
          { entidadId: decodeURIComponent(ficha[2]), departamento: ficha[1] === 'clientes' ? 'VENT' : 'COMP' });
      }
      return;
    }
    if (result.status >= 300 || route.startsWith('/ident/sesion')) return;
    const [, modulo = '', recurso = 'dato', id = null, extra = null] = route.split('/');
    const mod = modulo === 'mail' || modulo === 'directory' ? 'correo' : modulo;
    // Roles de un usuario o permisos de un rol: acción «permiso», como en el servidor.
    const accion = mod === 'ident' && (extra === 'roles' || extra === 'permisos') ? 'permiso'
      : method === 'DELETE' ? 'baja'
      : method !== 'POST' ? 'modificacion'
      : extra === 'eliminar' ? 'eliminacion'
      : extra ? 'modificacion' : 'alta';
    const entidadId = id && !['batch', 'messages', 'drafts', 'attachments'].includes(id) ? decodeURIComponent(id) : null;
    this.auditoria.registrar(this.sessionUserId, mod, accion, `${mod}_${recurso.replace(/-/g, '_')}`, { entidadId });
  }

  private route(req: HttpRequest<unknown>, path: string): MockResult {
    const method = req.method;
    const [route] = path.split('?');

    // ---- Públicas (núcleo) ----
    if (method === 'GET' && route === '/modulos') return { status: 200, body: MOCK_MODULES };
    if (method === 'GET' && route === '/salud') return { status: 200, body: { estado: 'ok' } };
    // Textos e imágenes (RF-139): el simulado no tiene base de datos; la aplicación usa su respaldo.
    if (method === 'GET' && route === '/contenidos') return { status: 200, body: { idioma: 'es', textos: {}, imagenes: {} } };
    if (method === 'POST' && route === '/contenidos/fallos') return { status: 204 };

    // ---- Sesión (ident) ----
    if (method === 'POST' && route === '/ident/sesion') return this.login(req.body as PeticionSesion);
    if (method === 'DELETE' && route === '/ident/sesion') {
      if (this.sessionUserId) this.auditoria.registrar(this.sessionUserId, 'ident', 'acceso', 'ident_sesion', { despues: { evento: 'cierre_sesion' } });
      this.sessionUserId = null;
      return { status: 204 };
    }

    // ---- Solicitud de alta como cliente, sin sesión (PI-68, 17 dic 2026) ----
    if (method === 'POST' && route === '/terceros/solicitudes/alta-cliente') return this.terceros.solicitarAlta(req.body);

    // ---- Seguimiento público [PROPUESTA: aún no está en el backend] ----
    const pub = this.handlePublic(method, route, req.body, new URLSearchParams(req.params.toString()));
    if (pub) return pub;
    // Puntos de recogida disponibles para los clientes (RF-63), sin cuenta. [PROPUESTA] No va en
    // handlePublic: el modo demo usa el módulo puntos del servidor real.
    const pun = this.puntos.handlePublic(method, route, new URLSearchParams(req.params.toString()));
    if (pun) return pun;

    // ---- A partir de aquí, sesión obligatoria ----
    const user = this.ident.usuarios.find((u) => u.id === this.sessionUserId) ?? null;
    if (!user) return problem(401, 'No has iniciado sesión', 'no_autenticado');
    const perms = this.ident.permissionsOf(user);
    const roles = this.ident.rolesOf(user);
    const actor = {
      id: user.id, permissions: perms, isSuperAdmin: this.ident.isSuperAdmin(user),
      roles: roles.map((r) => r.rol), roleAssignments: roles.map((r) => ({ role: r.rol, department: r.departamento })),
    };

    if (method === 'GET' && route === '/ident/sesion') return { status: 200, body: this.current(user) };
    if (method === 'POST' && route === '/ident/sesion/cambiar-contrasena') return this.changePassword(user, req.body as { contrasena_actual: string; contrasena_nueva: string });
    // Con la contraseña inicial sin cambiar, el servidor solo deja consultar/cerrar la sesión y cambiarla.
    if (user.mustChangePassword) return problem(409, 'Falta cambiar la contraseña inicial', 'conflicto');

    if (method === 'GET' && route === '/ident/usuarios') {
      if (!perms.includes('ident.usuarios_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
      return { status: 200, body: this.users(req) };
    }
    const aud = this.auditoria.handle(method, route, new URLSearchParams(req.params.toString()), actor);
    if (aud) return aud;
    const par = this.parametros.handle(method, route, req.body, perms);
    if (par) return par;
    const imp = this.impuestos.handle(method, route, new URLSearchParams(req.params.toString()), req.body, perms);
    if (imp) return imp;
    const ident = this.ident.handle(method, route, req.body, user, perms);
    if (ident) return ident;

    // ---- Reparto: hoja de ruta, escaneo de bultos y entregas [PROPUESTA: aún no está en el backend] ----
    const esc = this.escaneo.handle(method, route, req.body, user.id, perms);
    if (esc) return esc;
    const rep = this.reparto.handle(method, route, req.body, perms);
    if (rep) return rep;
    const ter = this.terceros.handle(method, route, new URLSearchParams(req.params.toString()), req.body, perms);
    if (ter) return ter;
    const doc = this.docs.handle(method, route, new URLSearchParams(req.params.toString()), req.body, req.headers.get('Content-Type'), actor);
    if (doc) return doc;
    const env = this.envios.handle(method, route, new URLSearchParams(req.params.toString()), req.body, perms, user.fullName, user.id);
    if (env) return env;
    const prd = this.productos.handle(method, route, new URLSearchParams(req.params.toString()), req.body, perms, user.id);
    if (prd) return prd;
    const mkt = this.marketplace.handle(method, route, req.body, perms, user.id);
    if (mkt) return mkt;
    const q = new URLSearchParams(req.params.toString());
    const rh = this.rrhh.handle(method, route, q, req.body, actor, user.fullName);
    if (rh) return rh;
    const fl = this.flota.handle(method, route, new URLSearchParams(req.params.toString()), req.body, actor);
    if (fl) return fl;
    const alm = this.almacen.handle(method, route, new URLSearchParams(req.params.toString()), req.body, perms, user.id);
    if (alm) return alm;
    const pu = this.puntos.handle(method, route, new URLSearchParams(req.params.toString()), req.body, { id: user.id, permissions: perms });
    if (pu) return pu;
    const fac = this.facturacion.handle(method, route, new URLSearchParams(req.params.toString()), req.body, perms, user.id);
    if (fac) return fac;
    const com = this.compras.handle(method, route, new URLSearchParams(req.params.toString()), req.body, perms, user.id);
    if (com) return com;
    const avi = this.notif.handle(method, route, q, perms, user.id);
    if (avi) return avi;
    const ped = this.pedidos.handle(method, route, new URLSearchParams(req.params.toString()), req.body, perms, user.id);
    if (ped) return ped;

    return this.handleMail(req, route, { id: user.id, fullName: user.fullName, email: user.email }, perms);
  }

  /**
   * Rutas públicas: escaparate del Marketplace y seguimiento por número de pedido, sin cuenta ni código
   * (decisión del Product Owner del 13 dic 2026, que sustituye al código por correo del PI-71).
   */
  handlePublic(method: string, route: string, body: unknown = null, query = new URLSearchParams()): MockResult | null {
    const mkt = this.marketplace.handlePublic(method, route, query);
    if (mkt) return mkt;
    // Tipos de paquete y cotización de un envío directo (RF-145), sin cuenta.
    const dir = this.envios.handlePublicDirectos(method, route, body);
    if (dir) return dir;
    // Autorizar a otra persona a recibir el pedido (PI-51): exige el código de verificación del aviso.
    const auth = this.reparto.handlePublic(method, route, body, (numero) => MOCK_PEDIDOS[numero]);
    if (auth) return auth;
    const m = route.match(/^\/envios\/seguimiento\/([^/]+)$/);
    if (method !== 'GET' || !m) return null;
    const numero = decodeURIComponent(m[1]).toUpperCase().replace(/\s+/g, '');
    // Los pedidos de la ruta del repartidor llevan además el directo y la autorización. [PROPUESTA]
    const envio = MOCK_PEDIDOS[numero];
    const resultado = envio ? this.reparto.outcome(envio) : null;
    if (resultado) this.envios.aplicarResultadoReparto(numero, resultado.delivered, resultado.at, resultado.note);
    const r = this.envios.seguimiento(numero);
    if (r.status !== 200 || !envio) return r;
    const t = withOutcome(mockTracking(numero, envio), resultado);
    return { status: 200, body: { ...(r.body as object), directo: t.live, aviso: t.notification, autorizacion: this.reparto.trackingInfo(envio) } };
  }

  /** Correo interno simulado para el usuario `author`. [PROPUESTA: aún no está en el backend] */
  handleMail(req: HttpRequest<unknown>, path: string, author: Author, perms: string[]): MockResult {
    const method = req.method;
    const [route] = path.split('?');
    // ---- Correo [PROPUESTA: aún no está en el backend] ----
    if (!perms.includes('correo.mi_buzon_usar') && (route.startsWith('/mail') || route.startsWith('/directory'))) {
      return problem(403, 'No tienes buzón de correo', 'prohibido');
    }

    const owner = ownerOf(author.email);
    const mine = this.messages.filter((m) => m.owner === owner);

    if (method === 'GET' && route === '/mail/folders') return { status: 200, body: this.folders(mine) };
    if (method === 'GET' && route === '/mail/unread-count') return { status: 200, body: this.unreadCount(mine) };
    if (method === 'GET' && route === '/mail/messages') return { status: 200, body: this.list(mine, req) };
    if (method === 'POST' && route === '/mail/messages') return this.send(author, mine, req.body as SendMessageRequest);
    if (method === 'POST' && route === '/mail/messages/batch') return this.batch(mine, req.body as { ids: string[]; action: BatchAction; folderId?: string });
    if (method === 'POST' && route === '/mail/drafts') return this.saveDraft(author, req.body as DraftRequest);
    if (method === 'POST' && route === '/mail/attachments') {
      return { status: 201, body: { id: this.nextId('a'), fileName: 'adjunto', mimeType: 'application/octet-stream', sizeBytes: 0 } };
    }
    if (method === 'GET' && route === '/directory/recipients') {
      const q = (req.params.get('q') ?? '').toLowerCase();
      const limit = Number(req.params.get('limit') ?? 10);
      const hits = MOCK_RECIPIENTS.filter((r) => `${r.name} ${r.email} ${r.department ?? ''}`.toLowerCase().includes(q));
      return { status: 200, body: hits.slice(0, limit) };
    }

    const attMatch = route.match(/^\/mail\/attachments\/([^/]+)$/);
    if (attMatch && method === 'GET') {
      const att = mine.flatMap((m) => m.attachments).find((a) => a.id === decodeURIComponent(attMatch[1]));
      if (!att) return problem(404, 'Adjunto no encontrado', 'no_encontrado');
      return { status: 200, body: new Blob([`Archivo ficticio: ${att.fileName}`], { type: 'text/plain' }) };
    }

    const msgMatch = route.match(/^\/mail\/messages\/([^/]+)$/);
    if (msgMatch) {
      const m = mine.find((x) => x.id === decodeURIComponent(msgMatch[1]));
      if (!m) return problem(404, 'Mensaje no encontrado', 'no_encontrado');
      if (method === 'GET') return { status: 200, body: visible(m) };
      if (method === 'PATCH') {
        Object.assign(m, pickPatch(req.body as MessagePatch));
        return { status: 200, body: summary(m) };
      }
      if (method === 'DELETE') {
        if (m.folderId !== 'trash') return problem(409, 'Solo se puede borrar definitivamente desde la papelera', 'conflicto');
        this.messages = this.messages.filter((x) => x !== m);
        return { status: 204 };
      }
    }

    const threadMatch = route.match(/^\/mail\/threads\/([^/]+)$/);
    if (threadMatch && method === 'GET') {
      const id = decodeURIComponent(threadMatch[1]);
      const items = mine.filter((x) => x.threadId === id).map(visible).sort((a, b) => a.sentAt.localeCompare(b.sentAt));
      return items.length ? { status: 200, body: items } : problem(404, 'Conversación no encontrada', 'no_encontrado');
    }

    const draftMatch = route.match(/^\/mail\/drafts\/([^/]+)$/);
    if (draftMatch && method === 'PUT') {
      const d = mine.find((x) => x.id === decodeURIComponent(draftMatch[1]) && x.folderId === 'drafts');
      if (!d) return problem(404, 'Borrador no encontrado', 'no_encontrado');
      Object.assign(d, this.draftFields(req.body as DraftRequest));
      return { status: 200, body: visible(d) };
    }

    return problem(404, `Ruta no simulada: ${method} ${route}`, 'no_encontrado');
  }

  // ---------- Sesión ----------

  private login(body: PeticionSesion): MockResult {
    const user = this.ident.usuarios.find((u) => u.email.toLowerCase() === body?.correo?.trim().toLowerCase());
    const expected = user ? this.ident.passwords.get(user.id) ?? MOCK_PASSWORD : null;
    // Como el servidor real: la respuesta no revela si el correo existe (ADR-0009).
    if (!user || body.contrasena !== expected || user.status !== 'activo') {
      // Como el servidor: el intento fallido queda apuntado, sin autor si la cuenta no se conoce.
      this.auditoria.registrar(user?.id ?? null, 'ident', 'fallo_sesion', 'ident_sesion', { resultado: 'denegado' });
      return problem(401, 'Correo o contraseña incorrectos', 'no_autenticado');
    }
    this.sessionUserId = user.id;
    this.auditoria.registrar(user.id, 'ident', 'inicio_sesion', 'ident_sesion');
    const expira = new Date(Date.now() + 8 * 3600_000).toISOString();
    return { status: 200, body: { usuario: { id: user.id, nombre_visible: user.fullName }, debe_cambiar_contrasena: user.mustChangePassword, expira_en: expira, token: null } };
  }

  private current(user: MockAccount): RespuestaSesionActual {
    return {
      usuario: { id: user.id, nombre_visible: user.fullName },
      correo: user.email,
      roles: this.ident.rolesOf(user),
      es_superadministrador: this.ident.isSuperAdmin(user),
      debe_cambiar_contrasena: user.mustChangePassword,
      permisos: this.ident.permissionsOf(user),
    };
  }

  private changePassword(user: MockAccount, body: { contrasena_actual: string; contrasena_nueva: string }): MockResult {
    if (body?.contrasena_actual !== (this.ident.passwords.get(user.id) ?? MOCK_PASSWORD)) {
      return problem(422, 'La contraseña actual no es correcta', 'validacion', undefined, 'contrasena_actual');
    }
    const next = body?.contrasena_nueva ?? '';
    if (next.length < 10 || next.length > 128 || next !== next.trim() || next.toLowerCase() === user.email.toLowerCase()) {
      return problem(422, 'La nueva contraseña no cumple la política', 'validacion', undefined, 'contrasena_nueva');
    }
    this.ident.passwords.set(user.id, next);
    user.mustChangePassword = false;
    return { status: 204 };
  }

  private users(req: HttpRequest<unknown>) {
    const q = (req.params.get('buscar') ?? '').toLowerCase();
    const rows = this.ident.userRows(this.ident.usuarios.filter((u) => !q || `${u.fullName} ${u.email}`.toLowerCase().includes(q)));
    return page(rows, Number(req.params.get('pagina') ?? 1), Number(req.params.get('tam') ?? 50));
  }

  // ---------- Correo ----------

  private folders(mine: StoredMessage[]): MailFolder[] {
    return Object.entries(FOLDER_NAMES).map(([id, name]) => {
      const items = inFolder(mine, id);
      return { id, name, system: true, totalCount: items.length, unreadCount: items.filter((m) => !m.isRead).length };
    });
  }

  private unreadCount(mine: StoredMessage[]) {
    const byFolder: Record<string, number> = {};
    for (const f of this.folders(mine)) byFolder[f.id] = f.unreadCount;
    return { total: byFolder['inbox'] ?? 0, byFolder };
  }

  private list(mine: StoredMessage[], req: HttpRequest<unknown>) {
    const p = req.params;
    const q = (p.get('q') ?? '').toLowerCase();
    const page = Math.max(1, Number(p.get('page') ?? 1));
    const pageSize = Math.min(100, Math.max(1, Number(p.get('pageSize') ?? 50)));
    const from = p.get('from');
    const to = p.get('to');
    const items = inFolder(mine, p.get('folder') ?? 'inbox')
      .filter((m) => p.get('unreadOnly') !== 'true' || !m.isRead)
      .filter((m) => !q || `${m.from.name} ${m.from.email} ${m.subject} ${m.bodyText}`.toLowerCase().includes(q))
      .filter((m) => (!from || m.sentAt >= from) && (!to || m.sentAt <= to))
      .sort((a, b) => b.sentAt.localeCompare(a.sentAt));
    return {
      items: items.slice((page - 1) * pageSize, page * pageSize).map(summary),
      page,
      pageSize,
      total: items.length,
    };
  }

  private send(user: Author, mine: StoredMessage[], body: SendMessageRequest): MockResult {
    const errors: Record<string, string[]> = {};
    if (!body?.to?.length) errors['to'] = ['Añade al menos un destinatario'];
    // Como el servidor (RN-19, RF-96): a trabajadores y a colaboradores validados, p. ej. una solicitud aceptada (RF-98).
    const external = [...(body?.to ?? []), ...(body?.cc ?? []), ...(body?.bcc ?? [])].filter(
      (e) => !/@amason\.es$/i.test(e) && !this.terceros.esColaborador(e),
    );
    if (external.length) errors['to'] = [`${external.join(', ')} no es un trabajador de amaSón ni un colaborador validado`];
    if (!body?.subject?.trim()) errors['subject'] = ['El asunto es obligatorio'];
    if (Object.keys(errors).length) return problem(422, 'Revisa el mensaje', 'validacion', errors);

    const owner = ownerOf(user.email);
    if (body.draftId) this.messages = this.messages.filter((m) => !(m.owner === owner && m.id === body.draftId));
    const replied = body.inReplyTo ? mine.find((m) => m.id === body.inReplyTo) : undefined;
    const id = this.nextId('m');
    const sent: StoredMessage = {
      owner,
      id,
      threadId: replied?.threadId ?? id,
      folderId: 'sent',
      from: { userId: user.id, name: user.fullName, email: user.email },
      to: body.to.map(toAddress),
      cc: (body.cc ?? []).map(toAddress),
      bcc: (body.bcc ?? []).map(toAddress),
      subject: body.subject,
      snippet: body.bodyText.slice(0, 140),
      bodyText: body.bodyText,
      bodyHtml: body.bodyHtml ?? null,
      sentAt: new Date().toISOString(),
      isRead: true,
      isStarred: false,
      hasAttachments: !!body.attachmentIds?.length,
      attachments: [],
      inReplyTo: body.inReplyTo ?? null,
    };
    this.messages.push(sent);
    // Entrega: una copia en «Recibidos» de cada destinatario (para, cc y cco), sin la lista de cco.
    const recipients = new Set([...body.to, ...(body.cc ?? []), ...(body.bcc ?? [])].map(ownerOf));
    for (const to of recipients) {
      this.messages.push({ ...sent, owner: to, id: this.nextId('m'), folderId: 'inbox', isRead: false, bcc: [], attachments: [...sent.attachments] });
    }
    return { status: 201, body: visible(sent) };
  }

  private saveDraft(user: Author, body: DraftRequest): MockResult {
    const id = this.nextId('d');
    const draft: StoredMessage = {
      owner: ownerOf(user.email),
      id,
      threadId: id,
      folderId: 'drafts',
      from: { userId: user.id, name: user.fullName, email: user.email },
      to: [],
      cc: [],
      subject: '',
      snippet: '',
      bodyText: '',
      sentAt: new Date().toISOString(),
      isRead: true,
      isStarred: false,
      hasAttachments: false,
      attachments: [],
      ...this.draftFields(body),
    };
    this.messages.push(draft);
    return { status: 201, body: visible(draft) };
  }

  private draftFields(body: DraftRequest): Partial<Message> {
    const fields: Partial<Message> = { sentAt: new Date().toISOString() };
    if (body.to) fields.to = body.to.map(toAddress);
    if (body.cc) fields.cc = body.cc.map(toAddress);
    if (body.subject !== undefined) fields.subject = body.subject;
    if (body.bodyText !== undefined) {
      fields.bodyText = body.bodyText;
      fields.snippet = body.bodyText.slice(0, 140);
    }
    return fields;
  }

  private batch(mine: StoredMessage[], body: { ids: string[]; action: BatchAction; folderId?: string }): MockResult {
    if (body.action === 'move' && !body.folderId) {
      return problem(422, 'Falta la carpeta de destino', 'validacion', { folderId: ['Obligatorio con move'] });
    }
    for (const m of mine.filter((x) => body.ids.includes(x.id))) {
      switch (body.action) {
        case 'markRead': m.isRead = true; break;
        case 'markUnread': m.isRead = false; break;
        case 'star': m.isStarred = true; break;
        case 'unstar': m.isStarred = false; break;
        case 'move': m.folderId = body.folderId!; break;
        case 'trash': m.folderId = 'trash'; break;
        case 'restore': m.folderId = 'inbox'; break;
      }
    }
    return { status: 204 };
  }

  private nextId(prefix: string): string {
    return `${prefix}-${Date.now().toString(36)}-${++this.seq}`;
  }
}

/** Paradas de la ruta simulada (Sevilla). La furgoneta es siempre simulada (RF-40, RF-48). */
const VAN_STOPS: [number, number][] = [[37.399, -5.962], [37.3935, -5.9705], [37.3891, -5.9845], [37.386, -5.993], [37.3842, -6.004]];

/**
 * Ruta y velocidad de la furgoneta. Por defecto, línea entre paradas a 30 km/h (x1, sin acelerar).
 * [PROVISIONAL · PI-72] Con clave de TomTom, la ruta va por calles y la velocidad sale del tiempo
 * que TomTom calcula con tráfico real (ver tomtom.ts).
 */
export const vanState = {
  route: VAN_STOPS,
  mps: 30 / 3.6,
  since: 0,
  source: 'linea' as 'linea' | 'tomtom',
  trafficDelayS: 0,
};

/** Posición de la furgoneta en `now`, el resto de la ruta y los metros que faltan. */
export function vanOnRoute(now: number, st = vanState): { van: [number, number]; rest: [number, number][]; metersLeft: number } {
  const route = st.route;
  const len = (a: [number, number], b: [number, number]) => {
    const dy = (b[0] - a[0]) * 111_320;
    const dx = (b[1] - a[1]) * 111_320 * Math.cos((a[0] * Math.PI) / 180);
    return Math.hypot(dx, dy);
  };
  const legs = route.slice(1).map((p, i) => len(route[i], p));
  const total = legs.reduce((a, b) => a + b, 0) || 1;
  let d = (((now - st.since) / 1000) * st.mps) % total;
  for (let i = 0; i < legs.length; i++) {
    if (d <= legs[i]) {
      const f = legs[i] ? d / legs[i] : 1;
      const [a, b] = [route[i], route[i + 1]];
      const van: [number, number] = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
      const metersLeft = legs[i] - d + legs.slice(i + 1).reduce((x, y) => x + y, 0);
      return { van, rest: route.slice(i + 1), metersLeft };
    }
    d -= legs[i];
  }
  const last = route[route.length - 1];
  return { van: last, rest: [last], metersLeft: 0 };
}

/** Seguimiento simulado: PED-2038 en directo (5 paradas), PED-2017 a 12 paradas, PED-2041 en almacén. */
function mockTracking(orderNumber: string, id: string) {
  const ev = (status: string, name: string, at: string, place: string | null = null) => ({ status, name, at, place, note: null });
  const events = [ev('registrado', 'Registrado', '2026-12-10T08:00:00Z'), ev('en_almacen', 'En almacén', '2026-12-10T10:00:00Z', 'Centro logístico Sevilla')];
  const onRoute = id !== 'AMS-2041';
  if (onRoute) events.push(ev('en_reparto', 'En reparto', '2026-12-11T08:05:00Z'));
  const remaining = id === 'AMS-2038' ? 5 : onRoute ? 12 : null;
  const live = remaining !== null && remaining < 7;
  // La furgoneta recorre la ruta a velocidad real (x1) y vuelve a empezar al llegar.
  if (live) refreshTomTomRoute(VAN_STOPS);
  const { van, rest, metersLeft } = vanOnRoute(Date.now());
  return {
    orderNumber,
    trackingCode: id,
    status: onRoute ? { code: 'en_reparto', name: 'En reparto', final: false } : { code: 'en_almacen', name: 'En almacén', final: false },
    destination: { label: '41010 Sevilla' },
    estimatedDelivery: '2026-12-11',
    deliveredAt: null,
    events,
    live: {
      enabled: live, threshold: 7, stopsRemaining: remaining,
      vehicle: live ? { lat: van[0], lng: van[1], speedKmh: Math.round(vanState.mps * 3.6), at: new Date().toISOString() } : null,
      destination: live ? { lat: 37.384, lng: -6.004 } : null,
      path: live ? [van, ...rest] : [],
      etaMinutes: live ? Math.max(1, Math.ceil(metersLeft / vanState.mps / 60)) : null,
      source: live ? vanState.source : null,
    },
    notification: live ? { sent: true, channel: 'correo', at: '2026-12-11T08:05:00Z' } : { sent: false },
  };
}

/** Si el repartidor ya cerró la parada (entregado o ausente), el seguimiento lo refleja. */
function withOutcome(t: ReturnType<typeof mockTracking>, o: ReturnType<MockReparto['outcome']>) {
  if (!o) return t;
  const events = [...t.events, { status: o.delivered ? 'entregado' : 'incidencia', name: o.delivered ? 'Entregado' : 'Ausente', at: o.at, place: null, note: o.note }];
  const off = { ...t.live, enabled: false, stopsRemaining: null, vehicle: null, destination: null, path: [], etaMinutes: null, source: null };
  return o.delivered
    ? { ...t, status: { code: 'entregado', name: 'Entregado', final: true }, deliveredAt: o.at, events, live: off }
    : { ...t, status: { code: 'incidencia', name: 'Ausente · nuevo intento', final: false }, events, live: off };
}

export function problem(status: number, title: string, codigo: string, errors?: Record<string, string[]>, campo?: string, detail = title): MockResult {
  return { status, body: { type: 'about:blank', title, status, detail, codigo, ...(campo ? { campo } : {}), ...(errors ? { errors } : {}) } };
}

/** Listado paginado como el del backend (ADR-0010). */
function page<T>(all: T[], pagina = 1, tam = 50) {
  const size = Math.min(200, Math.max(1, tam));
  return { datos: all.slice((pagina - 1) * size, pagina * size), pagina, tam: size, total: all.length };
}

/** Copia de un mensaje en el buzón `owner` (dirección en minúsculas). */
type StoredMessage = Message & { owner: string };

const ownerOf = (email: string) => email.trim().toLowerCase();

/** El buzón inicial de ejemplo es el de Ernesto Cazzo; el resto de cuentas empiezan vacías. */
function seedMailboxes(): StoredMessage[] {
  return seedMessages().map((m) => ({ ...m, owner: 'ernesto.cazzo@amason.es' }));
}

/** El mensaje tal como lo devuelve la API, sin el dueño interno de la copia. */
function visible(m: StoredMessage): Message {
  const { owner: _owner, ...rest } = m;
  return rest;
}

function inFolder(mine: StoredMessage[], folder: string): StoredMessage[] {
  if (folder === 'starred') return mine.filter((m) => m.isStarred && m.folderId !== 'trash');
  return mine.filter((m) => m.folderId === folder);
}

function summary(m: Message) {
  const { id, threadId, folderId, from, to, subject, snippet, sentAt, isRead, isStarred, hasAttachments } = m;
  return { id, threadId, folderId, from, to, subject, snippet, sentAt, isRead, isStarred, hasAttachments };
}

function pickPatch(p: MessagePatch): MessagePatch {
  const out: MessagePatch = {};
  if (typeof p?.isRead === 'boolean') out.isRead = p.isRead;
  if (typeof p?.isStarred === 'boolean') out.isStarred = p.isStarred;
  if (typeof p?.folderId === 'string') out.folderId = p.folderId;
  return out;
}

function toAddress(email: string) {
  const r = MOCK_RECIPIENTS.find((x) => x.email.toLowerCase() === email.toLowerCase());
  return { userId: r?.id ?? null, name: r?.name ?? email, email };
}

/**
 * Responde a las peticiones de la API con MockBackend. Va el ÚLTIMO de la cadena,
 * después del interceptor de sesión, como el servidor real.
 */
export const mockBackendInterceptor: HttpInterceptorFn = (req, next): Observable<HttpEvent<unknown>> => {
  const config = inject(API_CONFIG);
  const base = config.baseUrl.replace(/\/+$/, '');
  if (!req.url.startsWith(base)) return next(req);

  const backend = inject(MockBackend);
  return mockResponse(backend, req, backend.handle(req, req.url.slice(base.length)));
};

/** Convierte la respuesta simulada en la que daría HttpClient, con la latencia del simulado. */
export function mockResponse(backend: MockBackend, req: HttpRequest<unknown>, result: MockResult): Observable<HttpEvent<unknown>> {
  if (result.status >= 400) {
    return timer(backend.latencyMs).pipe(
      mergeMap(() =>
        throwError(
          () => new HttpErrorResponse({ status: result.status, error: result.body, url: req.url, statusText: 'Mock error' }),
        ),
      ),
    );
  }
  return of(new HttpResponse({ status: result.status, body: result.body ?? null, url: req.url })).pipe(
    delay(backend.latencyMs),
  );
};
