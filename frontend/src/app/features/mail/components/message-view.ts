import { ChangeDetectionStrategy, Component, computed, inject, input } from '@angular/core';
import { AuthService } from '../../../core/auth/auth.service';
import { Icon } from '../../../shared/icon';
import { fileKind, fileSize, fullDate, initials, names, toneFor } from '../data/mail-format';
import { Message } from '../data/mail.models';
import { MailStore } from '../data/mail.store';

@Component({
  selector: 'app-message-view',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '[class.mobile]': 'mobile()' },
  templateUrl: './message-view.html',
  styleUrl: './message-view.css',
})
export class MessageView {
  protected readonly store = inject(MailStore);
  private readonly auth = inject(AuthService);
  readonly mobile = input(false);

  protected readonly current = computed(() => {
    const m = this.store.selected();
    return m ? [m] : [];
  });
  protected readonly me = computed(() => this.auth.user()?.email);
  /** Con la matriz aprobada, quien usa su buzón puede escribir y borrar en él (correo.mi_buzon_usar). */
  protected readonly canDelete = computed(() => this.auth.hasPermission('correo.mi_buzon_usar'));
  protected readonly canWrite = computed(() => this.auth.hasPermission('correo.mi_buzon_usar'));
  protected readonly position = computed(() => {
    const items = this.store.items();
    const idx = items.findIndex((m) => m.id === this.store.selectedId());
    return idx >= 0 ? `${idx + 1} de ${this.store.page()?.total ?? items.length}` : '';
  });

  protected readonly initials = initials;
  protected readonly toneFor = toneFor;
  protected readonly names = names;
  protected readonly fullDate = fullDate;
  protected readonly fileSize = fileSize;
  protected readonly fileKind = fileKind;

  protected folderName(m: Message): string {
    return this.store.folders().find((f) => f.id === m.folderId)?.name ?? '';
  }

  protected reply(m: Message, all: boolean): void {
    const me = this.me();
    const to = all
      ? [m.from, ...m.to, ...m.cc].map((a) => a.email).filter((e, i, arr) => e !== me && arr.indexOf(e) === i)
      : [m.from.email];
    const quoted = m.bodyText.split('\n').map((l) => '> ' + l).join('\n');
    this.store.openCompose({
      to,
      subject: /^re:/i.test(m.subject) ? m.subject : 'Re: ' + m.subject,
      bodyText: `\n\nEl ${fullDate(m.sentAt)}, ${m.from.name} escribió:\n${quoted}`,
      inReplyTo: m.id,
    });
  }

  protected forward(m: Message): void {
    this.store.openCompose({
      subject: /^rv:/i.test(m.subject) ? m.subject : 'Rv: ' + m.subject,
      bodyText: `\n\n— Mensaje reenviado —\nDe: ${m.from.name} <${m.from.email}>\nFecha: ${fullDate(m.sentAt)}\nAsunto: ${m.subject}\n\n${m.bodyText}`,
    });
  }
}
