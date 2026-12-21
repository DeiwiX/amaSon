import { MOCK_SETUP } from '../mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { ActivatedRouteSnapshot, convertToParamMap, provideRouter, Router, RouterStateSnapshot, UrlTree } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../api/provide-api';
import { MockBackend } from '../mock/mock-backend';
import { MOCK_PASSWORD } from '../mock/mock-data';
import { authGuard, loginGuard, permissionGuard } from './auth.guard';
import { AuthService } from './auth.service';

/** QA · Las rutas privadas piden sesión y permiso; la interfaz solo oculta (RNF-05). */
describe('authGuard y permissionGuard (QA)', () => {
  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
  });

  const ruta = (permission?: string) => ({ data: permission ? { permission } : {} }) as unknown as ActivatedRouteSnapshot;
  const estado = (url: string) => ({ url }) as RouterStateSnapshot;
  const url = (r: unknown) => TestBed.inject(Router).serializeUrl(r as UrlTree);

  it('sin sesión manda al login recordando a dónde iba (T-FE-N01)', () => {
    const r = TestBed.runInInjectionContext(() => authGuard(ruta(), estado('/panel/usuarios')));
    expect(url(r)).toBe('/login?returnUrl=%2Fpanel%2Fusuarios');
  });

  it('con sesión deja pasar (T-FE-N01)', async () => {
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'sergio.pardo@amason.es', password: MOCK_PASSWORD }));
    expect(TestBed.runInInjectionContext(() => authGuard(ruta(), estado('/panel')))).toBe(true);
  });

  it('sin el permiso de la ruta manda a «Mi panel»; con él, deja pasar (T-FE-N01)', async () => {
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'sergio.pardo@amason.es', password: MOCK_PASSWORD }));
    const r = TestBed.runInInjectionContext(() => permissionGuard(ruta('ident.usuarios_ver'), estado('/panel/usuarios')));
    expect(url(r)).toBe('/panel');
    expect(TestBed.runInInjectionContext(() => permissionGuard(ruta('correo.mi_buzon_usar'), estado('/correo')))).toBe(true);
    expect(TestBed.runInInjectionContext(() => permissionGuard(ruta(), estado('/panel')))).toBe(true);
  });
});

describe('loginGuard', () => {
  const estado = { url: '/login' } as RouterStateSnapshot;

  function activar(conSesion: boolean, returnUrl?: string, mustChangePassword = false) {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([]),
        {
          provide: AuthService,
          useValue: {
            isAuthenticated: () => conSesion,
            user: () => conSesion ? { mustChangePassword } : null,
            homeUrl: () => '/panel',
          },
        },
      ],
    });
    const queryParamMap = convertToParamMap(returnUrl === undefined ? {} : { returnUrl });
    const ruta = { queryParamMap } as ActivatedRouteSnapshot;
    return TestBed.runInInjectionContext(() => loginGuard(ruta, estado));
  }

  const url = (r: unknown) => TestBed.inject(Router).serializeUrl(r as UrlTree);

  it('sin sesión deja abrir el formulario', () => {
    expect(activar(false, '/pedidos')).toBe(true);
  });

  it('prioriza el cambio obligatorio de contraseña sobre returnUrl', () => {
    expect(url(activar(true, '/pedidos', true))).toBe('/cambiar-contrasena');
  });

  it('con sesión vuelve a un destino interno y conserva sus parámetros y fragmento', () => {
    const destino = '/pedidos?estado=recibido#lista';
    expect(url(activar(true, destino))).toBe(destino);
  });

  it('con sesión y sin returnUrl lleva a la pantalla de inicio', () => {
    expect(url(activar(true))).toBe('/panel');
  });

  it.each(['pedidos', '//otro.sitio'])('con returnUrl %s lleva a la pantalla de inicio', (destino) => {
    expect(url(activar(true, destino))).toBe('/panel');
  });
});
