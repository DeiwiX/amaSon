import { Component, signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { API_CONFIG } from '../core/api/api-config';
import { FotoArticulo } from './foto-articulo';

@Component({
  imports: [FotoArticulo],
  template: `<app-foto-articulo [imagen]="imagen()" alt="Taza" />`,
})
class Anfitrion {
  readonly imagen = signal<string | null>(null);
}

describe('FotoArticulo', () => {
  beforeEach(() => TestBed.configureTestingModule({ providers: [{ provide: API_CONFIG, useValue: { baseUrl: 'http://servidor:8080/api/v1' } }] }));

  it('pide la foto al servidor configurado y, sin foto o si falla, enseña el icono', () => {
    const f = TestBed.createComponent(Anfitrion);
    f.detectChanges();
    const el = f.nativeElement as HTMLElement;
    expect(el.querySelector('img')).toBeNull();
    expect(el.querySelector('app-icon')).not.toBeNull();

    f.componentInstance.imagen.set('/catalogo/articulos/7/imagen?v=abc');
    f.detectChanges();
    const img = el.querySelector('img')!;
    expect(img.getAttribute('src')).toBe('http://servidor:8080/api/v1/catalogo/articulos/7/imagen?v=abc');
    expect(img.alt).toBe('Taza');

    img.dispatchEvent(new Event('error'));
    f.detectChanges();
    expect(el.querySelector('img')).toBeNull();

    f.componentInstance.imagen.set('data:image/svg+xml,%3Csvg%2F%3E');
    f.detectChanges();
    expect(el.querySelector('img')!.getAttribute('src')).toBe('data:image/svg+xml,%3Csvg%2F%3E');
  });
});
