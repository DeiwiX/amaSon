import { ChangeDetectionStrategy, Component, input } from '@angular/core';

/**
 * Logotipo de amaSón: paquete con una furgoneta, en trazo marino sobre naranja.
 *
 * [PROVISIONAL] RF-139, RN-27, ADR-0012: el logotipo es la imagen de contenido `comun.logotipo`
 * y debe servirse desde la base de datos. Hasta que el servidor sirva `/contenidos`, se usa la
 * copia de `public/marca/logo.png`: versión compacta para tamaños pequeños, generada desde el original
 * `src-tauri/logo-original.png` con `scripts/logo-desde-original.py` (ver `frontend/README.md`).
 * Cuando exista el servicio, solo cambia `src`; las pantallas usan siempre `<app-logo>`.
 *
 * Es decorativo: el nombre «amaSón» va siempre escrito al lado, así que no lleva texto alternativo.
 */
@Component({
  selector: 'app-logo',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { 'aria-hidden': 'true', '[style.width.px]': 'size()', '[style.height.px]': 'size()' },
  template: `<img [src]="src" alt="" [width]="size()" [height]="size()" draggable="false" />`,
  styles: `
    :host { display: inline-block; flex-shrink: 0; overflow: hidden; border-radius: 22%;
      box-shadow: 0 6px 14px -4px rgba(242, 132, 58, 0.55); }
    img { display: block; width: 100%; height: 100%; }
  `,
})
export class Logo {
  /** Lado en píxeles. */
  readonly size = input(30);
  protected readonly src = 'marca/logo.png';
}
