import { ChangeDetectionStrategy, Component, computed, effect, inject, input, signal } from '@angular/core';
import { API_CONFIG, apiUrl } from '../core/api/api-config';
import { Icon } from './icon';

/**
 * Foto de un artículo (escaparate, carrito, catálogo) [PROPUESTA · RF-142]. `imagen` es la URL que
 * da el servidor, relativa a la raíz de la API (`/catalogo/articulos/12/imagen?v=…`); se pide al
 * servidor configurado, así funciona igual en la web, el escritorio, Android e iOS. Sin foto, o
 * si no carga, se ve el icono de caja.
 */
@Component({
  selector: 'app-foto-articulo',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (src(); as s) {
      <img [src]="s" [alt]="alt()" [style.object-fit]="ajuste()" loading="lazy" decoding="async" (error)="fallo.set(true)">
    } @else {
      <app-icon name="box" [size]="icono()" [stroke]="1.5" aria-hidden="true" />
    }
  `,
  styles: `
    :host { display: flex; align-items: center; justify-content: center; overflow: hidden; }
    img { width: 100%; height: 100%; object-fit: cover; display: block; }
  `,
})
export class FotoArticulo {
  private readonly config = inject(API_CONFIG);
  readonly imagen = input<string | null | undefined>(null);
  readonly alt = input('');
  readonly icono = input(34);
  /** `cover` llena el hueco recortando; `contain` enseña la foto entera (escaparate y ficha). */
  readonly ajuste = input<'cover' | 'contain'>('cover');
  protected readonly fallo = signal(false);

  protected readonly src = computed(() => {
    const i = this.imagen();
    if (!i || this.fallo()) return null;
    return /^(data:|blob:|https?:)/.test(i) ? i : apiUrl(this.config, i);
  });

  constructor() {
    // Una foto nueva vuelve a intentarse aunque la anterior fallara.
    effect(() => {
      this.imagen();
      this.fallo.set(false);
    });
  }
}
