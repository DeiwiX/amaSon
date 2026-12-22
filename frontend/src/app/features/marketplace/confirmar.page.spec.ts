import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom, of } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { CarritoService } from './carrito.service';
import { ConfirmarPage, ESPERA_PAGO_MS, PAUSA_PAGO_MS } from './confirmar.page';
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

  it('con Redsys abre su página en otra ventana y termina cuando el servidor confirma el pago (PI-59)', async () => {
    const api = TestBed.inject(MarketplaceApi);
    const compra = { pedido_codigo: 'PED-1', orden_codigo: 'ENV-1', factura_codigo: null, total: { centimos: 1210, moneda: 'EUR' } };
    vi.spyOn(api, 'pasarela').mockReturnValue(of({ redsys: true }));
    vi.spyOn(api, 'iniciarPago').mockReturnValue(of({ referencia: '1234ABCDEFGH', url: '/pasarela-de-prueba' }));
    const estado = vi.spyOn(api, 'estadoPago')
      .mockReturnValueOnce(of({ estado: 'denegado' as const, motivo: null, compra: null }))
      .mockReturnValue(of({ estado: 'pagado' as const, motivo: null, compra }));
    const comprar = vi.spyOn(api, 'comprar');
    const ventana = { location: { href: '' }, close: vi.fn() };
    vi.spyOn(window, 'open').mockReturnValue(ventana as unknown as Window);
    const { fixture, el } = await montar();
    vi.useFakeTimers();
    try {
      const pagar = () => {
        el.querySelector<HTMLButtonElement>('.acciones button.primary')!.click();
        fixture.detectChanges();
        expect(ventana.location.href).toBe('/pasarela-de-prueba');
        expect(el.textContent).toContain('Termina el pago en la ventana de Redsys');
        vi.advanceTimersByTime(ESPERA_PAGO_MS);
        fixture.detectChanges();
      };
      pagar();
      expect(el.querySelector('[role="alert"]')?.textContent).toContain('no se ha aceptado');
      expect(TestBed.inject(CarritoService).lineas().length).toBe(1);
      pagar();
      expect(el.textContent).toContain('PED-1');
      expect(TestBed.inject(CarritoService).lineas().length).toBe(0);
      expect(estado).toHaveBeenCalledTimes(2);
      expect(comprar).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
      vi.restoreAllMocks();
    }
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
