import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { CarritoService } from './carrito.service';
import { ConfirmarPage, PAUSA_PAGO_MS } from './confirmar.page';
import { MarketplaceApi } from './marketplace.api';

/** Confirmar la compra: dirección guardada o nueva y pago simulado (RF-142, PI-112). */
describe('ConfirmarPage · dirección y pago simulado', () => {
  beforeEach(async () => {
    localStorage.removeItem('amason.carrito');
    TestBed.configureTestingModule({
      imports: [ConfirmarPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'cliente@ejemplo.test', password: MOCK_PASSWORD }));
    TestBed.inject(CarritoService).anadir({
      id: '1', codigo: 'ART-1', nombre: 'Auriculares', descripcion: null, precio_venta: { centimos: 1000, moneda: 'EUR' },
      porcentaje_impuesto: 21, disponible: true, existencias: 25, origen_stock: 'almacen_propio',
    });
  });

  async function montar() {
    const fixture = TestBed.createComponent(ConfirmarPage);
    fixture.detectChanges();
    await fixture.whenStable();
    fixture.detectChanges();
    return { fixture, el: fixture.nativeElement as HTMLElement };
  }

  it('ofrece la dirección guardada y permite escribir una nueva, que queda guardada tras pagar', async () => {
    const { fixture, el } = await montar();
    const opciones = [...el.querySelectorAll<HTMLInputElement>('input[name="direccion"]')];
    expect(opciones.length).toBe(2);
    expect(opciones[0].checked).toBe(true);
    expect(el.textContent).toContain('Predeterminada');

    opciones[1].click();
    fixture.detectChanges();
    const campos = [...el.querySelectorAll<HTMLInputElement>('.grid-direccion input[type="text"]')];
    const valores = ['Calle Nueva 5', '', '41001', 'Sevilla', 'Sevilla'];
    campos.forEach((c, i) => { c.value = valores[i]; c.dispatchEvent(new Event('input')); });
    el.querySelector<HTMLInputElement>('input[name="metodo"][value="bizum"]')!.click();
    fixture.detectChanges();

    el.querySelector<HTMLButtonElement>('.acciones button.primary')!.click();
    fixture.detectChanges();
    expect(el.textContent).toContain('Procesando el pago simulado');
    await new Promise((r) => setTimeout(r, PAUSA_PAGO_MS + 50));
    await fixture.whenStable();
    fixture.detectChanges();

    expect(el.textContent).toContain('¡Compra confirmada!');
    expect(el.textContent).toContain('Calle Nueva 5');
    expect(el.textContent).toContain('Bizum (simulado)');
    const lista = await firstValueFrom(TestBed.inject(MarketplaceApi).misDirecciones());
    expect(lista.map((d) => d.direccion.linea1)).toContain('Calle Nueva 5');
  });

  it('avisa si falta un dato de la dirección nueva y no compra', async () => {
    const { fixture, el } = await montar();
    [...el.querySelectorAll<HTMLInputElement>('input[name="direccion"]')].at(-1)!.click();
    fixture.detectChanges();
    el.querySelector<HTMLButtonElement>('.acciones button.primary')!.click();
    fixture.detectChanges();
    expect(el.querySelector('[role="alert"]')?.textContent).toContain('Completa la calle');
  });
});
