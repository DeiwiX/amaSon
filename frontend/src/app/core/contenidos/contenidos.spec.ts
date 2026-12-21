import { provideHttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ApplicationInitStatus } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { of } from 'rxjs';
import { TraficoPage } from '../../features/trafico/trafico.page';
import { TEXTOS_TRAFICO } from '../../features/trafico/trafico.textos';
import { Viewport } from '../../shared/viewport';
import { API_CONFIG } from '../api/api-config';
import { provideApi } from '../api/provide-api';
import { ServidorConectado } from '../api/servidor-conectado';
import { AuthService } from '../auth/auth.service';
import { SesionViva } from '../auth/sesion-viva';
import { ContenidosService, conContenidos, reiniciarContenidos } from './contenidos';

const URL = '/api/v1/contenidos';
const CACHE = 'amason.contenidos';
const respuesta = (textos: Record<string, string>) => ({ idioma: 'es', textos, imagenes: {} });

describe('Contenidos (QA-64, RF-139, RN-27)', () => {
  let ctrl: HttpTestingController;
  let servicio: ContenidosService;

  beforeEach(() => {
    reiniciarContenidos();
    localStorage.removeItem(CACHE);
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(),
        provideHttpClientTesting(),
        { provide: API_CONFIG, useValue: { baseUrl: '/api/v1' } },
      ],
    });
  });

  function iniciar(): Promise<void> {
    ctrl = TestBed.inject(HttpTestingController);
    servicio = TestBed.inject(ContenidosService);
    return servicio.cargar();
  }

  afterEach(() => {
    reiniciarContenidos();
    localStorage.removeItem(CACHE);
    vi.useRealTimers();
    ctrl?.verify();
  });

  it('conserva las claves, las entradas de respaldo y los accesos ordinarios', async () => {
    const simbolo = Symbol('interno');
    const respaldo = { 'compras.titulo': 'Compras', normal: 'Normal', [simbolo]: 'Interno' };
    const textos = conContenidos(respaldo);
    expect(textos['compras.titulo']).toBe('Compras');
    expect(Object.keys(textos)).toEqual(Object.keys(respaldo));
    expect(Object.entries(textos)).toEqual(Object.entries(respaldo));

    const carga = iniciar();
    ctrl.expectOne({ method: 'GET', url: URL }).flush(respuesta({
      'compras.titulo': 'Pedidos a proveedores',
      'compras.otra': 'Solo en el servidor',
      normal: 'Otro',
    }));
    await carga;

    expect(textos['compras.titulo']).toBe('Pedidos a proveedores');
    expect(textos.normal).toBe('Normal');
    expect(textos[simbolo]).toBe('Interno');
    expect('compras.titulo' in textos).toBe(true);
    expect('compras.otra' in textos).toBe(false);
    expect(Object.keys(textos)).toEqual(Object.keys(respaldo));
    expect(Object.entries(textos)).toEqual([['compras.titulo', 'Pedidos a proveedores'], ['normal', 'Normal']]);
  });

  it('pide los textos una vez sin filtros y guarda la respuesta', async () => {
    const carga = iniciar();
    const datos = respuesta({ 'compras.titulo': '' });
    expect(servicio.cargar()).toBe(carga);
    ctrl.expectOne({ method: 'GET', url: URL }).flush(datos);
    await carga;

    expect(conContenidos({ 'compras.titulo': 'Compras' })['compras.titulo']).toBe('');
    expect(localStorage.getItem(CACHE)).toBe(JSON.stringify(datos));
    await servicio.cargar();
    ctrl.expectNone(URL);
  });

  it('agrupa las claves ausentes por pantalla y las avisa una sola vez en lotes de hasta 50', async () => {
    vi.useFakeTimers();
    const carga = iniciar();
    ctrl.expectOne(URL).flush(respuesta({ 'compras.titulo': 'Pedidos a proveedores' }));
    await carga;

    const claves = Array.from({ length: 51 }, (_, i) => `compras.ficha.campo_${i}`);
    const textos = conContenidos(Object.fromEntries(claves.map((clave) => [clave, 'Respaldo'])));
    const trafico = conContenidos({ 'trafico.titulo': 'Tráfico' });
    for (const clave of claves) expect(textos[clave]).toBe('Respaldo');
    expect(textos[claves[0]]).toBe('Respaldo');
    expect(trafico['trafico.titulo']).toBe('Tráfico');
    ctrl.expectNone(`${URL}/fallos`);
    vi.advanceTimersByTime(3_000);

    const avisos = ctrl.match({ method: 'POST', url: `${URL}/fallos` });
    expect(avisos.map((aviso) => aviso.request.body)).toEqual([
      { pantalla: 'compras.ficha', claves: claves.slice(0, 50), motivo: 'falta' },
      { pantalla: 'compras.ficha', claves: claves.slice(50), motivo: 'falta' },
      { pantalla: 'trafico', claves: ['trafico.titulo'], motivo: 'falta' },
    ]);
    avisos[0].flush(null, { status: 429, statusText: 'Too Many Requests' });
    avisos[1].error(new ProgressEvent('error'));
    avisos[2].flush(null, { status: 204, statusText: 'No Content' });
    expect(textos[claves[0]]).toBe('Respaldo');
    vi.advanceTimersByTime(3_000);
    ctrl.expectNone(`${URL}/fallos`);
  });

  it('usa el respaldo sin avisar si el simulado devuelve 404', async () => {
    vi.useFakeTimers();
    const carga = iniciar();
    ctrl.expectOne(URL).flush(null, { status: 404, statusText: 'Not Found' });
    await carga;

    expect(conContenidos({ 'compras.titulo': 'Compras' })['compras.titulo']).toBe('Compras');
    expect(localStorage.getItem(CACHE)).toBeNull();
    vi.advanceTimersByTime(3_000);
    ctrl.expectNone(`${URL}/fallos`);
  });

  it('lee la caché antes de la petición y la conserva si falla la red', async () => {
    vi.useFakeTimers();
    localStorage.setItem(CACHE, JSON.stringify(respuesta({ 'compras.titulo': 'Compras guardadas' })));
    const textos = conContenidos({ 'compras.titulo': 'Compras', 'compras.subtitulo': 'Pedidos' });
    const carga = iniciar();
    expect(textos['compras.titulo']).toBe('Compras guardadas');
    ctrl.expectOne(URL).error(new ProgressEvent('error'));
    await carga;

    expect(textos['compras.titulo']).toBe('Compras guardadas');
    expect(textos['compras.subtitulo']).toBe('Pedidos');
    vi.advanceTimersByTime(3_000);
    ctrl.expectNone(`${URL}/fallos`);
  });

  it('pide los textos tras el descubrimiento y arranca si tardan más de dos segundos', async () => {
    vi.useFakeTimers();
    const descubrir = vi.fn(async () => true);
    TestBed.configureTestingModule({
      providers: [
        provideRouter([]),
        provideApi(
          { production: false, apiBaseUrl: '/api/v1', aplicacion: true, mockBackend: null },
          { cargarContenidos: true },
        ),
        provideHttpClientTesting(),
        { provide: ServidorConectado, useValue: { descubrir } },
        { provide: AuthService, useValue: { restoreSession: () => of(undefined) } },
        { provide: SesionViva, useValue: {} },
      ],
    });
    const arranque = TestBed.inject(ApplicationInitStatus);
    ctrl = TestBed.inject(HttpTestingController);
    expect(descubrir).toHaveBeenCalledOnce();
    ctrl.expectNone(URL);
    await vi.advanceTimersByTimeAsync(0);
    const peticion = ctrl.expectOne({ method: 'GET', url: URL });
    expect(arranque.done).toBe(false);

    await vi.advanceTimersByTimeAsync(2_000);
    await arranque.donePromise;
    const textos = conContenidos({ 'compras.titulo': 'Compras' });
    expect(textos['compras.titulo']).toBe('Compras');
    peticion.flush(respuesta({ 'compras.titulo': 'Pedidos a proveedores' }));
    await TestBed.inject(ContenidosService).cargar();
    expect(textos['compras.titulo']).toBe('Pedidos a proveedores');
  });

  it('repinta el título de Tráfico cuando llega la respuesta', async () => {
    await TestBed.configureTestingModule({
      imports: [TraficoPage],
      providers: [
        provideRouter([]),
        { provide: AuthService, useValue: { hasPermission: () => false } },
        { provide: Viewport, useValue: { mobile: () => true } },
      ],
    }).compileComponents();
    const fixture = TestBed.createComponent(TraficoPage);
    fixture.detectChanges();
    const pantalla: HTMLElement = fixture.nativeElement;
    expect(pantalla.querySelector('h1')?.textContent?.trim()).toBe('Tráfico');

    const carga = iniciar();
    ctrl.expectOne('/api/v1/reparto/simulador').flush(null, { status: 503, statusText: 'Service Unavailable' });
    ctrl.expectOne(URL).flush(respuesta({ ...TEXTOS_TRAFICO, 'trafico.titulo': 'Tráfico en directo' }));
    await carga;
    await fixture.whenStable();
    expect(pantalla.querySelector('h1')?.textContent?.trim()).toBe('Tráfico en directo');
  });
});
