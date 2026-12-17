import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core';
import { imagen } from '../core/contenidos/contenidos';

/**
 * Logotipo de amaSón: paquete con una furgoneta, en trazo marino sobre naranja.
 *
 * RF-139, RN-27, ADR-0012: es la imagen de contenido `comun.logotipo`, que sirve la base de datos
 * (`/api/v1/contenidos`). Si el servidor no responde o no la tiene, se usa la copia de respaldo
 * `public/marca/logo.png`: versión compacta para tamaños pequeños, generada desde el original
 * `src-tauri/logo-original.png` con `scripts/logo-desde-original.py` (ver `frontend/README.md`).
 *
 * Es decorativo: el nombre «amaSón» va siempre escrito al lado, así que no lleva texto alternativo.
 */
@Component({
  selector: 'app-logo',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { 'aria-hidden': 'true', '[style.width.px]': 'size()', '[style.height.px]': 'size()' },
  template: `<img [src]="src()" alt="" [width]="size()" [height]="size()" draggable="false" />`,
  styles: `
    :host { display: inline-block; flex-shrink: 0; overflow: hidden; border-radius: 22%;
      box-shadow: 0 6px 14px -4px rgba(242, 132, 58, 0.55); }
    img { display: block; width: 100%; height: 100%; }
  `,
})
export class Logo {
  /** Lado en píxeles. */
  readonly size = input(30);
  protected readonly src = computed(() => imagen('comun.logotipo')?.url ?? 'marca/logo.png');
}
