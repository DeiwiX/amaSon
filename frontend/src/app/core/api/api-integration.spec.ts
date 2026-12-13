import { MOCK_SETUP } from '../mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { Router, provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { MailApi } from '../../features/mail/data/mail.api';
import { AuthService } from '../auth/auth.service';
import { TokenStore } from '../auth/token.store';
import { MockBackend } from '../mock/mock-backend';
import { MOCK_PASSWORD } from '../mock/mock-data';
import { ApiError } from './api-error';
import { provideApi } from './provide-api';

/**
 * Prueba de extremo a extremo de la capa de conexión: servicios reales,
 * interceptores reales y el backend simulado en lugar del servidor.
 */
describe('Conexión con la API (backend simulado)', () => {
  let auth: AuthService;
  let mail: MailApi;
  let backend: MockBackend;

  const login = () =>
    firstValueFrom(auth.login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD, accountType: 'employee' }));

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([{ path: 'login', children: [] }]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    backend = TestBed.inject(MockBackend);
    backend.latencyMs = 0;
    backend.reset();
    auth = TestBed.inject(AuthService);
    mail = TestBed.inject(MailApi);
  });

  it('rechaza credenciales incorrectas con un ApiError legible', async () => {
    const err = await firstValueFrom(
      auth.login({ email: 'ernesto.cazzo@amason.es', password: 'incorrecta', accountType: 'employee' }),
    ).catch((e: unknown) => e);

    expect(err).toBeInstanceOf(ApiError);
    expect((err as ApiError).status).toBe(401);
    expect((err as ApiError).code).toBe('AUTH_INVALID_CREDENTIALS');
    expect(auth.isAuthenticated()).toBe(false);
  });

  it('inicia sesión, guarda el usuario y lee las carpetas con el token', async () => {
    const user = await login();

    expect(user.fullName).toBe('Ernesto Cazzo Ruiz');
    expect(auth.isAuthenticated()).toBe(true);
    expect(TestBed.inject(TokenStore).accessToken()).toMatch(/^mock\./);

    const folders = await firstValueFrom(mail.folders());
    const inbox = folders.find((f) => f.id === 'inbox');
    expect(inbox?.unreadCount).toBe(3);
  });

  it('busca en la bandeja de entrada y pagina', async () => {
    await login();
    const page = await firstValueFrom(mail.list({ folder: 'inbox', q: 'A-2041', pageSize: 10 }));

    expect(page.total).toBe(1);
    expect(page.items[0].subject).toContain('#A-2041');
  });

  it('renueva el token caducado y repite la petición sin que el componente lo note', async () => {
    await login();
    const before = TestBed.inject(TokenStore).accessToken();
    backend.expireAccessTokens();

    const folders = await firstValueFrom(mail.folders());

    expect(folders.length).toBeGreaterThan(0);
    expect(TestBed.inject(TokenStore).accessToken()).not.toBe(before);
  });

  it('marca como leído y actualiza los contadores', async () => {
    await login();
    await firstValueFrom(mail.markRead('m-1001'));
    const count = await firstValueFrom(mail.unreadCount());

    expect(count.total).toBe(2);
  });

  it('impide escribir fuera de amaSón (RN-19) con errores por campo', async () => {
    await login();
    const err = (await firstValueFrom(
      mail.send({ to: ['alguien@gmail.com'], subject: 'Hola', bodyText: 'Prueba' }),
    ).catch((e: unknown) => e)) as ApiError;

    expect(err.isValidation).toBe(true);
    expect(err.fieldErrors['to']?.[0]).toContain('RN-19');
  });

  it('envía un mensaje interno y aparece en Enviados', async () => {
    await login();
    await firstValueFrom(mail.send({ to: ['lucia.moreno@amason.es'], subject: 'Ruta de hoy', bodyText: 'Sale a las 15:00.' }));
    const sent = await firstValueFrom(mail.list({ folder: 'sent' }));

    expect(sent.items[0].subject).toBe('Ruta de hoy');
  });

  it('sin sesión, cierra la sesión local y lleva al login', async () => {
    const router = TestBed.inject(Router);
    const navigate = vi.spyOn(router, 'navigate');

    const err = (await firstValueFrom(mail.folders()).catch((e: unknown) => e)) as ApiError;

    expect(err.status).toBe(401);
    expect(auth.isAuthenticated()).toBe(false);
    expect(navigate).toHaveBeenCalledWith(['/login'], { queryParams: { sessionExpired: 1 } });
  });
});
