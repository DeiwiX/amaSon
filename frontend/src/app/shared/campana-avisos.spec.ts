import { provideHttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { API_CONFIG } from '../core/api/api-config';
import { AvisoApi, CampanaAvisos } from './campana-avisos';

const aviso = (id: string, leido: boolean, extra: Partial<AvisoApi> = {}): AvisoApi => ({
  id, evento: 'envios.estado_cambiado', prioridad: 'normal', titulo: `Aviso ${id}`, cuerpo: 'El envío ha cambiado',
  requiere_confirmacion: false, creado_en: '2026-12-18T08:00:00Z', leido_en: leido ? '2026-12-18T09:00:00Z' : null, ...extra,
});

describe('CampanaAvisos', () => {
  let ctrl: HttpTestingController;

  function montar() {
    TestBed.configureTestingModule({
      imports: [CampanaAvisos],
      providers: [provideHttpClient(), provideHttpClientTesting(), { provide: API_CONFIG, useValue: { baseUrl: '/api/v1' } }],
    });
    ctrl = TestBed.inject(HttpTestingController);
    const f = TestBed.createComponent(CampanaAvisos);
    f.detectChanges();
    ctrl.expectOne('/api/v1/notif/avisos/resumen').flush({ no_leidos: 2, criticos_no_leidos: 0, sin_confirmar: 1 });
    f.detectChanges();
    return f;
  }

  afterEach(() => ctrl.verify());

  it('enseña cuántos avisos hay sin leer y al pulsar abre la lista', () => {
    const f = montar();
    const el = f.nativeElement as HTMLElement;
    const boton = el.querySelector('button.campana') as HTMLButtonElement;
    expect(boton.textContent).toContain('2');
    expect(el.querySelector('.panel')).toBeNull();

    boton.click();
    f.detectChanges();
    ctrl.expectOne((r) => r.url === '/api/v1/notif/avisos').flush({
      datos: [aviso('1', false, { requiere_confirmacion: true }), aviso('2', true)], pagina: 1, tam: 20, total: 2,
    });
    ctrl.expectOne('/api/v1/notif/avisos/resumen').flush({ no_leidos: 2, criticos_no_leidos: 0, sin_confirmar: 1 });
    f.detectChanges();

    expect(el.querySelector('.panel')).not.toBeNull();
    expect(el.querySelectorAll('li').length).toBe(2);
    expect(el.querySelector('li.nuevo')?.textContent).toContain('Aviso 1');
  });

  it('marca como leído el aviso pulsado y confirma el que lo pide', () => {
    const f = montar();
    const el = f.nativeElement as HTMLElement;
    (el.querySelector('button.campana') as HTMLButtonElement).click();
    f.detectChanges();
    ctrl.expectOne((r) => r.url === '/api/v1/notif/avisos').flush({
      datos: [aviso('1', false, { requiere_confirmacion: true })], pagina: 1, tam: 20, total: 1,
    });
    ctrl.expectOne('/api/v1/notif/avisos/resumen').flush({ no_leidos: 1, criticos_no_leidos: 0, sin_confirmar: 1 });
    f.detectChanges();

    (el.querySelector('button.aviso') as HTMLButtonElement).click();
    const leer = ctrl.expectOne('/api/v1/notif/avisos/1/leer');
    expect(leer.request.method).toBe('POST');
    leer.flush(aviso('1', true, { requiere_confirmacion: true }));
    ctrl.expectOne('/api/v1/notif/avisos/resumen').flush({ no_leidos: 0, criticos_no_leidos: 0, sin_confirmar: 1 });
    f.detectChanges();
    expect(el.querySelector('li.nuevo')).toBeNull();

    (el.querySelector('li .mini') as HTMLButtonElement).click();
    ctrl.expectOne('/api/v1/notif/avisos/1/confirmar').flush(
      aviso('1', true, { requiere_confirmacion: true, confirmado_en: '2026-12-18T09:05:00Z' }),
    );
    ctrl.expectOne('/api/v1/notif/avisos/resumen').flush({ no_leidos: 0, criticos_no_leidos: 0, sin_confirmar: 0 });
    f.detectChanges();
    expect(el.querySelector('li .mini')).toBeNull();
  });
});
