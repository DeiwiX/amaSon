import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { EscaneoPage } from './escaneo.page';
import { ResultadoHoja } from './hoja-entrega';
import { AccionEscaneo, AccionPantalla, MiRuta } from './reparto.models';

/** Lo que la prueba usa de la página (sus miembros son protegidos). */
interface Pagina {
  ruta(): MiRuta | null;
  codigo: { set(v: string): void };
  pendiente(): string | null;
  accionesFicha(): AccionEscaneo[];
  ficha(): { bulto: { estado: string; entrega?: { documento: string } } } | null;
  errorHoja(): string | null;
  confirmarHoja(r: ResultadoHoja): void;
  ultima(): { ok: boolean; mensaje: string } | null;
  elegirAccion(a: AccionPantalla): void;
  enviar(): void;
  accionFicha(a: AccionEscaneo): void;
  confirmarFicha(): void;
  foto: { set(v: string | null): void };
}

/** Cargar y entregar desde la ficha del bulto, contra el backend simulado (RF-21, RF-25). */
describe('EscaneoPage: cargar y entregar desde la ficha', () => {
  let p: Pagina;
  let fixture: ComponentFixture<EscaneoPage>;
  /**
   * Espera a que la pantalla termine lo que tiene en marcha (peticiones al simulado incluidas). Antes
   * se esperaban 30 ms fijos y, con el equipo cargado, a veces la respuesta no había llegado aún.
   */
  const espera = async () => {
    await fixture.whenStable();
    fixture.detectChanges();
  };

  beforeEach(async () => {
    TestBed.configureTestingModule({
      imports: [EscaneoPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    const auth = TestBed.inject(AuthService);
    await firstValueFrom(auth.loadModules());
    await firstValueFrom(auth.login({ email: 'sergio.pardo@amason.es', password: MOCK_PASSWORD }));
    fixture = TestBed.createComponent(EscaneoPage);
    p = fixture.componentInstance as unknown as Pagina;
    await espera();
  });

  async function consultar(codigo: string) {
    p.elegirAccion('consultar');
    p.codigo.set(codigo);
    p.enviar();
    await espera();
  }

  it('un bulto sin cargar ofrece «Cargar» y, al pulsarlo, queda en reparto', async () => {
    await consultar('AMS-2038-01');
    expect(p.accionesFicha()).toEqual(['cargar']);
    p.accionFicha('cargar');
    await espera();
    expect(p.ultima()?.ok).toBe(true);
    expect(p.ficha()?.bulto.estado).toBe('en_reparto');
    expect(p.accionesFicha()[0]).toBe('entregar');
  });

  it('entregar abre la hoja; con DNI y firma queda entregado y se ve el documento enmascarado', async () => {
    await consultar('AMS-2041-01');
    p.accionFicha('cargar');
    await espera();
    p.accionFicha('entregar');
    expect(p.pendiente()).toBe('entregar');
    const receptor = { nombre: 'Ana Ejemplo', es_destinatario: true, documento_tipo: 'dni' as const, documento_numero: '12345678A', documento_metodo: 'manual' as const, firma: 'data:image/png;base64,' + 'A'.repeat(300) };
    // Letra del DNI mal: el servidor lo rechaza y la hoja sigue abierta con el error.
    p.confirmarHoja({ tipo: 'entregar', receptor });
    await espera();
    expect(p.pendiente()).toBe('entregar');
    expect(p.errorHoja()).toContain('letra');
    p.confirmarHoja({ tipo: 'entregar', receptor: { ...receptor, documento_numero: '12345678Z' } });
    await espera();
    expect(p.pendiente()).toBeNull();
    expect(p.ficha()?.bulto.estado).toBe('recibido');
    expect(p.ficha()?.bulto.entrega?.documento).toBe('DNI ****678Z');
  });

  it('si el cliente no firma, queda como intento fallido (PI-53)', async () => {
    await consultar('AMS-2041-01');
    p.accionFicha('cargar');
    await espera();
    p.accionFicha('entregar');
    p.confirmarHoja({ tipo: 'sin_firma', observaciones: 'No quiere firmar' });
    await espera();
    expect(p.ficha()?.bulto.estado).toBe('problema');
  });

  it('en modo «Entregar», escanear un bulto cargado abre la hoja en vez de registrar', async () => {
    await consultar('AMS-2041-01');
    p.accionFicha('cargar');
    await espera();
    p.elegirAccion('entregar');
    p.codigo.set('AMS-2041-01');
    p.enviar();
    expect(p.pendiente()).toBe('entregar');
    expect(p.ficha()?.bulto.estado).toBe('en_reparto');
  });

  it('el intento fallido lleva la foto del justificante y avisa de que Flota lo sabe (RF-136)', async () => {
    await consultar('AMS-2041-01');
    p.accionFicha('cargar');
    await espera();
    expect(p.ruta()?.codigo_servicio).toBe('MLG-F-000014');
    p.accionFicha('no_entregado');
    p.foto.set('data:image/jpeg;base64,/9j/4AAQSkZJRgABAQ==');
    p.confirmarFicha();
    await espera();
    expect(p.ultima()?.ok).toBe(true);
    expect(p.ultima()?.mensaje).toContain('Flota avisada');
  });

  it('en modo «Cargar» el código escaneado se registra', async () => {
    p.elegirAccion('cargar');
    p.codigo.set('AMS-2038-02');
    p.enviar();
    await espera();
    expect(p.ultima()?.ok).toBe(true);
    expect(p.ficha()?.bulto.estado).toBe('en_reparto');
  });
});
