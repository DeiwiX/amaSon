import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { Router, provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { vi } from 'vitest';
import { provideApi } from '../api/provide-api';
import { AuthService } from './auth.service';
import { INTERVALO_SESION_VIVA_MS, SesionViva } from './sesion-viva';

const SESION = {
  usuario: { id: '9', nombre_visible: 'Ana' }, correo: 'ana@amason.es', es_superadministrador: false,
  debe_cambiar_contrasena: false, roles: [], permisos: [],
};

/** Una sola persona por cuenta: mientras hay sesión, la app avisa al servidor cada minuto. */
describe('SesionViva', () => {
  let ctrl: HttpTestingController;

  beforeEach(async () => {
    vi.useFakeTimers();
    TestBed.configureTestingModule({
      providers: [
        provideRouter([]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: null }),
        provideHttpClientTesting(),
      ],
    });
    ctrl = TestBed.inject(HttpTestingController);
    ctrl.match('/api/v1/modulos').forEach((r) => r.flush([]));
    await Promise.resolve();
    ctrl.match('/api/v1/ident/sesion').forEach((r) => r.flush({ status: 401 }, { status: 401, statusText: 'Unauthorized' }));    ctrl.match((r) => r.url.includes('/contenidos')).forEach((r) => r.flush({ idioma: 'es', textos: {}, imagenes: {} }));
  });

  afterEach(() => {
    ctrl.verify();
    vi.useRealTimers();
  });

  async function entrar(): Promise<AuthService> {
    const auth = TestBed.inject(AuthService);
    const hecho = firstValueFrom(auth.me());
    ctrl.expectOne('/api/v1/ident/sesion').flush(SESION);
    await hecho;
    TestBed.inject(SesionViva);
    TestBed.tick();
    return auth;
  }

  it('sin sesión no pregunta nada', () => {
    TestBed.inject(SesionViva);
    TestBed.tick();
    vi.advanceTimersByTime(3 * INTERVALO_SESION_VIVA_MS);
    ctrl.expectNone('/api/v1/ident/sesion');
  });

  it('con sesión pregunta por ella cada minuto', async () => {
    await entrar();
    vi.advanceTimersByTime(INTERVALO_SESION_VIVA_MS - 1);
    ctrl.expectNone('/api/v1/ident/sesion');
    vi.advanceTimersByTime(1);
    ctrl.expectOne({ method: 'GET', url: '/api/v1/ident/sesion' }).flush(SESION);
    vi.advanceTimersByTime(INTERVALO_SESION_VIVA_MS);
    ctrl.expectOne('/api/v1/ident/sesion').flush(SESION);
  });

  it('si el servidor ya no reconoce la sesión, lleva al login y deja de preguntar', async () => {
    const auth = await entrar();
    const router = TestBed.inject(Router);
    const navegar = vi.spyOn(router, 'navigate').mockResolvedValue(true);
    vi.advanceTimersByTime(INTERVALO_SESION_VIVA_MS);
    ctrl.expectOne('/api/v1/ident/sesion').flush({ status: 401 }, { status: 401, statusText: 'Unauthorized' });
    expect(auth.isAuthenticated()).toBe(false);
    expect(navegar).toHaveBeenCalledWith(['/login'], { queryParams: { sessionExpired: 1 } });
    TestBed.tick();
    vi.advanceTimersByTime(3 * INTERVALO_SESION_VIVA_MS);
    ctrl.expectNone('/api/v1/ident/sesion');
  });

  it('sin red no cierra la sesión', async () => {
    const auth = await entrar();
    vi.advanceTimersByTime(INTERVALO_SESION_VIVA_MS);
    ctrl.expectOne('/api/v1/ident/sesion').error(new ProgressEvent('error'));
    expect(auth.isAuthenticated()).toBe(true);
  });
});
