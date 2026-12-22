import { provideHttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { API_CONFIG } from '../../core/api/api-config';
import { NuevoEnvioPage } from './nuevo-envio.page';

/** «Enviar un paquete» no calcula el precio sin las dimensiones y las manda en milímetros (RF-145, RF-23). */
describe('NuevoEnvioPage · dimensiones del paquete', () => {
  it('son obligatorias y van en milímetros', () => {
    TestBed.configureTestingModule({ providers: [{ provide: API_CONFIG, useValue: { baseUrl: '/api/v1' } }, provideHttpClient(), provideHttpClientTesting(), provideRouter([])] });
    const f = TestBed.createComponent(NuevoEnvioPage);
    const http = TestBed.inject(HttpTestingController);
    f.detectChanges();
    http.expectOne((r) => r.url.endsWith('/envios/tipos-paquete')).flush([
      { codigo: 'PAQ_PEQ', nombre: 'Paquete pequeño', peso_max_g: 2000, largo_max_mm: 400, ancho_max_mm: 300, alto_max_mm: 150, estado: 'alta', motivo_baja: null },
    ]);
    f.detectChanges();
    const el = f.nativeElement as HTMLElement;
    const boton = () => el.querySelector<HTMLButtonElement>('button.primary')!;
    const escribir = (name: string, valor: string) => {
      const campo = el.querySelector<HTMLInputElement | HTMLSelectElement>(`[name="${name}"]`)!;
      campo.value = valor;
      campo.dispatchEvent(new Event(name === 'tipo' ? 'change' : 'input'));
      f.detectChanges();
    };
    escribir('tipo', 'PAQ_PEQ');
    escribir('peso', '1500');
    escribir('cp_ficha', '28001');
    escribir('d_cp', '29005');
    escribir('largo', '30');
    escribir('ancho', '20.5');
    expect(boton().disabled).toBe(true);
    escribir('alto', '10');
    expect(boton().disabled).toBe(false);
    el.querySelector('form')!.dispatchEvent(new Event('submit'));
    expect(http.expectOne((r) => r.url.endsWith('/envios/cotizacion')).request.body).toMatchObject({ largo_mm: 300, ancho_mm: 205, alto_mm: 100 });
  });
});
