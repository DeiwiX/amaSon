import { ChangeDetectionStrategy, Component, DestroyRef, OnInit, computed, inject, input, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { Subject, debounceTime, distinctUntilChanged, of, switchMap } from 'rxjs';
import { ApiError, toApiError } from '../../../core/api/api-error';
import { Icon } from '../../../shared/icon';
import { initials, toneFor } from '../data/mail-format';
import { MailApi } from '../data/mail.api';
import { Recipient } from '../data/mail.models';
import { MailStore } from '../data/mail.store';

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

interface Chip { email: string; name: string; }

/** Ventana de redactar estilo Gmail: abajo a la derecha, sobre la bandeja. */
@Component({
  selector: 'app-compose-window',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '[class.mobile]': 'mobile()' },
  templateUrl: './compose-window.html',
  styleUrl: './compose-window.css',
})
export class ComposeWindow implements OnInit {
  private readonly store = inject(MailStore);
  private readonly api = inject(MailApi);
  private readonly destroyRef = inject(DestroyRef);
  readonly mobile = input(false);

  protected readonly to = signal<Chip[]>([]);
  protected readonly toQuery = signal('');
  protected readonly cc = signal('');
  protected readonly showCc = signal(false);
  protected readonly subject = signal('');
  protected readonly body = signal('');
  protected readonly error = signal<string | null>(null);
  protected readonly sending = signal(false);
  protected readonly suggestions = signal<Recipient[]>([]);
  protected readonly active = signal(0);
  private readonly draftId = signal<string | null>(null);
  private inReplyTo: string | null = null;
  private readonly search$ = new Subject<string>();

  protected readonly title = computed(() => this.subject().trim() || (this.draftId() ? 'Borrador' : 'Mensaje nuevo'));
  protected readonly hint = computed(() => (this.draftId() ? 'Borrador guardado' : 'Se guarda como borrador al cerrar'));
  protected readonly initials = initials;
  protected readonly toneFor = toneFor;

  ngOnInit(): void {
    const seed = this.store.compose() ?? {};
    this.draftId.set(seed.draftId ?? null);
    this.inReplyTo = seed.inReplyTo ?? null;
    this.to.set((seed.to ?? []).map((email) => ({ email, name: email })));
    this.cc.set((seed.cc ?? []).join(', '));
    this.showCc.set(!!seed.cc?.length);
    this.subject.set(seed.subject ?? '');
    this.body.set(seed.bodyText ?? '');
    this.resolveNames();

    // Sugerencias del directorio interno mientras se escribe.
    this.search$
      .pipe(
        debounceTime(200),
        distinctUntilChanged(),
        switchMap((q) => (q.trim().length < 2 ? of([]) : this.api.searchRecipients(q.trim(), 5))),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe({
        next: (list) => {
          const chosen = new Set(this.to().map((c) => c.email));
          this.suggestions.set(list.filter((r) => !chosen.has(r.email)));
          this.active.set(0);
        },
        error: () => this.suggestions.set([]),
      });
  }

  protected onToInput(value: string): void {
    this.error.set(null);
    if (/[,;]$/.test(value)) {
      this.toQuery.set(value.slice(0, -1));
      this.commitPending();
      return;
    }
    this.toQuery.set(value);
    this.search$.next(value);
  }

  protected onToKey(e: KeyboardEvent): void {
    const list = this.suggestions();
    if (e.key === 'ArrowDown' && list.length) { e.preventDefault(); this.active.set((this.active() + 1) % list.length); }
    else if (e.key === 'ArrowUp' && list.length) { e.preventDefault(); this.active.set((this.active() - 1 + list.length) % list.length); }
    else if (e.key === 'Enter') {
      e.preventDefault();
      if (list.length) this.addRecipient(list[this.active()]);
      else this.commitPending();
    } else if (e.key === 'Backspace' && !this.toQuery() && this.to().length) {
      this.to.set(this.to().slice(0, -1));
    }
  }

  protected addRecipient(r: Recipient): void {
    if (!this.to().some((c) => c.email === r.email)) this.to.set([...this.to(), { email: r.email, name: r.name }]);
    this.toQuery.set('');
    this.suggestions.set([]);
    this.search$.next('');
  }

  protected removeTo(email: string): void {
    this.to.set(this.to().filter((c) => c.email !== email));
  }

  /**
   * Convierte lo escrito en «Para» en una etiqueta. Solo se comprueba que sea una dirección: a quién
   * se puede escribir lo decide el servidor (RN-19, RF-96): trabajadores, colaboradores validados
   * (por ejemplo, una solicitud aceptada, RF-98) y contactos de confianza.
   */
  protected commitPending(): boolean {
    const v = this.toQuery().trim().toLowerCase();
    if (!v) return true;
    if (!EMAIL.test(v)) { this.error.set(`«${v}» no es una dirección válida. Elige una sugerencia o escribe el correo completo.`); return false; }
    this.addRecipient({ kind: 'user', email: v, name: v });
    this.resolveNames();
    return true;
  }

  protected send(e: Event): void {
    e.preventDefault();
    if (this.sending() || !this.commitPending()) return;
    const cc = this.cc().split(/[,;]/).map((x) => x.trim().toLowerCase()).filter(Boolean);
    if (!this.to().length) return this.error.set('Añade al menos un destinatario.');
    const malCc = cc.find((x) => !EMAIL.test(x));
    if (malCc) return this.error.set(`«${malCc}» no es una dirección válida.`);
    if (!this.subject().trim()) return this.error.set('Escribe un asunto.');

    this.sending.set(true);
    this.store
      .send({
        to: this.to().map((c) => c.email),
        cc,
        subject: this.subject().trim(),
        bodyText: this.body(),
        inReplyTo: this.inReplyTo,
        draftId: this.draftId(),
      })
      .subscribe({
        error: (err: unknown) => {
          this.sending.set(false);
          this.error.set(describe(toApiError(err)));
        },
      });
  }

  protected close(): void {
    const empty = !this.to().length && !this.subject().trim() && !this.body().trim();
    if (empty) { this.store.closeCompose(); return; }
    this.store
      .saveDraft(this.draftId(), { to: this.to().map((c) => c.email), subject: this.subject(), bodyText: this.body() })
      .subscribe({
        next: () => { this.store.closeCompose(); this.store.notify('Borrador guardado.'); },
        error: (err: unknown) => this.error.set(describe(toApiError(err))),
      });
  }

  protected discard(): void {
    this.store.discardDraft(this.draftId());
  }

  /** Sustituye direcciones por nombres usando el directorio. */
  private resolveNames(): void {
    for (const c of this.to().filter((x) => x.name === x.email)) {
      this.api.searchRecipients(c.email, 1).subscribe({
        next: ([hit]) => {
          if (hit?.email === c.email) this.to.set(this.to().map((x) => (x.email === c.email ? { ...x, name: hit.name } : x)));
        },
        error: () => undefined,
      });
    }
  }
}

function describe(err: ApiError): string {
  const fields = Object.values(err.fieldErrors).flat();
  return fields.length ? fields.join(' ') : err.title;
}
