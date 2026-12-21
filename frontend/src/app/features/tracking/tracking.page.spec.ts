import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { ApplicationRef, Component, input } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { provideRouter } from '@angular/router';
import { firstValueFrom, of } from 'rxjs';
import { vi } from 'vitest';
import { provideApi } from '../../core/api/provide-api';
import { MockBackend } from '../../core/mock/mock-backend';
import { AuthService } from '../../core/auth/auth.service';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { LIMITE_SEGUIMIENTO, MockEnvios } from '../../core/mock/mock-envios';
import { EnviosApi } from '../logistica/envios.api';
import { LiveMap } from './live-map';
import { Tracking, TrackingApi, aTracking } from './tracking.api';
import { TrackingPage } from './tracking.page';

/**
 * Espera a que la aplicación termine lo que tiene en marcha (peticiones al simulado incluidas). Antes
 * se esperaban 20 ms fijos: con el equipo cargado o el simulado lento, la respuesta podía no haber
 * llegado todavía y la prueba fallaba de vez en cuando.
 */
const settle = () => TestBed.inject(ApplicationRef).whenStable();

/** Comprueba los datos que la página pasa al mapa sin inicializar Leaflet ni cargar teselas. */
@Component({ selector: 'app-live-map', template: '' })
class MapaDePrueba {
  readonly vehicle = input<Tracking['live']['vehicle']>(null);
  readonly destination = input<Tracking['live']['destination']>(null);
  readonly path = input<Tracking['live']['path']>([]);
  readonly durationMs = input(0);
  readonly waitingAt = input<Tracking['waitingAt']>(null);
}

describe('Seguimiento público por número de pedido (backend simulado)', () => {
  beforeEach(() => {
    TestBed.configureTestingModule({
      imports: [TrackingPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    }).overrideComponent(TrackingPage, {
      remove: { imports: [LiveMap] },
      add: { imports: [MapaDePrueba] },
    });
    TestBed.inject(MockBackend).latencyMs = 0;
  });

  it('se consulta sin iniciar sesión y activa el directo con la ruta en curso', async () => {
    const t = await firstValueFrom(TestBed.inject(TrackingApi).get('PED-2038'));
    expect(t.live.stopsRemaining).toBe(5);
    expect(t.live.enabled).toBe(true);
    expect(t.live.vehicle).not.toBeNull();
    expect(t.notification.sent).toBe(true);
    expect(t.orderNumber).toBe('PED-2038');
    expect(t.trackingCode).toBe('ENV-2026-000002');
  });

  it('con 12 paradas muestra el mapa en directo', async () => {
    const fixture = TestBed.createComponent(TrackingPage);
    fixture.componentRef.setInput('id', 'PED-2017');
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    expect(el.querySelector('.code')?.textContent).toContain('PED-2017');
    expect(el.textContent).toContain('Envío ENV-2026-000001');
    expect(el.querySelector('app-live-map')).not.toBeNull();
    expect(el.querySelector('.live-bar')?.textContent).toContain('12');
    expect(el.querySelector('.wait')).toBeNull();
    fixture.destroy();
  });

  it('PED-2041 espera en el centro logístico de Málaga', async () => {
    const t = await firstValueFrom(TestBed.inject(TrackingApi).get('PED-2041'));
    expect(t.live.enabled).toBe(false);
    expect(t.waitingAt).toEqual({
      kind: 'almacen', name: 'Centro logístico Málaga', place: null, lat: 36.7213, lng: -4.4214,
    });
  });

  it('muestra la vuelta al almacén cuando falla la entrega', async () => {
    const tracking = aTracking({
      numero_pedido: 'PED-2041', orden_codigo: 'ENV-2026-000003', estado: 'incidencia',
      destino: { codigo_postal: '41001', localidad: 'Sevilla' }, plazo_entrega: null, eventos: [],
      ubicacion: {
        tipo: 'almacen', nombre: 'Centro logístico Málaga', localidad: null,
        latitud: 36.7213, longitud: -4.4214,
      },
    });
    const get = vi.spyOn(TestBed.inject(TrackingApi), 'get').mockReturnValue(of(tracking));
    const fixture = TestBed.createComponent(TrackingPage);
    try {
      fixture.componentRef.setInput('id', 'PED-2041');
      fixture.detectChanges();
      await settle();
      fixture.detectChanges();
      expect(fixture.nativeElement.querySelector('.live-bar h2')?.textContent)
        .toContain('No pudimos entregarlo y ha vuelto a Centro logístico Málaga');
      const map = fixture.debugElement.query(By.directive(MapaDePrueba));
      expect(map?.injector.get(MapaDePrueba).waitingAt()).toEqual(tracking.waitingAt);
    } finally {
      fixture.destroy();
      get.mockRestore();
    }
  });

  it('el recorrido gráfico marca la etapa actual y la furgoneta en el tramo de reparto', async () => {
    const fixture = TestBed.createComponent(TrackingPage);
    fixture.componentRef.setInput('id', 'PED-2041');
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    const steps = [...(fixture.nativeElement as HTMLElement).querySelectorAll('app-journey li')];
    expect(steps.map((li) => li.className)).toEqual(['done', 'now', 'next', 'next']);
    expect(steps[1].textContent).toContain('En almacén');
    expect(fixture.nativeElement.querySelector('.live-bar')?.textContent)
      .toContain('Tu paquete está en Centro logístico Málaga');
    const map = fixture.debugElement.query(By.directive(MapaDePrueba));
    expect(map?.injector.get(MapaDePrueba).waitingAt()).toEqual({
      kind: 'almacen', name: 'Centro logístico Málaga', place: null, lat: 36.7213, lng: -4.4214,
    });
    fixture.componentRef.setInput('id', 'PED-2017');
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    expect(el.querySelector('app-journey li[aria-current="step"]')?.textContent).toContain('En reparto');
    expect(el.querySelector('app-journey .van')).not.toBeNull();
    fixture.destroy();
  });

  it('en transporte marca el almacén como hecho y la furgoneta a medio camino del reparto', async () => {
    const backend = TestBed.inject(MockBackend);
    backend.reset();
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'lucia.moreno@amason.es', password: MOCK_PASSWORD }));
    await firstValueFrom(TestBed.inject(EnviosApi).cambiarEstado('3', 'en_transito', 'Sale del almacén'));
    const fixture = TestBed.createComponent(TrackingPage);
    fixture.componentRef.setInput('id', 'PED-2041');
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    const steps = [...el.querySelectorAll('app-journey li')];
    expect(steps.map((li) => li.className)).toEqual(['done', 'done', 'next', 'next']);
    expect(el.querySelector('app-journey li[aria-current="step"]')).toBeNull();
    expect(el.querySelector('app-journey ol')?.getAttribute('aria-label')).toContain('En transporte');
    expect((steps[1].querySelector('.van') as HTMLElement | null)?.style.left).toBe('50%');
    fixture.destroy();
    backend.reset();
  });

  it('un número desconocido muestra el error', async () => {
    const fixture = TestBed.createComponent(TrackingPage);
    fixture.componentRef.setInput('id', 'PED-9999');
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('No encontramos ningún pedido');
  });
  it('usa GET /envios/seguimiento y solo enseña código postal y localidad, nunca la dirección (RF-26, PI-71)', async () => {
    const t = await firstValueFrom(TestBed.inject(TrackingApi).get('ped-2041'));
    expect(t.orderNumber).toBe('PED-2041');
    expect(t.trackingCode).toBe('ENV-2026-000003');
    expect(t.destination.label).toBe('41010 Sevilla');
    expect(JSON.stringify(t)).not.toContain('Calle Ejemplo');
    expect(t.status).toMatchObject({ code: 'en_almacen', name: 'En preparación', final: false });
    expect(t.events.map((e) => e.status)).toEqual(['registrado', 'en_almacen']);
  });

  it('refleja el cambio de estado que hace Logística en su bandeja (RF-144)', async () => {
    const backend = TestBed.inject(MockBackend);
    backend.reset();
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'lucia.moreno@amason.es', password: MOCK_PASSWORD }));
    await firstValueFrom(TestBed.inject(EnviosApi).cambiarEstado('3', 'en_transito', 'Nota interna de Logística'));
    const t = await firstValueFrom(TestBed.inject(TrackingApi).get('PED-2041'));
    expect(t.status).toMatchObject({ code: 'en_transito', name: 'En transporte' });
    expect(t.events.at(-1)?.note).toBeNull();
    backend.reset();
  });

  it('aTracking: una orden entregada es final y lleva la hora de entrega; sin extras el directo sale apagado', () => {
    const t = aTracking({
      numero_pedido: 'PED-1', orden_codigo: 'ENV-2026-000009', estado: 'entregada',
      destino: { codigo_postal: '41001', localidad: 'Sevilla' }, plazo_entrega: '2026-12-18',
      eventos: [{ estado: 'recibida', momento: '2026-12-15T09:00:00Z' }, { estado: 'entregada', momento: '2026-12-17T11:00:00Z' }],
    });
    expect(t.status).toEqual({ code: 'entregado', name: 'Entregada', final: true });
    expect(t.deliveredAt).toBe('2026-12-17T11:00:00Z');
    expect(t.estimatedDelivery).toBe('2026-12-18');
    expect(t.live.enabled).toBe(false);
    expect(t.notification.sent).toBe(false);
    expect(t.authorization.canAuthorize).toBe(false);
  });

  it('aTracking: una incidencia no es final y una cancelación sí', () => {
    const base = { numero_pedido: 'PED-1', orden_codigo: 'ENV-1', destino: { codigo_postal: '41001', localidad: 'Sevilla' }, plazo_entrega: null, eventos: [] };
    expect(aTracking({ ...base, estado: 'incidencia' }).status).toEqual({ code: 'incidencia', name: 'Con incidencia', final: false });
    expect(aTracking({ ...base, estado: 'cancelada' }).status.final).toBe(true);
  });

  it(`el seguimiento público responde 429 a partir de ${LIMITE_SEGUIMIENTO} consultas por minuto`, () => {
    const envios = new MockEnvios();
    const t0 = Date.parse('2026-12-15T10:00:00Z');
    for (let i = 0; i < LIMITE_SEGUIMIENTO; i++) expect(envios.seguimiento('PED-2038', t0 + i).status).toBe(200);
    expect(envios.seguimiento('PED-2038', t0 + LIMITE_SEGUIMIENTO).status).toBe(429);
    // Pasado el minuto vuelve a responder.
    expect(envios.seguimiento('PED-2038', t0 + 61_000).status).toBe(200);
  });
});

describe('Directo que manda el servidor (RF-135, PI-110)', () => {
  it('con la ruta planificada y pendiente de salir enseña el almacén', () => {
    const t = aTracking({
      numero_pedido: 'PED-1', orden_codigo: 'ENV-1', estado: 'en_preparacion',
      destino: { codigo_postal: '29001', localidad: 'Málaga' }, plazo_entrega: null, eventos: [],
      directo: {
        visible: false, en_curso: false, umbral: 0, paradas_antes: 3,
        hora_estimada: null, posicion: null, destino: null, minutos: null,
      },
      ubicacion: {
        tipo: 'almacen', nombre: 'Centro logístico Málaga', localidad: null,
        latitud: 36.7213, longitud: -4.4214,
      },
    });
    expect(t.live.enabled).toBe(false);
    expect(t.live.stopsRemaining).toBe(3);
    expect(t.waitingAt).toEqual({
      kind: 'almacen', name: 'Centro logístico Málaga', place: null, lat: 36.7213, lng: -4.4214,
    });
  });

  it('aTracking: el origen lleva la localidad y el punto aproximado', () => {
    const t = aTracking({
      numero_pedido: 'PED-1', orden_codigo: 'ENV-1', estado: 'recogida_pendiente',
      destino: { codigo_postal: '29001', localidad: 'Málaga' }, plazo_entrega: null, eventos: [],
      ubicacion: {
        tipo: 'origen', nombre: null, localidad: 'Sevilla', latitud: 37.389, longitud: -5.984,
      },
    });
    expect(t.waitingAt).toEqual({
      kind: 'origen', name: null, place: 'Sevilla', lat: 37.389, lng: -5.984,
    });
  });

  it('con la ruta en curso pinta la furgoneta y la línea recta hasta el destino', async () => {
    const { aDirecto } = await import('./tracking.api');
    const live = aDirecto({
      visible: true, umbral: 7, paradas_antes: 2, hora_estimada: '2026-12-18T11:00:00.000Z',
      posicion: { latitud: 36.721, longitud: -4.421, momento: null },
      destino: { latitud: 36.715, longitud: -4.43 }, minutos: 14,
    });
    expect(live.enabled).toBe(true);
    expect(live.stopsRemaining).toBe(2);
    expect(live.etaMinutes).toBe(14);
    expect(live.path).toEqual([[36.721, -4.421], [36.715, -4.43]]);
    expect(live.source).toBe('servidor');
  });

  it('sin furgoneta visible enseña las paradas que faltan y el umbral, sin mapa', async () => {
    const { aDirecto } = await import('./tracking.api');
    const live = aDirecto({
      visible: false, umbral: 5, paradas_antes: 9, hora_estimada: null, posicion: null, destino: null, minutos: null,
    });
    expect(live.enabled).toBe(false);
    expect(live.stopsRemaining).toBe(9);
    expect(live.threshold).toBe(5);
    expect(live.vehicle).toBeNull();
    expect(aDirecto(null).stopsRemaining).toBeNull();
  });
});
