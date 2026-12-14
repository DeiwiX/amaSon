import { DestroyRef, Injectable, effect, inject, signal } from '@angular/core';
import { AuthService } from '../../../core/auth/auth.service';
import { MailApi } from './mail.api';

/** Cada cuánto se consulta el número de no leídos (RNF-12: sin recargar la página). */
export const UNREAD_POLL_MS = 30_000;

/**
 * Avisos de mensajes nuevos en toda la aplicación (HU-08, RF-100). Mientras haya sesión y el
 * usuario pueda usar el correo, consulta cada 30 s GET /mail/unread-count; el menú lateral, el
 * panel y las pestañas del móvil leen `count`. Cuando sube, `arrived` dice cuántos han llegado
 * para enseñar el aviso. Con la pestaña oculta no se consulta (RNF-03: equipos modestos).
 */
@Injectable({ providedIn: 'root' })
export class UnreadService {
  private readonly auth = inject(AuthService);
  private readonly api = inject(MailApi);

  /** Correos sin leer en la bandeja de entrada; null mientras no se sabe. */
  readonly count = signal<number | null>(null);
  /** Cuántos han llegado en la última consulta (0 si ninguno). Se pone a 0 al cerrar el aviso. */
  readonly arrived = signal(0);

  private timer: ReturnType<typeof setInterval> | undefined;

  constructor() {
    effect(() => {
      const on = !!this.auth.user() && this.auth.canUseMail();
      clearInterval(this.timer);
      if (!on) {
        this.count.set(null);
        this.arrived.set(0);
        return;
      }
      this.check();
      this.timer = setInterval(() => document.visibilityState !== 'hidden' && this.check(), UNREAD_POLL_MS);
    });
    inject(DestroyRef).onDestroy(() => clearInterval(this.timer));
  }

  /** Consulta ya (al abrir el correo, al leer un mensaje…). */
  check(): void {
    this.api.unreadCount().subscribe({
      next: (c) => this.set(c.total),
      error: () => {},
    });
  }

  /** El correo sabe el número exacto tras cada acción: lo comunica sin esperar a la consulta. */
  set(total: number): void {
    const before = this.count();
    if (before !== null && total > before) this.arrived.set(total - before);
    this.count.set(total);
  }

  dismiss(): void {
    this.arrived.set(0);
  }
}
