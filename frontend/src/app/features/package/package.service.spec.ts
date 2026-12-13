import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { ApiError } from '../../core/api/api-error';
import { provideApi } from '../../core/api/provide-api';
import { MockBackend } from '../../core/mock/mock-backend';
import { PackageService } from './package.service';

describe('Paso 1: número de pedido', () => {
  let packages: PackageService;

  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    packages = TestBed.inject(PackageService);
  });

  it('acepta un pedido existente (normalizado) y lo recuerda', async () => {
    const id = await firstValueFrom(packages.verify('  ped-2041 '));
    expect(id).toBe('PED-2041');
    expect(packages.packageId()).toBe('PED-2041');
  });

  it('rechaza un pedido que no existe con un mensaje claro', async () => {
    const err = (await firstValueFrom(packages.verify('PED-9999')).catch((e: unknown) => e)) as ApiError;
    expect(err.status).toBe(404);
    expect(err.title).toContain('pedido');
    expect(packages.packageId()).toBeNull();
  });
});
