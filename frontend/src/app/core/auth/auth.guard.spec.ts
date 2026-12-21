import { MOCK_SETUP } from '../mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { ActivatedRouteSnapshot, provideRouter, Router, RouterStateSnapshot, UrlTree } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../api/provide-api';
import { MockBackend } from '../mock/mock-backend';
import { MOCK_PASSWORD } from '../mock/mock-data';
import { authGuard, permissionGuard } from './auth.guard';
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
