import { ApplicationRef } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../../core/api/provide-api';
import { AuthService } from '../../../core/auth/auth.service';
import { MockBackend } from '../../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../../core/mock/mock-data';
import { MOCK_SETUP } from '../../../core/mock/mock-setup';
import { UnreadService } from './unread.service';

/** HU-08: contador de no leídos común a toda la app y aviso cuando llegan mensajes. */
describe('UnreadService', () => {
  beforeEach(() => {
    TestBed.configureTestingModule({ providers: [provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })] });
    TestBed.inject(MockBackend).latencyMs = 0;
  });

  it('cuenta los no leídos al iniciar sesión y avisa solo cuando suben', async () => {
    const auth = TestBed.inject(AuthService);
    await firstValueFrom(auth.loadModules());
    await firstValueFrom(auth.login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD }));
    const unread = TestBed.inject(UnreadService);
    TestBed.tick();
    // Espera a que llegue la cuenta del servidor (antes, 10 ms fijos que con el simulado lento no bastaban).
    await TestBed.inject(ApplicationRef).whenStable();
    const n = unread.count();
    expect(n).not.toBeNull();
    expect(unread.arrived()).toBe(0);
    unread.set(n! + 2);
    expect(unread.arrived()).toBe(2);
    unread.set(n!);
    unread.dismiss();
    expect(unread.arrived()).toBe(0);
  });
});
