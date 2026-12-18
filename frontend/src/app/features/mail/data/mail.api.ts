import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../../core/api/api-config';
import { AuthService } from '../../../core/auth/auth.service';
import { CorreoServidor, noDisponible } from './correo-servidor';
import {
  Attachment,
  BatchAction,
  DraftRequest,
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

/**
 * Acceso HTTP al correo. Un método por operación del contrato, sin lógica de
 * pantalla: los componentes y stores trabajan con estos Observables.
 *
 * Si el servidor tiene el módulo `correo` de verdad (GET /modulos, sin marca de simulado), todo va al
 * adaptador CorreoServidor (/api/v1/correo). Si no, a la propuesta /mail/*, que hoy solo atiende el
 * simulado (desarrollo y demo).
 */
@Injectable({ providedIn: 'root' })
export class MailApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private readonly auth = inject(AuthService);
  private readonly servidor = inject(CorreoServidor);

  /**
   * true si el correo lo atiende el servidor: tiene el módulo `correo` (o no se ha podido saber) y
   * no es el simulado. Si /modulos falló al arrancar (el servidor aún no estaba listo), las rutas
   * /mail/* no existen en el servidor y la pantalla mostraba «no encontrado: ruta».
   */
  private real(): boolean {
    return this.auth.isModuleActive('correo') && !this.auth.isModuleSimulated('correo');
  }

  private url(path: string): string {
    return apiUrl(this.config, path);
  }

  folders(): Observable<MailFolder[]> {
    if (this.real()) return this.servidor.folders();
    return this.http.get<MailFolder[]>(this.url('/mail/folders'));
  }

  list(query: MessageQuery): Observable<MessagePage> {
    if (this.real()) return this.servidor.list(query);
    let params = new HttpParams().set('folder', query.folder);
    if (query.q?.trim()) params = params.set('q', query.q.trim());
    if (query.unreadOnly) params = params.set('unreadOnly', 'true');
    if (query.from) params = params.set('from', query.from);
    if (query.to) params = params.set('to', query.to);
    if (query.page) params = params.set('page', query.page);
    if (query.pageSize) params = params.set('pageSize', query.pageSize);
    return this.http.get<MessagePage>(this.url('/mail/messages'), { params });
  }

  get(messageId: string): Observable<Message> {
    if (this.real()) return this.servidor.get(messageId);
    return this.http.get<Message>(this.url(`/mail/messages/${encodeURIComponent(messageId)}`));
  }

  thread(threadId: string): Observable<Message[]> {
    if (this.real()) return this.servidor.thread(threadId);
    return this.http.get<Message[]>(this.url(`/mail/threads/${encodeURIComponent(threadId)}`));
  }

  send(request: SendMessageRequest): Observable<Message> {
    if (this.real()) return this.servidor.send(request);
    return this.http.post<Message>(this.url('/mail/messages'), request);
  }

  update(messageId: string, patch: MessagePatch): Observable<MessageSummary> {
    if (this.real()) return this.servidor.update(messageId, patch);
    return this.http.patch<MessageSummary>(this.url(`/mail/messages/${encodeURIComponent(messageId)}`), patch);
  }

  markRead(messageId: string, isRead = true): Observable<MessageSummary> {
    return this.update(messageId, { isRead });
  }

  star(messageId: string, isStarred = true): Observable<MessageSummary> {
    return this.update(messageId, { isStarred });
  }

  moveTo(messageId: string, folderId: string): Observable<MessageSummary> {
    return this.update(messageId, { folderId });
  }

  /** Borrado definitivo: el servidor solo lo permite desde la papelera. */
  deleteForever(messageId: string): Observable<void> {
    if (this.real()) return this.servidor.deleteForever(messageId);
    return this.http.delete<void>(this.url(`/mail/messages/${encodeURIComponent(messageId)}`));
  }

  batch(ids: string[], action: BatchAction, folderId?: string): Observable<void> {
    if (this.real()) return this.servidor.batch(ids, action, folderId);
    return this.http.post<void>(this.url('/mail/messages/batch'), { ids, action, ...(folderId ? { folderId } : {}) });
  }

  createDraft(draft: DraftRequest): Observable<Message> {
    if (this.real()) return noDisponible('Los borradores aún no se guardan en el servidor: envía el correo o descártalo.');
    return this.http.post<Message>(this.url('/mail/drafts'), draft);
  }

  updateDraft(draftId: string, draft: DraftRequest): Observable<Message> {
    if (this.real()) return noDisponible('Los borradores aún no se guardan en el servidor: envía el correo o descártalo.');
    return this.http.put<Message>(this.url(`/mail/drafts/${encodeURIComponent(draftId)}`), draft);
  }

  uploadAttachment(file: File): Observable<Attachment> {
    if (this.real()) return noDisponible('Los adjuntos aún no están disponibles en el servidor.');
    const form = new FormData();
    form.append('file', file, file.name);
    return this.http.post<Attachment>(this.url('/mail/attachments'), form);
  }

  downloadAttachment(attachmentId: string): Observable<Blob> {
    if (this.real()) return noDisponible('Los adjuntos aún no están disponibles en el servidor.');
    return this.http.get(this.url(`/mail/attachments/${encodeURIComponent(attachmentId)}`), {
      responseType: 'blob',
    });
  }

  unreadCount(): Observable<UnreadCount> {
    if (this.real()) return this.servidor.unreadCount();
    return this.http.get<UnreadCount>(this.url('/mail/unread-count'));
  }

  searchRecipients(q: string, limit = 10): Observable<Recipient[]> {
    if (this.real()) return this.servidor.searchRecipients(q, limit);
    const params = new HttpParams().set('q', q).set('limit', limit);
    return this.http.get<Recipient[]>(this.url('/directory/recipients'), { params });
  }
}
