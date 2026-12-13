import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { MockBackend } from '../../core/mock/mock-backend';
import { TrackingApi } from './tracking.api';
import { TrackingPage } from './tracking.page';

const settle = () => new Promise((r) => setTimeout(r, 20));

describe('Seguimiento público del paquete (backend simulado)', () => {
  beforeEach(() => {
    TestBed.configureTestingModule({
      imports: [TrackingPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
  });

  it('se consulta sin iniciar sesión y activa el directo con menos de 7 paradas', async () => {
    const t = await firstValueFrom(TestBed.inject(TrackingApi).get('AMS-2038'));
    expect(t.live.stopsRemaining).toBe(5);
    expect(t.live.enabled).toBe(true);
    expect(t.live.vehicle).not.toBeNull();
    expect(t.notification.sent).toBe(true);
  });

  it('con 7 paradas o más muestra el aviso en lugar del mapa', async () => {
    const fixture = TestBed.createComponent(TrackingPage);
    fixture.componentRef.setInput('id', 'AMS-2017');
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    expect(el.querySelector('.code')?.textContent).toContain('AMS-2017');
    expect(el.querySelector('.wait')?.textContent).toContain('12 paradas');
    expect(el.querySelector('app-live-map')).toBeNull();
    fixture.destroy();
  });

  it('el recorrido gráfico marca la etapa actual y la furgoneta en el tramo de reparto', async () => {
    const fixture = TestBed.createComponent(TrackingPage);
    fixture.componentRef.setInput('id', 'AMS-2041');
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    const steps = [...(fixture.nativeElement as HTMLElement).querySelectorAll('app-journey li')];
    expect(steps.map((li) => li.className)).toEqual(['done', 'now', 'next', 'next']);
    expect(steps[1].textContent).toContain('En almacén');
    fixture.componentRef.setInput('id', 'AMS-2017');
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    expect(el.querySelector('app-journey li[aria-current="step"]')?.textContent).toContain('En reparto');
    expect(el.querySelector('app-journey .van')).not.toBeNull();
    fixture.destroy();
  });

  it('un ID desconocido muestra el error', async () => {
    const fixture = TestBed.createComponent(TrackingPage);
    fixture.componentRef.setInput('id', 'AMS-9999');
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('No encontramos ningún paquete');
  });
});
