import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../../core/api/api-config';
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
 * Si más adelante el backend publica el OpenAPI definitivo, esta clase puede
 * sustituirse por el cliente generado sin tocar los componentes.
 */
@Injectable({ providedIn: 'root' })
export class MailApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  private url(path: string): string {
    return apiUrl(this.config, path);
  }

  folders(): Observable<MailFolder[]> {
    return this.http.get<MailFolder[]>(this.url('/mail/folders'));
  }

  list(query: MessageQuery): Observable<MessagePage> {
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
    return this.http.get<Message>(this.url(`/mail/messages/${encodeURIComponent(messageId)}`));
  }

  thread(threadId: string): Observable<Message[]> {
    return this.http.get<Message[]>(this.url(`/mail/threads/${encodeURIComponent(threadId)}`));
  }

  send(request: SendMessageRequest): Observable<Message> {
    return this.http.post<Message>(this.url('/mail/messages'), request);
  }

  update(messageId: string, patch: MessagePatch): Observable<MessageSummary> {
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
    return this.http.delete<void>(this.url(`/mail/messages/${encodeURIComponent(messageId)}`));
  }

  batch(ids: string[], action: BatchAction, folderId?: string): Observable<void> {
    return this.http.post<void>(this.url('/mail/messages/batch'), { ids, action, ...(folderId ? { folderId } : {}) });
  }

  createDraft(draft: DraftRequest): Observable<Message> {
    return this.http.post<Message>(this.url('/mail/drafts'), draft);
  }

  updateDraft(draftId: string, draft: DraftRequest): Observable<Message> {
    return this.http.put<Message>(this.url(`/mail/drafts/${encodeURIComponent(draftId)}`), draft);
  }

  uploadAttachment(file: File): Observable<Attachment> {
    const form = new FormData();
    form.append('file', file, file.name);
    return this.http.post<Attachment>(this.url('/mail/attachments'), form);
  }

  downloadAttachment(attachmentId: string): Observable<Blob> {
    return this.http.get(this.url(`/mail/attachments/${encodeURIComponent(attachmentId)}`), {
      responseType: 'blob',
    });
  }

  unreadCount(): Observable<UnreadCount> {
    return this.http.get<UnreadCount>(this.url('/mail/unread-count'));
  }

  searchRecipients(q: string, limit = 10): Observable<Recipient[]> {
    const params = new HttpParams().set('q', q).set('limit', limit);
    return this.http.get<Recipient[]>(this.url('/directory/recipients'), { params });
  }
}
