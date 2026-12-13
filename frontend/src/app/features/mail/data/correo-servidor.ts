import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, forkJoin, map, of, switchMap, throwError } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../../core/api/api-config';
import { ApiError } from '../../../core/api/api-error';
import { AuthService } from '../../../core/auth/auth.service';
import {
  BatchAction,
  MailAddress,
  MailFolder,
  Message,
  MessagePage,
  MessagePatch,
  MessageQuery,
  MessageSummary,
  Recipient,
  SendMessageRequest,
  UnreadCount,
} from './mail.models';

/** Contrato real del módulo `correo` (backend/openapi/openapi.json, etiqueta «correo»). */
interface PersonaApi {
  correo: string;
  nombre?: string | null;
}
interface BuzonApi {
  direccion: string;
  nombre: string;
  no_leidos: number;
}
interface MensajeApi {
  id: string;
  hilo: string;
  saliente: boolean;
  de?: PersonaApi | null;
  para: PersonaApi[];
  cc: PersonaApi[];
  asunto: string;
  extracto: string;
  cuerpo?: string | null;
  momento: string;
  carpeta: 'entrada' | 'enviados' | 'papelera' | string;
  leido: boolean;
  destacado: boolean;
}
interface PaginaMensajes {
  datos: MensajeApi[];
  pagina: number;
  tam: number;
  total: number;
}

/** Carpetas de la pantalla ↔ carpetas del servidor. El servidor no tiene destacados, borradores ni archivo. */
const A_SERVIDOR: Record<string, string> = { inbox: 'entrada', sent: 'enviados', trash: 'papelera' };
const A_PANTALLA: Record<string, string> = { entrada: 'inbox', enviados: 'sent', papelera: 'trash' };
const NOMBRES: Record<string, string> = { inbox: 'Bandeja de entrada', sent: 'Enviados', trash: 'Papelera' };

/**
 * Adaptador del correo al servidor real (/api/v1/correo). Traduce el contrato del backend al modelo
 * que usan las pantallas (mail.models.ts), para no tocar los componentes.
 * Lo que el servidor aún no tiene (borradores, adjuntos, archivo, borrado definitivo) responde con
 * un error claro en lugar de fingir que funciona.
 */
@Injectable({ providedIn: 'root' })
export class CorreoServidor {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private readonly auth = inject(AuthService);

  private url(path: string): string {
    return apiUrl(this.config, `/correo${path}`);
  }

  folders(): Observable<MailFolder[]> {
    const total = (carpeta: string) =>
      this.http
        .get<PaginaMensajes>(this.url('/mensajes'), { params: new HttpParams().set('carpeta', carpeta).set('tam', 1) })
        .pipe(map((p) => p.total));
    return forkJoin({
      buzon: this.http.get<BuzonApi>(this.url('/buzon')),
      inbox: total('entrada'),
      sent: total('enviados'),
      trash: total('papelera'),
    }).pipe(
      map(({ buzon, inbox, sent, trash }) => [
        { id: 'inbox', name: NOMBRES['inbox'], system: true, unreadCount: buzon.no_leidos, totalCount: inbox },
        { id: 'sent', name: NOMBRES['sent'], system: true, unreadCount: 0, totalCount: sent },
        { id: 'trash', name: NOMBRES['trash'], system: true, unreadCount: 0, totalCount: trash },
      ]),
    );
  }

  unreadCount(): Observable<UnreadCount> {
    return this.http
      .get<BuzonApi>(this.url('/buzon'))
      .pipe(map((b) => ({ total: b.no_leidos, byFolder: { inbox: b.no_leidos } })));
  }

  list(query: MessageQuery): Observable<MessagePage> {
    const carpeta = A_SERVIDOR[query.folder];
    const pageSize = query.pageSize ?? 50;
    if (!carpeta) return of({ items: [], page: 1, pageSize, total: 0 });
    let params = new HttpParams().set('carpeta', carpeta);
    if (query.q?.trim()) params = params.set('buscar', query.q.trim());
    if (query.unreadOnly) params = params.set('no_leidos', 'true');
    if (query.page) params = params.set('pagina', query.page);
    params = params.set('tam', pageSize);
    return this.http.get<PaginaMensajes>(this.url('/mensajes'), { params }).pipe(
      map((p) => ({ items: p.datos.map((m) => this.resumen(m)), page: p.pagina, pageSize: p.tam, total: p.total })),
    );
  }

  get(id: string): Observable<Message> {
    return this.http.get<MensajeApi>(this.url(`/mensajes/${encodeURIComponent(id)}`)).pipe(map((m) => this.mensaje(m)));
  }

  /** El servidor da el hilo a partir de cualquiera de sus correos. */
  thread(messageId: string): Observable<Message[]> {
    return this.http
      .get<MensajeApi[]>(this.url(`/mensajes/${encodeURIComponent(messageId)}/hilo`))
      .pipe(map((ms) => ms.map((m) => this.mensaje(m))));
  }

  send(r: SendMessageRequest): Observable<Message> {
    if (r.attachmentIds?.length) return noDisponible('Los adjuntos aún no están disponibles en el servidor.');
    const body = { para: r.to, cc: r.cc ?? [], asunto: r.subject, cuerpo: r.bodyText, responde_a: r.inReplyTo ?? null };
    return this.http.post<{ id: string }>(this.url('/mensajes'), body).pipe(switchMap(({ id }) => this.get(id)));
  }

  update(id: string, patch: MessagePatch): Observable<MessageSummary> {
    const pasos: Observable<unknown>[] = [];
    if (patch.isRead !== undefined || patch.isStarred !== undefined) {
      pasos.push(this.http.patch<void>(this.url(`/mensajes/${encodeURIComponent(id)}`), { leido: patch.isRead, destacado: patch.isStarred }));
    }
    if (patch.folderId) pasos.push(this.mover(id, patch.folderId));
    return (pasos.length ? forkJoin(pasos) : of([])).pipe(
      switchMap(() => this.get(id)),
      map((m) => this.resumen2(m)),
    );
  }

  /** El servidor no borra definitivamente: DELETE manda a la papelera. */
  deleteForever(id: string): Observable<void> {
    return this.http.delete<void>(this.url(`/mensajes/${encodeURIComponent(id)}`));
  }

  batch(ids: string[], action: BatchAction, folderId?: string): Observable<void> {
    const una = (id: string): Observable<unknown> => {
      const ruta = this.url(`/mensajes/${encodeURIComponent(id)}`);
      switch (action) {
        case 'markRead': return this.http.patch<void>(ruta, { leido: true });
        case 'markUnread': return this.http.patch<void>(ruta, { leido: false });
        case 'star': return this.http.patch<void>(ruta, { destacado: true });
        case 'unstar': return this.http.patch<void>(ruta, { destacado: false });
        case 'trash': return this.http.delete<void>(ruta);
        case 'restore': return this.http.post<void>(`${ruta}/restaurar`, null);
        case 'move': return this.mover(id, folderId ?? '');
      }
    };
    return ids.length ? forkJoin(ids.map(una)).pipe(map(() => undefined)) : of(undefined);
  }

  searchRecipients(q: string, limit = 10): Observable<Recipient[]> {
    return this.http
      .get<PersonaApi[]>(this.url('/destinatarios'), { params: new HttpParams().set('buscar', q) })
      .pipe(map((ps) => ps.slice(0, limit).map((p) => ({ kind: 'user' as const, name: p.nombre || p.correo, email: p.correo }))));
  }

  private mover(id: string, folderId: string): Observable<unknown> {
    const ruta = this.url(`/mensajes/${encodeURIComponent(id)}`);
    if (folderId === 'trash') return this.http.delete<void>(ruta);
    if (folderId === 'inbox' || folderId === 'sent') return this.http.post<void>(`${ruta}/restaurar`, null);
    return noDisponible('Esa carpeta aún no está disponible en el servidor.');
  }

  private yo(): MailAddress {
    const u = this.auth.user();
    return { userId: u?.id ?? null, name: u?.fullName ?? 'Yo', email: u?.email ?? '' };
  }

  private resumen(m: MensajeApi): MessageSummary {
    return {
      id: m.id,
      threadId: m.hilo,
      folderId: A_PANTALLA[m.carpeta] ?? m.carpeta,
      from: m.de ? direccion(m.de) : this.yo(),
      to: m.para.map(direccion),
      subject: m.asunto,
      snippet: m.extracto,
      sentAt: m.momento,
      isRead: m.leido,
      isStarred: m.destacado,
      hasAttachments: false,
    };
  }

  private resumen2(m: Message): MessageSummary {
    const { id, threadId, folderId, from, to, subject, snippet, sentAt, isRead, isStarred, hasAttachments } = m;
    return { id, threadId, folderId, from, to, subject, snippet, sentAt, isRead, isStarred, hasAttachments };
  }

  private mensaje(m: MensajeApi): Message {
    return { ...this.resumen(m), cc: m.cc.map(direccion), bodyText: m.cuerpo ?? '', bodyHtml: null, inReplyTo: null, attachments: [] };
  }
}

function direccion(p: PersonaApi): MailAddress {
  return { name: p.nombre || p.correo, email: p.correo };
}

/** Error en el mismo formato que los del servidor, para que la pantalla lo muestre igual. */
export function noDisponible<T>(detalle: string): Observable<T> {
  return throwError(() => new ApiError(501, 'Aún no disponible', 'no_disponible', detalle));
}
