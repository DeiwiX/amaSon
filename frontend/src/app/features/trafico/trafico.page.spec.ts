import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TraficoPage } from './trafico.page';

/** QA · «Tráfico» (PI-34, ADR-0023, §8.1 P-07; QA-41). Datos ficticios. */
describe('TraficoPage (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([{ path: 'trafico', component: TraficoPage }]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function abrir(permisos: string[]) {
    const mock = TestBed.inject(MockBackend);
    // Sin roles, para que la matriz de los módulos simulados no añada permisos.
    mock.ident.permissionsOf = () => permisos;
    mock.ident.rolesOf = () => [];
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD }));
    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl('/trafico');
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    harness.detectChanges();
    await harness.fixture.whenStable();
    await new Promise((r) => setTimeout(r, 0));
    harness.detectChanges();
  }

  const botones = (el: HTMLElement) => [...el.querySelectorAll('button')].map((b) => b.textContent?.trim() ?? '');

  it('quien ve las rutas ve el estado del simulador, sin poder cambiarlo', async () => {
    const el = await abrir(['reparto.rutas_ver']);
    expect(el.querySelector('h1')?.textContent).toContain('Tráfico');
    expect(el.textContent).toContain('Apagado');
    expect(el.textContent).toContain('Solo el superadministrador');
    expect(botones(el)).not.toContain('Encender el simulador');
  });

  it('quien gestiona los parámetros lo enciende y cambia su velocidad', async () => {
    const el = await abrir(['reparto.rutas_ver', 'ident.parametros_gestionar']);
    const encender = [...el.querySelectorAll('button')].find((b) => b.textContent?.includes('Encender el simulador'));
    expect(encender).toBeTruthy();
    encender!.click();
    await estable();
    expect(el.textContent).toContain('Encendido');
    expect(botones(el)).toContain('Apagar el simulador');
    const velocidad = el.querySelector('input[name="velocidad"]') as HTMLInputElement;
    velocidad.value = '60';
    velocidad.dispatchEvent(new Event('input'));
    await estable();
    [...el.querySelectorAll('button')].find((b) => b.textContent?.includes('Cambiar la velocidad'))!.click();
    await estable();
    expect(el.textContent).toContain('x60');
  });
});
