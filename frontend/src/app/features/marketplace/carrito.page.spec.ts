import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter, Router } from '@angular/router';
import { provideApi } from '../../core/api/provide-api';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { CarritoPage } from './carrito.page';
import { CarritoService } from './carrito.service';

/** Carrito sin sesión: «Continuar con la compra» abre el inicio de sesión encima, sin salir del carrito (RF-142). */
describe('CarritoPage · inicio de sesión en ventana emergente', () => {
  beforeEach(() => {
    localStorage.removeItem('amason.carrito');
    TestBed.configureTestingModule({
      imports: [CarritoPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(CarritoService).anadir({
      id: '1', codigo: 'ART-1', nombre: 'Artículo 1', descripcion: null, precio_venta: { centimos: 1000, moneda: 'EUR' },
      porcentaje_impuesto: 21, disponible: true, existencias: 5, origen_stock: 'almacen_propio',
    });
  });

  function montar() {
    const fixture = TestBed.createComponent(CarritoPage);
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    const continuar = () => {
      [...el.querySelectorAll<HTMLElement>('.acciones .primary')].find((b) => b.textContent?.includes('Continuar con la compra'))!.click();
      fixture.detectChanges();
    };
    const ventana = () => el.querySelector('[role="dialog"]');
    return { fixture, el, continuar, ventana };
  }

  it('no navega: abre la ventana con el formulario y el enlace para solicitar el alta', () => {
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl');
    const { continuar, ventana } = montar();
    expect(ventana()).toBeNull();
    continuar();
    expect(ventana()).not.toBeNull();
    expect(ventana()!.querySelector('#email')).not.toBeNull();
    expect(ventana()!.querySelector('a.alta-btn')?.getAttribute('href')).toBe('/alta-cliente');
    expect(navegar).not.toHaveBeenCalled();
  });

  it('se cierra con la X, pulsando fuera y con Escape', () => {
    const { fixture, el, continuar, ventana } = montar();
    continuar();
    el.querySelector<HTMLButtonElement>('.cerrar')!.click();
    fixture.detectChanges();
    expect(ventana()).toBeNull();

    continuar();
    // Un clic dentro de la ventana no la cierra; en el fondo, sí.
    ventana()!.querySelector<HTMLElement>('h1')!.click();
    fixture.detectChanges();
    expect(ventana()).not.toBeNull();
    el.querySelector<HTMLElement>('.fondo')!.click();
    fixture.detectChanges();
    expect(ventana()).toBeNull();

    continuar();
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    fixture.detectChanges();
    expect(ventana()).toBeNull();
  });

  it('al entrar lleva a confirmar la compra y el carrito sigue intacto', async () => {
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    const { fixture, continuar, ventana } = montar();
    continuar();
    const escribir = (id: string, valor: string) => {
      const input = ventana()!.querySelector<HTMLInputElement>(`#${id}`)!;
      input.value = valor;
      input.dispatchEvent(new Event('input'));
    };
    escribir('email', 'cliente@ejemplo.test');
    escribir('password', MOCK_PASSWORD);
    ventana()!.querySelector('form')!.dispatchEvent(new Event('submit'));
    await fixture.whenStable();
    fixture.detectChanges();
    expect(navegar).toHaveBeenCalledWith('/marketplace/confirmar');
    expect(TestBed.inject(CarritoService).lineas()).toHaveLength(1);
  });
});
