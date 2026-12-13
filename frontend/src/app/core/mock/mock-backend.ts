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
import { AccessRequest, AuthSession, LoginRequest, User } from '../auth/auth.models';
import {
  BatchAction,
  DraftRequest,
  MailFolder,
  Message,
  MessagePatch,
  SendMessageRequest,
} from '../../features/mail/data/mail.models';
import { visibleModules } from '../auth/app-modules';
import { MOCK_PACKAGES, MOCK_PASSWORD, MOCK_RECIPIENTS, MOCK_ROLES, MOCK_USERS, seedMessages } from './mock-data';

interface MockResult {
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
 * Backend simulado que cumple docs/api/openapi.yaml. Permite desarrollar y probar
 * el frontend sin el servidor Rust. Se activa con `mockBackend: MOCK_SETUP` (solo en environment.development.ts).
 * Estado solo en memoria: se reinicia al recargar la página.
 */
@Injectable({ providedIn: 'root' })
export class MockBackend {
  latencyMs = 250;
  /** Vida del token de acceso simulado, en segundos. */
  accessTtl = 900;

  private messages: Message[] = seedMessages();
  private validTokens = new Map<string, string>(); // token → userId
  /** Simula la cookie HttpOnly de refresco: usuario con sesión "recordada". */
  private refreshUserId: string | null = null;
  private seq = 0;

  reset(): void {
    this.messages = seedMessages();
    this.validTokens.clear();
    this.refreshUserId = null;
    this.seq = 0;
  }

  /** Para pruebas: invalida los tokens de acceso como si hubieran caducado. */
  expireAccessTokens(): void {
    this.validTokens.clear();
  }

  handle(req: HttpRequest<unknown>, path: string): MockResult {
    const method = req.method;
    const [route] = path.split('?');

    // ---- Auth pública ----
    if (method === 'POST' && route === '/auth/login') return this.login(req.body as LoginRequest);
    if (method === 'POST' && route === '/auth/refresh') return this.refresh();
    if (method === 'POST' && route === '/auth/access-requests') return this.accessRequest(req.body as AccessRequest);
    if (method === 'POST' && route === '/auth/password-recovery') return { status: 202 };

    const pkg = route.match(/^\/packages\/([^/]+)\/exists$/);
    if (method === 'GET' && pkg) {
      const id = decodeURIComponent(pkg[1]).toUpperCase();
      return MOCK_PACKAGES.includes(id) ? { status: 204 } : problem(404, 'No encontramos ningún paquete con ese ID', 'PACKAGE_NOT_FOUND');
    }

    const trk = route.match(/^\/tracking\/([^/]+)$/);
    if (method === 'GET' && trk) {
      const id = decodeURIComponent(trk[1]).toUpperCase();
      return MOCK_PACKAGES.includes(id) ? { status: 200, body: mockTracking(id) } : problem(404, 'No encontramos ningún paquete con ese ID', 'PACKAGE_NOT_FOUND');
    }

    // ---- A partir de aquí, token obligatorio ----
    const user = this.authenticate(req);
    if (!user) return problem(401, 'Tu sesión ha caducado', 'AUTH_TOKEN_INVALID');

    if (method === 'POST' && route === '/auth/logout') {
      this.refreshUserId = null;
      this.validTokens.forEach((uid, token) => uid === user.id && this.validTokens.delete(token));
      return { status: 204 };
    }
    if (method === 'GET' && route === '/auth/me') return { status: 200, body: user };
    if (method === 'GET' && route === '/me/dashboard') return { status: 200, body: this.dashboard(user) };
    if (route.startsWith('/admin/')) {
      if (!user.permissions.includes('usuario.consultar')) return problem(403, 'No tienes permiso para esta acción', 'PERMISSION_DENIED');
      if (method === 'GET' && route === '/admin/users') return { status: 200, body: this.adminUsers() };
      if (method === 'GET' && route === '/admin/roles') return { status: 200, body: MOCK_ROLES };
    }

    if (!user.permissions.includes('correo.consultar') && (route.startsWith('/mail') || route.startsWith('/directory'))) {
      return problem(403, 'El correo interno es solo para trabajadores', 'MAIL_FORBIDDEN');
    }

    if (method === 'GET' && route === '/mail/folders') return { status: 200, body: this.folders() };
    if (method === 'GET' && route === '/mail/unread-count') return { status: 200, body: this.unreadCount() };
    if (method === 'GET' && route === '/mail/messages') return { status: 200, body: this.list(req) };
    if (method === 'POST' && route === '/mail/messages') {
      if (!user.permissions.includes('correo.crear')) return problem(403, 'No tienes permiso para esta acción', 'PERMISSION_DENIED');
      return this.send(user, req.body as SendMessageRequest);
    }
    if (method === 'POST' && route === '/mail/messages/batch') return this.batch(req.body as { ids: string[]; action: BatchAction; folderId?: string });
    if (method === 'POST' && route === '/mail/drafts') return this.saveDraft(user, req.body as DraftRequest);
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
      const att = this.messages.flatMap((m) => m.attachments).find((a) => a.id === decodeURIComponent(attMatch[1]));
      if (!att) return problem(404, 'Adjunto no encontrado', 'MAIL_NOT_FOUND');
      return { status: 200, body: new Blob([`Archivo ficticio: ${att.fileName}`], { type: 'text/plain' }) };
    }

    const msgMatch = route.match(/^\/mail\/messages\/([^/]+)$/);
    if (msgMatch) {
      const m = this.messages.find((x) => x.id === decodeURIComponent(msgMatch[1]));
      if (!m) return problem(404, 'Mensaje no encontrado', 'MAIL_NOT_FOUND');
      if (method === 'GET') return { status: 200, body: m };
      if (method === 'PATCH') {
        Object.assign(m, pickPatch(req.body as MessagePatch));
        return { status: 200, body: summary(m) };
      }
      if (method === 'DELETE') {
        if (m.folderId !== 'trash') return problem(409, 'Solo se puede borrar definitivamente desde la papelera', 'MAIL_NOT_IN_TRASH');
        this.messages = this.messages.filter((x) => x !== m);
        return { status: 204 };
      }
    }

    const threadMatch = route.match(/^\/mail\/threads\/([^/]+)$/);
    if (threadMatch && method === 'GET') {
      const id = decodeURIComponent(threadMatch[1]);
      const items = this.messages.filter((x) => x.threadId === id).sort((a, b) => a.sentAt.localeCompare(b.sentAt));
      return items.length ? { status: 200, body: items } : problem(404, 'Conversación no encontrada', 'MAIL_NOT_FOUND');
    }

    const draftMatch = route.match(/^\/mail\/drafts\/([^/]+)$/);
    if (draftMatch && method === 'PUT') {
      const d = this.messages.find((x) => x.id === decodeURIComponent(draftMatch[1]) && x.folderId === 'drafts');
      if (!d) return problem(404, 'Borrador no encontrado', 'MAIL_NOT_FOUND');
      Object.assign(d, this.draftFields(req.body as DraftRequest));
      return { status: 200, body: d };
    }

    return problem(404, `Ruta no simulada: ${method} ${route}`, 'MOCK_ROUTE_NOT_FOUND');
  }

  // ---------- Auth ----------

  private login(body: LoginRequest): MockResult {
    const user = MOCK_USERS.find(
      (u) => u.email.toLowerCase() === body?.email?.toLowerCase() && u.accountType === body.accountType,
    );
    if (!user || body.password !== MOCK_PASSWORD) {
      return problem(401, 'Correo o contraseña incorrectos', 'AUTH_INVALID_CREDENTIALS');
    }
    this.refreshUserId = user.id;
    return { status: 200, body: this.session(user) };
  }

  private refresh(): MockResult {
    const user = MOCK_USERS.find((u) => u.id === this.refreshUserId);
    if (!user) return problem(401, 'No hay sesión que renovar', 'AUTH_REFRESH_INVALID');
    return { status: 200, body: this.session(user) };
  }

  private accessRequest(body: AccessRequest): MockResult {
    const errors: Record<string, string[]> = {};
    if (!body?.fullName?.trim()) errors['fullName'] = ['El nombre es obligatorio'];
    if (!/@amason\.es$/i.test(body?.email ?? '')) errors['email'] = ['Usa tu correo corporativo @amason.es'];
    if ((body?.password ?? '').length < 8) errors['password'] = ['Mínimo 8 caracteres'];
    if (Object.keys(errors).length) return problem(422, 'Revisa los datos del formulario', 'VALIDATION_FAILED', errors);
    if (MOCK_USERS.some((u) => u.email.toLowerCase() === body.email.toLowerCase())) {
      return problem(409, 'Ya existe una cuenta con ese correo', 'ACCOUNT_EXISTS');
    }
    return { status: 202, body: { id: this.nextId('req'), status: 'pending' } };
  }

  private session(user: User): AuthSession {
    const token = `mock.${user.id}.${++this.seq}`;
    this.validTokens.set(token, user.id);
    return { accessToken: token, tokenType: 'Bearer', expiresIn: this.accessTtl, user };
  }

  private authenticate(req: HttpRequest<unknown>): User | null {
    const header = req.headers.get('Authorization') ?? '';
    const token = header.startsWith('Bearer ') ? header.slice(7) : '';
    const userId = this.validTokens.get(token);
    return MOCK_USERS.find((u) => u.id === userId) ?? null;
  }

  // ---------- Panel por rol ----------

  private dashboard(user: User) {
    const values: Record<string, [number, string]> = {
      envios: [5, 'envíos en curso'], paquetes: [1, 'en el centro logístico'], rutas: [1, 'rutas activas'], flota: [2, 'vehículos'],
      stock: [3, 'artículos bajo mínimo'], pedidos: [1, 'pedidos abiertos'], compras: [0, 'pedidos a proveedor abiertos'],
      facturas: [1, 'pendientes de cobro'], clientes: [3, 'clientes activos'], proveedores: [2, 'proveedores'],
      informes: [1, 'reclamaciones por revisar'], empleados: [15, 'trabajadores en activo'], usuarios: [MOCK_USERS.length, 'cuentas activas'],
      auditoria: [4, 'eventos registrados hoy'], configuracion: [5, 'parámetros del sistema'],
    };
    const modules = visibleModules(user).map((m) => ({
      id: m.id, title: m.title, icon: m.icon, permission: m.permission, route: m.route ?? null,
      value: values[m.id]?.[0] ?? 0, hint: values[m.id]?.[1] ?? '',
    }));
    return { user, modules };
  }

  private adminUsers() {
    return MOCK_USERS.map((u) => ({
      id: u.id, email: u.email, type: u.accountType === 'employee' ? 'interno' : 'cliente', status: 'activo', lastAccess: null,
      employeeCode: null, fullName: u.fullName, position: u.position ?? null, department: u.department, roles: u.roles, level: u.level ?? 0,
    }));
  }

  // ---------- Correo ----------

  private folders(): MailFolder[] {
    return Object.entries(FOLDER_NAMES).map(([id, name]) => {
      const items = this.inFolder(id);
      return { id, name, system: true, totalCount: items.length, unreadCount: items.filter((m) => !m.isRead).length };
    });
  }

  private unreadCount() {
    const byFolder: Record<string, number> = {};
    for (const f of this.folders()) byFolder[f.id] = f.unreadCount;
    return { total: byFolder['inbox'] ?? 0, byFolder };
  }

  private inFolder(folder: string): Message[] {
    if (folder === 'starred') return this.messages.filter((m) => m.isStarred && m.folderId !== 'trash');
    return this.messages.filter((m) => m.folderId === folder);
  }

  private list(req: HttpRequest<unknown>) {
    const p = req.params;
    const q = (p.get('q') ?? '').toLowerCase();
    const page = Math.max(1, Number(p.get('page') ?? 1));
    const pageSize = Math.min(100, Math.max(1, Number(p.get('pageSize') ?? 50)));
    const from = p.get('from');
    const to = p.get('to');
    const items = this.inFolder(p.get('folder') ?? 'inbox')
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

  private send(user: User, body: SendMessageRequest): MockResult {
    const errors: Record<string, string[]> = {};
    if (!body?.to?.length) errors['to'] = ['Añade al menos un destinatario'];
    const external = [...(body?.to ?? []), ...(body?.cc ?? []), ...(body?.bcc ?? [])].filter(
      (e) => !/@amason\.es$/i.test(e),
    );
    if (external.length) errors['to'] = [`Solo se puede escribir a direcciones de amaSón (RN-19): ${external.join(', ')}`];
    if (!body?.subject?.trim()) errors['subject'] = ['El asunto es obligatorio'];
    if (Object.keys(errors).length) return problem(422, 'Revisa el mensaje', 'VALIDATION_FAILED', errors);

    if (body.draftId) this.messages = this.messages.filter((m) => m.id !== body.draftId);
    const replied = body.inReplyTo ? this.messages.find((m) => m.id === body.inReplyTo) : undefined;
    const id = this.nextId('m');
    const sent: Message = {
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
    return { status: 201, body: sent };
  }

  private saveDraft(user: User, body: DraftRequest): MockResult {
    const id = this.nextId('d');
    const draft: Message = {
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
    return { status: 201, body: draft };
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

  private batch(body: { ids: string[]; action: BatchAction; folderId?: string }): MockResult {
    if (body.action === 'move' && !body.folderId) {
      return problem(422, 'Falta la carpeta de destino', 'VALIDATION_FAILED', { folderId: ['Obligatorio con move'] });
    }
    for (const m of this.messages.filter((x) => body.ids.includes(x.id))) {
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

/** Seguimiento simulado: AMS-2038 en directo (5 paradas), AMS-2017 a 12 paradas, AMS-2041 en almacén. */
function mockTracking(id: string) {
  const ev = (status: string, name: string, at: string, place: string | null = null) => ({ status, name, at, place, note: null });
  const events = [ev('registrado', 'Registrado', '2026-12-10T08:00:00Z'), ev('en_almacen', 'En almacén', '2026-12-10T10:00:00Z', 'Centro logístico Sevilla')];
  const onRoute = id !== 'AMS-2041';
  if (onRoute) events.push(ev('en_reparto', 'En reparto', '2026-12-11T08:05:00Z'));
  const remaining = id === 'AMS-2038' ? 5 : onRoute ? 12 : null;
  const live = remaining !== null && remaining < 7;
  const t = (Date.now() / 1000 / 60) % 1; // la furgoneta avanza un poco cada minuto
  const van: [number, number] = [37.3990 - 0.0148 * t, -5.9620 - 0.042 * t];
  return {
    trackingCode: id,
    status: onRoute ? { code: 'en_reparto', name: 'En reparto', final: false } : { code: 'en_almacen', name: 'En almacén', final: false },
    destination: { label: '41010 Sevilla' },
    estimatedDelivery: '2026-12-11',
    deliveredAt: null,
    events,
    live: {
      enabled: live, threshold: 7, stopsRemaining: remaining,
      vehicle: live ? { lat: van[0], lng: van[1], speedKmh: 30, at: new Date().toISOString() } : null,
      destination: live ? { lat: 37.384, lng: -6.004 } : null,
      path: live ? [van, [37.3935, -5.9705], [37.3891, -5.9845], [37.386, -5.993], [37.3842, -6.004]] : [],
      etaMinutes: live ? 25 : null,
      source: live ? 'linea' : null,
    },
    notification: live ? { sent: true, channel: 'correo', at: '2026-12-11T08:05:00Z' } : { sent: false },
  };
}

function problem(status: number, title: string, code: string, errors?: Record<string, string[]>): MockResult {
  return { status, body: { type: 'about:blank', title, status, code, ...(errors ? { errors } : {}) } };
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
 * para que el interceptor de auth añada el token antes, como haría con el servidor real.
 */
export const mockBackendInterceptor: HttpInterceptorFn = (req, next): Observable<HttpEvent<unknown>> => {
  const config = inject(API_CONFIG);
  const base = config.baseUrl.replace(/\/+$/, '');
  if (!req.url.startsWith(base)) return next(req);

  const backend = inject(MockBackend);
  const result = backend.handle(req, req.url.slice(base.length));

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
