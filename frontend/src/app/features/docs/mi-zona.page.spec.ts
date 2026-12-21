import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { MarketplaceApi } from '../marketplace/marketplace.api';
import { DocsApi } from './docs.api';
import { MiZonaPage } from './mi-zona.page';

/** QA · «Mis documentos» del cliente: sube a su parte pública y cambia lo suyo durante 30 minutos (RF-150, RN-28). */
describe('MiZonaPage (QA)', () => {
  beforeEach(async () => {
    TestBed.configureTestingModule({
      imports: [MiZonaPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function estable(fixture: { detectChanges(): void; whenStable(): Promise<unknown> }) {
    fixture.detectChanges();
    await fixture.whenStable();
    fixture.detectChanges();
  }

  it('el cliente ve solo lo que ha subido y el plazo que le queda para cambiarlo', async () => {
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'cliente@ejemplo.test', password: MOCK_PASSWORD }));
    const fixture = TestBed.createComponent(MiZonaPage);
    await estable(fixture);
    const el = fixture.nativeElement as HTMLElement;
    expect(el.textContent).toContain('Todavía no has subido nada');

    await firstValueFrom(TestBed.inject(DocsApi).subirAMiZona(new File(['x'], 'Factura.pdf', { type: 'application/pdf' }), 'Factura.pdf'));
    (fixture.componentInstance as unknown as { cargar(): void }).cargar();
    await estable(fixture);
    expect([...el.querySelectorAll('.archivos .nombre')].map((n) => n.textContent)).toEqual(['Factura.pdf']);
    expect(el.querySelector('.plazo.abierto')?.textContent).toContain('30 min');
    // Ver, descargar, cambiar el nombre, sustituir y borrar.
    expect(el.querySelectorAll('.archivos .botones .icon-btn').length).toBe(5);
  });

  it('el cliente ve lo que ha subido dentro de la aplicación, sin poder editarlo ahí (PI-92)', async () => {
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'cliente@ejemplo.test', password: MOCK_PASSWORD }));
    await firstValueFrom(TestBed.inject(DocsApi).subirAMiZona(new File(['Hola, amaSón'], 'nota.txt', { type: 'text/plain' }), 'nota.txt'));
    const fixture = TestBed.createComponent(MiZonaPage);
    await estable(fixture);
    const el = fixture.nativeElement as HTMLElement;
    (el.querySelector('.archivos .botones .icon-btn[title="Ver"]') as HTMLButtonElement).click();
    await estable(fixture);
    await new Promise((r) => setTimeout(r, 20));
    await estable(fixture);
    const visor = el.querySelector('app-docs-visor') as HTMLElement;
    expect(visor.querySelector('h2')?.textContent).toBe('nota.txt');
    expect(visor.querySelector('.v-pre')?.textContent).toBe('Hola, amaSón');
    expect([...visor.querySelectorAll('button')].some((b) => b.textContent?.includes('Editar'))).toBe(false);
    (visor.querySelector('button[aria-label="Cerrar"]') as HTMLButtonElement).click();
    await estable(fixture);
    expect(el.querySelector('app-docs-visor')).toBeNull();
  });

  it('al comprar aparece la carpeta «Facturas» con la factura, que se ve y se descarga pero no se cambia (RF-150)', async () => {
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'cliente@ejemplo.test', password: MOCK_PASSWORD }));
    const fixture = TestBed.createComponent(MiZonaPage);
    await estable(fixture);
    const el = fixture.nativeElement as HTMLElement;
    expect(el.textContent).toContain('Cuando hagas tu primera compra');

    const compra = await firstValueFrom(TestBed.inject(MarketplaceApi).comprar({ lineas: [{ articulo_id: '1', cantidad: 1 }], direccion_entrega_id: null }));
    (fixture.componentInstance as unknown as { cargar(): void }).cargar();
    await estable(fixture);
    const facturas = el.querySelector('section[aria-label="Tus facturas"]') as HTMLElement;
    const nombres = [...facturas.querySelectorAll('.nombre')].map((n) => n.textContent);
    expect(nombres).toEqual([`factura-${compra.factura_codigo ?? compra.pedido_codigo}.pdf`]);
    // Solo ver y descargar.
    expect(facturas.querySelectorAll('.botones .icon-btn').length).toBe(2);
    // No sale con lo que ha subido él, y no se puede borrar.
    expect(el.textContent).toContain('Todavía no has subido nada');
    const id = (await firstValueFrom(TestBed.inject(DocsApi).miZona())).facturas[0].id;
    await expect(firstValueFrom(TestBed.inject(DocsApi).borrarDeMiZona(id))).rejects.toBeTruthy();
  });

  it('el personal de amaSón no tiene «Mis documentos»: no tiene ficha de cliente', async () => {
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'irene.vidal@amason.es', password: MOCK_PASSWORD }));
    const fixture = TestBed.createComponent(MiZonaPage);
    await estable(fixture);
    expect((fixture.nativeElement as HTMLElement).querySelector('.error')?.textContent).toContain('ficha de cliente');
  });
});
