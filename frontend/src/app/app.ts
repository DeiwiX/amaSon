import { Component } from '@angular/core';
import { RouterOutlet } from '@angular/router';
import { AvisoActualizacion } from './shared/aviso-actualizacion';
import { AvisosEmergentes } from './shared/avisos-emergentes';
import { NewMailToast } from './shared/new-mail-toast';

@Component({
  selector: 'app-root',
  imports: [RouterOutlet, NewMailToast, AvisoActualizacion, AvisosEmergentes],
  templateUrl: './app.html',
  host: { '(document:pointerdown)': 'ripple($event)' },
})
export class App {
  /**
   * Efecto de onda al pulsar cualquier botón o enlace de la app.
   * Un solo oyente global: así no hay que añadir nada en cada componente.
   * Para desactivarlo en una zona, añade el atributo data-no-ripple.
   */
  protected ripple(event: PointerEvent): void {
    if (event.button !== 0) return;
    const el = (event.target as Element | null)?.closest<HTMLElement>('button, a');
    if (!el || (el as HTMLButtonElement).disabled || el.closest('[data-no-ripple]')) return;

    const style = getComputedStyle(el);
    if (style.position === 'static') el.style.position = 'relative';
    el.style.overflow = 'hidden';

    const rect = el.getBoundingClientRect();
    const size = Math.max(rect.width, rect.height) * 2;
    const dot = document.createElement('span');
    dot.className = 'ripple';
    dot.setAttribute('aria-hidden', 'true');
    dot.style.width = dot.style.height = `${size}px`;
    dot.style.left = `${event.clientX - rect.left - size / 2}px`;
    dot.style.top = `${event.clientY - rect.top - size / 2}px`;
    el.appendChild(dot);
    dot.addEventListener('animationend', () => dot.remove(), { once: true });
    setTimeout(() => dot.remove(), 900); // por si la animación está desactivada
  }
}
