import { Injectable, computed, inject, signal } from '@angular/core';
import { Observable, tap } from 'rxjs';
import { ApiError, toApiError } from '../../../core/api/api-error';
import { MailApi } from './mail.api';
import {
  BatchAction,
  DraftRequest,
  MailFolder,
  Message,
  MessagePage,
  MessageSummary,
  SendMessageRequest,
} from './mail.models';

/** Contenido inicial de la ventana de redactar (nuevo, respuesta, reenvío o borrador). */
export interface ComposeSeed {
  draftId?: string | null;
  to?: string[];
  cc?: string[];
  subject?: string;
  bodyText?: string;
  inReplyTo?: string | null;
}

/**
 * Estado de la bandeja de correo con signals. Se provee en MailPage, así que
 * vive mientras la pantalla de correo está abierta y se comparte entre sus hijos.
 * Los componentes leen signals y llaman a métodos; solo esta clase habla con MailApi.
 */
@Injectable()
export class MailStore {
  private readonly api = inject(MailApi);

  readonly folders = signal<MailFolder[]>([]);
  readonly folderId = signal('inbox');
  readonly query = signal('');
  readonly unreadOnly = signal(false);
  readonly page = signal<MessagePage | null>(null);
  readonly loadingList = signal(false);
  readonly listError = signal<ApiError | null>(null);

  readonly selectedId = signal<string | null>(null);
  readonly selected = signal<Message | null>(null);
  readonly loadingMessage = signal(false);

  readonly checked = signal<ReadonlySet<string>>(new Set());
  readonly compose = signal<ComposeSeed | null>(null);
  readonly toast = signal<string | null>(null);

  readonly items = computed(() => this.page()?.items ?? []);
  readonly currentFolder = computed(() => this.folders().find((f) => f.id === this.folderId()) ?? null);
  readonly inboxUnread = computed(() => this.folders().find((f) => f.id === 'inbox')?.unreadCount ?? 0);
  readonly allChecked = computed(() => this.items().length > 0 && this.items().every((m) => this.checked().has(m.id)));

  private toastTimer: ReturnType<typeof setTimeout> | undefined;
  private listRequest = 0;

  init(): void {
    this.loadFolders();
    this.loadList();
  }

  // ---------- Carga ----------

  loadFolders(): void {
    this.api.folders().subscribe({ next: (f) => this.folders.set(f), error: (e) => this.fail(e) });
  }

  loadList(): void {
    const ticket = ++this.listRequest; // descarta respuestas de búsquedas anteriores
    this.loadingList.set(true);
    this.listError.set(null);
    this.api
      .list({ folder: this.folderId(), q: this.query(), unreadOnly: this.unreadOnly(), pageSize: 50 })
      .subscribe({
        next: (page) => {
          if (ticket !== this.listRequest) return;
          this.page.set(page);
          this.loadingList.set(false);
        },
        error: (e) => {
          if (ticket !== this.listRequest) return;
          this.loadingList.set(false);
          this.listError.set(toApiError(e));
        },
      });
  }

  refresh(): void {
    this.loadFolders();
    this.loadList();
  }

  // ---------- Navegación ----------

  selectFolder(id: string): void {
    this.folderId.set(id);
    this.unreadOnly.set(false);
    this.clearSelection();
    this.loadList();
  }

  search(q: string): void {
    this.query.set(q);
    this.checked.set(new Set());
    this.loadList();
  }

  setUnreadOnly(on: boolean): void {
    this.unreadOnly.set(on);
    this.loadList();
  }

  open(summary: MessageSummary): void {
    if (summary.folderId === 'drafts') {
      this.api.get(summary.id).subscribe({
        next: (m) => this.openCompose({ draftId: m.id, to: m.to.map((a) => a.email), subject: m.subject, bodyText: m.bodyText }),
        error: (e) => this.fail(e),
      });
      return;
    }
    this.selectedId.set(summary.id);
    this.loadingMessage.set(true);
    this.api.get(summary.id).subscribe({
      next: (m) => {
        this.selected.set(m);
        this.loadingMessage.set(false);
        if (!m.isRead) this.markRead([m.id], true, false);
      },
      error: (e) => {
        this.loadingMessage.set(false);
        this.fail(e);
      },
    });
  }

  clearSelection(): void {
    this.selectedId.set(null);
    this.selected.set(null);
    this.checked.set(new Set());
  }

  // ---------- Selección múltiple ----------

  toggleCheck(id: string): void {
    const next = new Set(this.checked());
    if (next.has(id)) next.delete(id);
    else next.add(id);
    this.checked.set(next);
  }

  toggleAll(): void {
    this.checked.set(this.allChecked() ? new Set() : new Set(this.items().map((m) => m.id)));
  }

  // ---------- Acciones ----------

  toggleStar(id: string, current: boolean): void {
    this.patchLocal(id, { isStarred: !current });
    this.api.star(id, !current).subscribe({
      next: () => (this.folderId() === 'starred' ? this.refresh() : this.loadFolders()),
      error: (e) => {
        this.patchLocal(id, { isStarred: current });
        this.fail(e);
      },
    });
  }

  markRead(ids: string[], isRead: boolean, announce = true): void {
    ids.forEach((id) => this.patchLocal(id, { isRead }));
    const done = () => {
      this.loadFolders();
      if (announce) this.notify(isRead ? 'Marcado como leído.' : 'Marcado como no leído.');
    };
    if (ids.length === 1) {
      this.api.markRead(ids[0], isRead).subscribe({ next: done, error: (e) => this.fail(e) });
    } else {
      this.api.batch(ids, isRead ? 'markRead' : 'markUnread').subscribe({ next: done, error: (e) => this.fail(e) });
    }
    if (!isRead && ids.includes(this.selectedId() ?? '')) this.clearSelection();
    this.checked.set(new Set());
  }

  /** Archivar, mover a la papelera o restaurar: los mensajes salen de la lista actual. */
  move(ids: string[], action: Extract<BatchAction, 'trash' | 'restore'> | 'archive' | 'inbox'): void {
    if (!ids.length) return;
    const nextId = this.neighbourOf(ids);
    const request: Observable<void> =
      action === 'trash' || action === 'restore'
        ? this.api.batch(ids, action)
        : this.api.batch(ids, 'move', action);
    const label = { trash: 'a la papelera', restore: 'a la bandeja de entrada', archive: 'al archivo', inbox: 'a la bandeja de entrada' }[action];

    request.subscribe({
      next: () => {
        this.notify(`${ids.length > 1 ? ids.length + ' correos movidos' : 'Correo movido'} ${label}.`);
        this.afterRemoval(ids, nextId);
      },
      error: (e) => this.fail(e),
    });
  }

  deleteForever(id: string): void {
    const nextId = this.neighbourOf([id]);
    this.api.deleteForever(id).subscribe({
      next: () => {
        this.notify('Correo eliminado definitivamente.');
        this.afterRemoval([id], nextId);
      },
      error: (e) => this.fail(e),
    });
  }

  // ---------- Redactar ----------

  openCompose(seed: ComposeSeed = {}): void {
    this.compose.set(seed);
  }

  closeCompose(): void {
    this.compose.set(null);
  }

  send(request: SendMessageRequest): Observable<Message> {
    return this.api.send(request).pipe(
      tap(() => {
        this.compose.set(null);
        this.notify('Mensaje enviado.');
        this.refresh();
      }),
    );
  }

  /** Crea o actualiza el borrador y devuelve su id. */
  saveDraft(draftId: string | null | undefined, draft: DraftRequest): Observable<Message> {
    const req = draftId ? this.api.updateDraft(draftId, draft) : this.api.createDraft(draft);
    return req.pipe(
      tap(() => {
        if (this.folderId() === 'drafts') this.loadList();
        this.loadFolders();
      }),
    );
  }

  discardDraft(draftId: string | null | undefined): void {
    this.compose.set(null);
    if (!draftId) return;
    // Un borrador se descarta moviéndolo a la papelera y borrándolo.
    this.api.batch([draftId], 'trash').subscribe({
      next: () => this.api.deleteForever(draftId).subscribe({ next: () => this.refresh(), error: () => this.refresh() }),
      error: (e) => this.fail(e),
    });
    this.notify('Borrador descartado.');
  }

  downloadAttachment(id: string, fileName: string): void {
    this.api.downloadAttachment(id).subscribe({
      next: (blob) => {
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = fileName;
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
      },
      error: (e) => this.fail(e),
    });
  }

  // ---------- Avisos ----------

  notify(text: string): void {
    this.toast.set(text);
    clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => this.toast.set(null), 4000);
  }

  dismissToast(): void {
    this.toast.set(null);
  }

  private fail(err: unknown): void {
    this.notify(toApiError(err).title);
  }

  // ---------- Internos ----------

  private patchLocal(id: string, patch: Partial<MessageSummary>): void {
    const page = this.page();
    if (page) this.page.set({ ...page, items: page.items.map((m) => (m.id === id ? { ...m, ...patch } : m)) });
    const sel = this.selected();
    if (sel?.id === id) this.selected.set({ ...sel, ...patch });
  }

  /** El mensaje que se abrirá cuando desaparezca el seleccionado (como en Gmail). */
  private neighbourOf(ids: string[]): string | null {
    const current = this.selectedId();
    if (!current || !ids.includes(current)) return current;
    const list = this.items();
    const idx = list.findIndex((m) => m.id === current);
    const rest = list.filter((m) => !ids.includes(m.id));
    return rest[Math.min(Math.max(idx, 0), rest.length - 1)]?.id ?? null;
  }

  private afterRemoval(ids: string[], nextId: string | null): void {
    const page = this.page();
    if (page) this.page.set({ ...page, items: page.items.filter((m) => !ids.includes(m.id)), total: page.total - ids.length });
    this.checked.set(new Set());
    this.loadFolders();
    if (nextId && nextId !== this.selectedId()) {
      const next = this.items().find((m) => m.id === nextId);
      if (next) this.open(next);
      else this.clearSelection();
    } else if (!nextId) {
      this.clearSelection();
    }
  }
}
