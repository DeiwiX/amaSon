import { DestroyRef, Injectable, Signal, inject, signal } from '@angular/core';

/** Ancho máximo (px) en el que se usa la interfaz móvil (PWA / Tauri móvil). */
export const MOBILE_MAX = 720;

/** Puntos de corte como signals, para cambiar de plantilla (no solo de CSS). */
@Injectable({ providedIn: 'root' })
export class Viewport {
  readonly mobile: Signal<boolean> = this.watch(`(max-width: ${MOBILE_MAX}px)`);

  private watch(query: string): Signal<boolean> {
    // Sin matchMedia (pruebas o SSR) se asume escritorio.
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return signal(false);
    const mql = window.matchMedia(query);
    const value = signal(mql.matches);
    const onChange = (e: MediaQueryListEvent) => value.set(e.matches);
    mql.addEventListener('change', onChange);
    inject(DestroyRef).onDestroy(() => mql.removeEventListener('change', onChange));
    return value.asReadonly();
  }
}
