import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { cambiosDeVehiculo, centimos } from './flota.api';
import { FlotaPage, formularioDe } from './flota.page';
import { urgencia } from './flota.textos';
import { MiVehiculoPage } from './mi-vehiculo.page';
import { mover } from './rutas-fijas.panel';
import { cambiosDeServicio, peticionServicio } from './servicios.api';

/** QA · Flota y Mi vehículo (PI-24 a PI-26, RF-36, RF-137, RN-01). Datos ficticios. */
describe('FlotaPage y MiVehiculoPage (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([
          { path: 'flota', component: FlotaPage },
          { path: 'mi-vehiculo', component: MiVehiculoPage },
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

  async function pestana(el: HTMLElement, nombre: string) {
    [...el.querySelectorAll<HTMLButtonElement>('.tab-btn')].find((b) => b.textContent?.trim() === nombre)!.click();
    await estable();
  }

  it('lista las nueve furgonetas de alta con quién las lleva y las fechas que vencen', async () => {
    const el = await abrir('/flota', 'ernesto.cazzo@amason.es');
    expect([...el.querySelectorAll('.tab-btn')].map((b) => b.textContent?.trim())).toEqual(['Vehículos', 'Bases', 'Rutas fijas', 'Servicios', 'Mantenimiento', 'Asignaciones', 'Talleres']);
    expect(el.querySelectorAll('tbody tr').length).toBe(9);
    const fila = [...el.querySelectorAll('tbody tr')].find((r) => r.textContent?.includes('1001DMO'))!;
    expect(fila.textContent).toContain('Sergio Pardo Lozano');
    expect(el.querySelector('.vence.vencida')).not.toBeNull();
  });

  it('da de alta un vehículo con la capacidad por defecto (PI-25)', async () => {
    const el = await abrir('/flota', 'ernesto.cazzo@amason.es');
    boton(el, 'Nuevo vehículo').click();
    await estable();
    escribir(el, 'fv-matricula', '9999 xyz');
    boton(el, 'Dar de alta').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('9999 XYZ');
    const fila = [...el.querySelectorAll('tbody tr')].find((r) => r.textContent?.includes('9999XYZ'))!;
    expect(fila.textContent).toContain('500 kg');
  });

  it('rechaza una matrícula repetida', async () => {
    const el = await abrir('/flota', 'ernesto.cazzo@amason.es');
    boton(el, 'Nuevo vehículo').click();
    await estable();
    escribir(el, 'fv-matricula', '1001-DMO');
    boton(el, 'Dar de alta').click();
    await estable();
    expect(el.querySelector('.error')?.textContent).toContain('ya existe un vehículo con esa matrícula');
  });

  it('no deja dar de baja un vehículo que sigue asignado', async () => {
    const el = await abrir('/flota', 'ernesto.cazzo@amason.es');
    el.querySelector<HTMLButtonElement>('[aria-label="Ficha de 1001DMO"]')!.click();
    await estable();
    escribir(el, 'fv-motivo', 'Vendida');
    await estable();
    boton(el, 'Dar de baja').click();
    await estable();
    expect(el.querySelector('.error')?.textContent).toContain('asignaciones sin terminar');
  });

  it('registra una entrada en el taller y la salida devuelve el vehículo a disponible (RF-137)', async () => {
    const el = await abrir('/flota?pestana=mantenimiento', 'ernesto.cazzo@amason.es');
    boton(el, 'Registrar una entrada').click();
    await estable();
    escribir(el, 'fm-vehiculo', '6', 'change');
    escribir(el, 'fm-tipo', 'averia', 'change');
    await estable();
    el.querySelector<HTMLButtonElement>('form[aria-label="Registrar una entrada en el taller"] button[type="submit"]')!.click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('1006DMO está ahora en el taller');
    el.querySelector<HTMLButtonElement>('[aria-label="Registrar la salida de 1006DMO"]')!.click();
    await estable();
    escribir(el, 'fs-coste', '120,40');
    boton(el, 'Sale del taller').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('1006DMO sale del taller');
    const backend = TestBed.inject(MockBackend);
    expect(backend.flota['vehiculos'].find((v) => v.id === '6')!.situacion).toBe('disponible');
  });

  it('asigna una furgoneta a un repartidor y avisa si está ausente (RF-36)', async () => {
    const el = await abrir('/flota?pestana=asignaciones', 'ernesto.cazzo@amason.es');
    boton(el, 'Asignar un vehículo').click();
    await estable();
    escribir(el, 'fa-vehiculo', '5', 'change');
    escribir(el, 'fa-repartidor', '6', 'change');
    await estable();
    expect(el.querySelector('.aviso-ausente')).not.toBeNull();
    el.querySelector<HTMLButtonElement>('form button[type="submit"]')!.click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('1005DMO asignada a Andrea Ruiz Campos');
    expect(el.querySelector('.notice')?.textContent).toContain('ausencia aprobada');
  });

  it('no asigna un vehículo que está en el taller (no sale en la lista)', async () => {
    const el = await abrir('/flota?pestana=asignaciones', 'ernesto.cazzo@amason.es');
    boton(el, 'Asignar un vehículo').click();
    await estable();
    const opciones = [...el.querySelectorAll('#fa-vehiculo option')].map((o) => o.textContent);
    expect(opciones.some((o) => o?.includes('1004DMO'))).toBe(false);
  });

  it('el repartidor ve su furgoneta en «Mi vehículo»', async () => {
    const el = await abrir('/mi-vehiculo', 'sergio.pardo@amason.es');
    expect(el.querySelector('.matricula')?.textContent).toContain('1001DMO');
    expect(el.textContent).toContain('En curso');
  });

  it('el repartidor no puede ver la flota', async () => {
    const el = await abrir('/flota', 'sergio.pardo@amason.es');
    expect(el.querySelector('.error')?.textContent).toContain('flota.vehiculos_ver');
  });

  it('ayudas: cambios, céntimos y urgencia', () => {
    const hoy = new Date(2026, 11, 16);
    expect(urgencia('2026-12-15', 15, hoy)).toBe('vencida');
    expect(urgencia('2026-12-21', 15, hoy)).toBe('en 5 días');
    expect(urgencia('2027-03-01', 15, hoy)).toBeNull();
    expect(centimos('180,50')).toBe(18050);
    const v = { id: '1', matricula: '1001DMO', carga_max_kg: 500, caracteristicas: [], tipo: 'furgoneta', base: 'MLG', situacion: 'disponible', kilometros: 10, estado: 'alta', fecha_alta: '2024-01-01' } as const;
    const f = formularioDe({ ...v, caracteristicas: [] });
    expect(cambiosDeVehiculo({ ...v, caracteristicas: [] }, f)).toEqual({});
    expect(cambiosDeVehiculo({ ...v, caracteristicas: [] }, { ...f, matricula: '1001 dmo', caracteristicas: ['rampa'] })).toEqual({ caracteristicas: ['rampa'] });
    // Hoja del cliente (21 dic): tipo y base del vehículo; la base se compara en mayúsculas.
    expect(cambiosDeVehiculo({ ...v, caracteristicas: [] }, { ...f, tipo: 'monovolumen', base: 'mlg' })).toEqual({ tipo: 'monovolumen' });
    expect(cambiosDeVehiculo({ ...v, caracteristicas: [] }, { ...f, base: 'sev' })).toEqual({ base: 'sev' });
  });

  // ---- Bloque 2 de la hoja del cliente (21 dic 2026): bases, rutas fijas y servicios ----

  it('la pestaña «Bases» da de alta una base, rechaza el código repetido y no deja dar de baja MLG', async () => {
    const el = await abrir('/flota', 'ernesto.cazzo@amason.es');
    await pestana(el, 'Bases');
    expect(el.querySelector('app-flota-bases h2')?.textContent).toContain('1 base');
    boton(el, 'Nueva base').click();
    await estable();
    escribir(el, 'fb-codigo', 'sev');
    escribir(el, 'fb-nombre', 'Sevilla');
    boton(el, 'Dar de alta').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('Base SEV dada de alta');
    expect([...el.querySelectorAll('app-flota-bases tbody tr')].map((r) => r.querySelector('td')?.textContent?.trim())).toEqual(['MLG', 'SEV']);
    boton(el, 'Nueva base').click();
    await estable();
    escribir(el, 'fb-codigo', 'SEV');
    escribir(el, 'fb-nombre', 'Otra');
    boton(el, 'Dar de alta').click();
    await estable();
    expect(el.querySelector('.error')?.textContent).toContain('ya existe una base con el código SEV');
  });

  it('las rutas fijas se reordenan y los servicios solo mandan lo que cambia', () => {
    expect(mover(['a', 'b', 'c'], 2, -1)).toEqual(['a', 'c', 'b']);
    expect(mover(['a', 'b'], 0, -1)).toEqual(['a', 'b']);
    expect(peticionServicio({ punto_id: '3', codigo: '', fecha: '2026-12-21', tipo: 'entrega', vehiculo_id: '1', ruta_fija_id: '', observaciones: ' ' }))
      .toEqual({ punto_id: '3', codigo: null, fecha: '2026-12-21', tipo: 'entrega', vehiculo_id: '1', ruta_fija_id: null, observaciones: null });
    const antes = {
      punto_id: '3', punto_codigo: 'PUN-000003', punto_nombre: 'Kiosco', codigo: 2, fecha: '2026-12-21', tipo: 'entrega' as const,
      vehiculo_id: '1', matricula: '1234BCD', tipo_vehiculo: 'furgoneta' as const, ruta_fija_id: '5',
    };
    expect(cambiosDeServicio(antes, { punto_id: '3', codigo: '2', fecha: '2026-12-21', tipo: 'recogida', vehiculo_id: '1', ruta_fija_id: '', observaciones: '' }))
      .toEqual({ tipo: 'recogida', ruta_fija_id: null });
  });
});
