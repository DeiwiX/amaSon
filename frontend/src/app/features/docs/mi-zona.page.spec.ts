import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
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
    expect([...el.querySelectorAll('.archivos strong')].map((n) => n.textContent)).toEqual(['Factura.pdf']);
    expect(el.querySelector('.plazo.abierto')?.textContent).toContain('30 min');
    // Descargar, cambiar el nombre, sustituir y borrar.
    expect(el.querySelectorAll('.archivos .botones .icon-btn').length).toBe(4);
  });

  it('el personal de amaSón no tiene «Mis documentos»: no tiene ficha de cliente', async () => {
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'irene.vidal@amason.es', password: MOCK_PASSWORD }));
    const fixture = TestBed.createComponent(MiZonaPage);
    await estable(fixture);
    expect((fixture.nativeElement as HTMLElement).querySelector('.error')?.textContent).toContain('ficha de cliente');
  });
});
