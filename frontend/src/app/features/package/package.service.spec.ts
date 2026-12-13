import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { Router, UrlTree, provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { ApiError } from '../../core/api/api-error';
import { provideApi } from '../../core/api/provide-api';
import { MockBackend } from '../../core/mock/mock-backend';
import { PackageService, packageGuard } from './package.service';

describe('Paso 1: ID del paquete', () => {
  let packages: PackageService;

  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    packages = TestBed.inject(PackageService);
  });

  const guard = () => TestBed.runInInjectionContext(() => packageGuard({} as never, {} as never));

  it('sin paquete, el login redirige a /paquete', () => {
    const result = guard() as UrlTree;
    expect(TestBed.inject(Router).serializeUrl(result)).toBe('/paquete');
  });

  it('acepta un paquete existente (normalizado) y abre el paso del login', async () => {
    const id = await firstValueFrom(packages.verify('  ams-2041 '));
    expect(id).toBe('AMS-2041');
    expect(packages.packageId()).toBe('AMS-2041');
    expect(guard()).toBe(true);
  });

  it('rechaza un paquete que no existe con un mensaje claro', async () => {
    const err = (await firstValueFrom(packages.verify('AMS-9999')).catch((e: unknown) => e)) as ApiError;
    expect(err.status).toBe(404);
    expect(err.title).toContain('paquete');
    expect(packages.packageId()).toBeNull();
  });
});
