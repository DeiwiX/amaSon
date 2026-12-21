import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { RutasPage } from './rutas.page';

/** «Rutas» (ADR-0023, RN-25). Datos ficticios. */
describe('RutasPage', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([{ path: 'rutas', component: RutasPage }]),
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
    await harness.navigateByUrl('/rutas');
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    harness.detectChanges();
    await harness.fixture.whenStable();
    await new Promise((r) => setTimeout(r, 0));
    harness.detectChanges();
  }

  const boton = (el: HTMLElement, texto: string) =>
    ([...el.querySelectorAll('main button')] as HTMLButtonElement[]).find((b) => b.textContent?.trim() === texto);

  it('quien ve las rutas ve las del día con su repartidor y sus paradas, sin poder cambiarlas', async () => {
    const el = await abrir(['reparto.rutas_ver']);
    expect(el.querySelector('h1')?.textContent).toContain('Rutas');
    expect(el.textContent).toContain('En curso');
    expect(el.textContent).toContain('0 / 4');
    expect(boton(el, 'Planificar el día')).toBeUndefined();
    expect(boton(el, 'Cerrar')).toBeUndefined();
    boton(el, 'Ver paradas')!.click();
    await estable();
    expect(el.querySelectorAll('tbody tr').length).toBe(4);
    expect(el.textContent).toContain('AMS-2038');
  });

  it('quien las modifica cierra la ruta en curso', async () => {
    const el = await abrir(['reparto.rutas_ver', 'reparto.rutas_modificar']);
    boton(el, 'Cerrar')!.click();
    await estable();
    expect(el.textContent).toContain('Finalizada');
    expect(el.textContent).toContain('Ruta actualizada');
  });

  it('quien las crea planifica otro día y ve el resultado', async () => {
    const el = await abrir(['reparto.rutas_ver', 'reparto.rutas_crear']);
    expect(boton(el, 'Planificar el día')!.disabled).toBe(true);
    const fecha = el.querySelector('input[name="fecha"]') as HTMLInputElement;
    fecha.value = '2030-01-15';
    fecha.dispatchEvent(new Event('change'));
    await estable();
    boton(el, 'Planificar el día')!.click();
    await estable();
    expect(el.textContent).toContain('Día planificado');
  });

  it('quien las modifica añade varios envíos a la ruta y reordena las paradas', async () => {
    const el = await abrir(['reparto.rutas_ver', 'reparto.rutas_modificar']);
    boton(el, 'Añadir envíos')!.click();
    await estable();
    const casillas = [...el.querySelectorAll('ul.libres input[type="checkbox"]')] as HTMLInputElement[];
    expect(casillas.length).toBe(2);
    for (const c of casillas) { c.checked = true; c.dispatchEvent(new Event('change')); }
    await estable();
    boton(el, 'Añadir los marcados (2)')!.click();
    await estable();
    expect(el.textContent).toContain('0 / 6');
    expect(el.textContent).toContain('ENV-2026-000902');
    const filas = () => [...el.querySelectorAll('tbody tr')].map((f) => f.textContent ?? '');
    expect(filas()[0]).toContain('AMS-2038');
    (el.querySelector('button[aria-label="Bajar 1"]') as HTMLButtonElement).click();
    await estable();
    expect(filas()[0]).toContain('AMS-2017');
    expect(filas()[1]).toContain('AMS-2038');
  });
});
