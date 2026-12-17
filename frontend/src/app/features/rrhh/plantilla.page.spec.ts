import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MiFichaPage } from './mi-ficha.page';
import { PlantillaPage, editorDe, filasCalendario, turnosDe } from './plantilla.page';
import { resumenHorario } from './rrhh.textos';

/** QA · Plantilla y Mi ficha (RF-04, RF-118, PI-101). [PROVISIONAL · PI-112] Datos ficticios. */
describe('PlantillaPage y MiFichaPage (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([
          { path: 'plantilla', component: PlantillaPage },
          { path: 'mi-ficha', component: MiFichaPage },
        ]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function abrir(url: string, email: string) {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl(url);
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    harness.detectChanges();
    await harness.fixture.whenStable();
    await new Promise((r) => setTimeout(r, 0));
    harness.detectChanges();
  }

  function boton(el: HTMLElement, texto: string): HTMLButtonElement {
    const b = [...el.querySelectorAll('button')].find((x) => x.textContent?.trim().startsWith(texto));
    if (!b) throw new Error(`No hay botón «${texto}»`);
    return b as HTMLButtonElement;
  }

  function escribir(el: HTMLElement, id: string, valor: string, evento = 'input') {
    const input = el.querySelector<HTMLInputElement | HTMLSelectElement>(`#${id}`)!;
    input.value = valor;
    input.dispatchEvent(new Event(evento));
  }

  it('administración ve las cuatro pestañas y la plantilla de alta', async () => {
    const el = await abrir('/plantilla', 'ernesto.cazzo@amason.es');
    const pestanas = [...el.querySelectorAll('.tab-btn')].map((b) => b.textContent?.trim());
    expect(pestanas).toEqual(['Empleados', 'Horarios', 'Ausencias', 'Calendario']);
    expect(el.querySelectorAll('tbody tr').length).toBe(13);
    expect(el.querySelector('tbody')?.textContent).toContain('EMP-000003');
  });

  it('abre una ficha con sus documentos y la da de baja con motivo', async () => {
    const el = await abrir('/plantilla', 'ernesto.cazzo@amason.es');
    el.querySelector<HTMLButtonElement>('[aria-label="Ficha de Sergio Pardo Lozano"]')!.click();
    await estable();
    expect(el.querySelector('app-empleado-ficha')?.textContent).toContain('Nómina 2026-11 Sergio Pardo.txt');
    boton(el, 'Dar de baja').click();
    await estable();
    escribir(el, 'ef-motivo', 'Excedencia');
    boton(el, 'Confirmar la baja').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('queda de baja');
    expect(el.querySelector('app-empleado-ficha')?.textContent).toContain('Excedencia');
  });

  it('un alta sin permiso de conducir para un repartidor marca ese campo', async () => {
    const el = await abrir('/plantilla', 'ernesto.cazzo@amason.es');
    boton(el, 'Nueva ficha').click();
    await estable();
    for (const [id, v] of [['ef-nombre', 'Paula'], ['ef-apellidos', 'Prueba'], ['ef-doc', '12345678Z'], ['ef-email', 'paula@amason.es'],
      ['ef-tel', '600111222'], ['ef-l1', 'Calle Demo 1'], ['ef-cp', '41001'], ['ef-loc', 'Sevilla'], ['ef-prov', 'Sevilla']]) escribir(el, id, v);
    const rep = el.querySelector<HTMLInputElement>('#ef-rep')!;
    rep.checked = true;
    rep.dispatchEvent(new Event('change'));
    boton(el, 'Crear la ficha').click();
    await estable();
    expect(el.querySelector('.error')?.textContent).toContain('Permiso de conducir');
    escribir(el, 'ef-permiso', 'B');
    boton(el, 'Crear la ficha').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('EMP-000015');
  });

  it('aprueba una solicitud pendiente', async () => {
    const el = await abrir('/plantilla?pestana=ausencias', 'ernesto.cazzo@amason.es');
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    el.querySelector<HTMLButtonElement>('[aria-label="Aprobar la solicitud de Javier"]')!.click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('Aprobada');
    expect(el.querySelectorAll('tbody tr').length).toBe(1);
  });

  it('el jefe de almacén solo ve horarios y calendario, y cambia un horario de su departamento', async () => {
    const el = await abrir('/plantilla', 'lucia.moreno@amason.es');
    expect([...el.querySelectorAll('.tab-btn')].map((b) => b.textContent?.trim())).toEqual(['Horarios', 'Calendario']);
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    el.querySelector<HTMLButtonElement>('[aria-label="Cambiar el horario de Rosa"]')!.click();
    await estable();
    boton(el, 'Guardar el horario').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('Horario de Rosa Delgado Peña guardado');
  });

  it('el repartidor ve «Mi ficha» y pide vacaciones', async () => {
    const el = await abrir('/mi-ficha', 'sergio.pardo@amason.es');
    expect(el.querySelector('header')?.textContent).toContain('EMP-000003');
    const antes = el.querySelectorAll('tbody tr').length;
    const desde = new Date(Date.now() + 60 * 86_400_000).toISOString().slice(0, 10);
    escribir(el, 'mf-desde', desde, 'change');
    boton(el, 'Enviar la solicitud').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('Solicitud enviada');
    expect(el.querySelectorAll('tbody tr').length).toBe(antes + 1);
  });

  it('convierte turnos al editor y al resumen', () => {
    const turnos = [1, 2, 3, 4, 5].map((d) => ({ dia_semana: d, hora_inicio: '08:00', hora_fin: '15:00' }));
    expect(resumenHorario(turnos)).toBe('L–V 08:00–15:00');
    expect(turnosDe(editorDe(turnos))).toEqual(turnos);
    const filas = filasCalendario([{ empleado_id: '1', codigo: 'E1', nombre: 'Ana', apellidos: 'Demo', departamento: 'LOG', desde: '2026-12-30', hasta: '2027-01-02', tipo: 'vacaciones', dias_laborables: 3 }], '2026-12');
    expect(filas[0].dias.filter(Boolean).length).toBe(2);
  });
});
