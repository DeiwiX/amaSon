import { ChangeDetectionStrategy, Component, computed, effect, inject } from '@angular/core';
import { toSignal } from '@angular/core/rxjs-interop';
import { NavigationEnd, Router, RouterLink } from '@angular/router';
import { filter, map } from 'rxjs';
import { UnreadService } from '../features/mail/data/unread.service';
import { Icon } from './icon';

/** Cuánto se ve el aviso antes de cerrarse solo. */
const VISIBLE_MS = 8_000;

/**
 * Aviso de mensajes nuevos en cualquier pantalla (HU-08, RF-100), sin recargar la página.
 * En el propio correo no sale: allí ya se ve la bandeja actualizada.
 */
@Component({
  selector: 'app-new-mail-toast',
  imports: [Icon, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (visible()) {
      <div class="toast anim-fade-up" role="status" aria-live="polite">
        <app-icon name="mail" [size]="18" />
        <span>{{ mail.arrived() === 1 ? 'Tienes un mensaje nuevo' : 'Tienes ' + mail.arrived() + ' mensajes nuevos' }}</span>
        <a routerLink="/correo" (click)="mail.dismiss()">Ver</a>
        <button type="button" aria-label="Cerrar aviso" (click)="mail.dismiss()"><app-icon name="close" [size]="16" /></button>
      </div>
    }
  `,
  styles: `
    .toast { position: fixed; right: 24px; bottom: 24px; z-index: 40; display: flex; align-items: center; gap: 12px;
      padding: 12px 12px 12px 16px; border-radius: 12px; background: var(--navy); color: #fff; box-shadow: var(--sh-2, 0 8px 24px rgba(16, 41, 77, 0.3)); font-size: 14px; }
    a { color: var(--orange); font-weight: 700; text-decoration: none; }
    button { display: flex; border: 0; background: transparent; color: #fff; opacity: 0.7; padding: 4px; cursor: pointer; }
    @media (max-width: 720px) { .toast { left: 12px; right: 12px; bottom: 76px; } }
  `,
})
export class NewMailToast {
  protected readonly mail = inject(UnreadService);
  private readonly url = toSignal(
    inject(Router).events.pipe(filter((e) => e instanceof NavigationEnd), map((e) => e.urlAfterRedirects)),
    { initialValue: '' },
  );
  protected readonly visible = computed(() => this.mail.arrived() > 0 && !this.url().startsWith('/correo'));

  constructor() {
    effect((onCleanup) => {
      if (!this.mail.arrived()) return;
      const t = setTimeout(() => this.mail.dismiss(), VISIBLE_MS);
      onCleanup(() => clearTimeout(t));
    });
  }
}
