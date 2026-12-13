import { NgTemplateOutlet } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, input } from '@angular/core';
import { AuthService } from '../../../core/auth/auth.service';
import { Icon } from '../../../shared/icon';
import { initials, listDate, names, toneFor } from '../data/mail-format';
import { MessageSummary } from '../data/mail.models';
import { MailStore } from '../data/mail.store';

@Component({
  selector: 'app-message-list',
  imports: [Icon, NgTemplateOutlet],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '[class.mobile]': 'mobile()' },
  templateUrl: './message-list.html',
  styleUrl: './message-list.css',
})
export class MessageList {
  protected readonly store = inject(MailStore);
  private readonly auth = inject(AuthService);
  readonly mobile = input(false);

  protected readonly checkedIds = computed(() => [...this.store.checked()]);
  protected readonly title = computed(() => (this.store.query() ? 'Resultados' : (this.store.currentFolder()?.name ?? 'Correo')));
  protected readonly countLabel = computed(() => {
    const n = this.store.page()?.total ?? 0;
    return n === 1 ? '1 correo' : `${n} correos`;
  });
  protected readonly initials = initials;
  protected readonly toneFor = toneFor;

  protected who(m: MessageSummary): string {
    if (m.folderId === 'drafts') return 'Borrador · ' + (m.to.length ? names(m.to) : '(sin destinatario)');
    if (m.folderId === 'sent') return 'Para: ' + names(m.to, this.auth.user()?.email);
    return m.from.name;
  }

  protected avatarName(m: MessageSummary): string {
    return m.folderId === 'sent' || m.folderId === 'drafts' ? (m.to[0]?.name ?? '?') : m.from.name;
  }

  protected date(iso: string): string {
    return listDate(iso);
  }
}
