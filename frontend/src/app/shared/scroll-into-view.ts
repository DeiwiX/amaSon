import { ElementRef, afterNextRender, inject } from '@angular/core';

/**
 * Para paneles que se abren encima de una lista larga: al pintarse, se dejan a la vista, porque el
 * botón que los abre puede quedar lejos. Se llama desde el constructor del componente.
 */
export function scrollIntoViewOnOpen(): void {
  const host = inject<ElementRef<HTMLElement>>(ElementRef);
  afterNextRender(() => host.nativeElement.scrollIntoView?.({ block: 'nearest', behavior: 'smooth' }));
}
