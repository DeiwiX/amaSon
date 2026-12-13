import { HttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../api/provide-api';
import { TokenStore } from './token.store';

/** Contra el servidor "real" (HttpTestingController), sin backend simulado. */
describe('authInterceptor', () => {
  let http: HttpClient;
  let ctrl: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: null }),
        provideHttpClientTesting(),
      ],
    });
    http = TestBed.inject(HttpClient);
    ctrl = TestBed.inject(HttpTestingController);
    // Al arrancar, la app intenta recuperar la sesión: respondemos "sin sesión".
    ctrl
      .match('/api/v1/auth/refresh')
      .forEach((r) => r.flush({ title: 'Sin sesión', status: 401 }, { status: 401, statusText: 'Unauthorized' }));
    TestBed.inject(TokenStore).set('token-123', 900);
  });

  afterEach(() => ctrl.verify());

  it('añade el token Bearer a las peticiones de nuestra API', async () => {
    const done = firstValueFrom(http.get('/api/v1/mail/folders'));
    const req = ctrl.expectOne('/api/v1/mail/folders');
    expect(req.request.headers.get('Authorization')).toBe('Bearer token-123');
    req.flush([]);
    await done;
  });

  it('NO envía el token a dominios de terceros', async () => {
    const done = firstValueFrom(http.get('https://otro-dominio.test/datos'));
    const req = ctrl.expectOne('https://otro-dominio.test/datos');
    expect(req.request.headers.has('Authorization')).toBe(false);
    req.flush({});
    await done;
  });

  it('no añade token al login y envía las cookies (withCredentials)', async () => {
    const done = firstValueFrom(http.post('/api/v1/auth/login', {}, { withCredentials: true }));
    const req = ctrl.expectOne('/api/v1/auth/login');
    expect(req.request.headers.has('Authorization')).toBe(false);
    expect(req.request.withCredentials).toBe(true);
    req.flush({});
    await done;
  });
});
