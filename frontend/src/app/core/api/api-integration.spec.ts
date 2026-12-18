import { MOCK_SETUP } from '../mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { Router, provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { MailApi } from '../../features/mail/data/mail.api';
import { AuthService } from '../auth/auth.service';
import { IdentApi } from '../auth/app-modules';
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
    firstValueFrom(auth.login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD }));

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
      auth.login({ email: 'ernesto.cazzo@amason.es', password: 'incorrecta' }),
    ).catch((e: unknown) => e);

    expect(err).toBeInstanceOf(ApiError);
    expect((err as ApiError).status).toBe(401);
    expect((err as ApiError).code).toBe('no_autenticado');
    expect(auth.isAuthenticated()).toBe(false);
  });

  it('inicia sesión con la cookie, guarda el usuario y lee las carpetas', async () => {
    const user = await login();

    expect(user.fullName).toBe('Ernesto Cazzo Ruiz');
    expect(user.roles).toEqual(['ADMIN']);
    expect(auth.isAuthenticated()).toBe(true);

    const folders = await firstValueFrom(mail.folders());
    const inbox = folders.find((f) => f.id === 'inbox');
    expect(inbox?.unreadCount).toBe(3);
  });

  it('busca en la bandeja de entrada y pagina', async () => {
    await login();
    const page = await firstValueFrom(mail.list({ folder: 'inbox', q: 'PED-2041', pageSize: 10 }));

    expect(page.total).toBe(1);
    expect(page.items[0].subject).toContain('PED-2041');
  });

  it('si la sesión caduca, la siguiente petición lleva al login sin sesión local', async () => {
    await login();
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate');
    backend.expireSession();

    const err = (await firstValueFrom(mail.folders()).catch((e: unknown) => e)) as ApiError;

    expect(err.status).toBe(401);
    expect(auth.isAuthenticated()).toBe(false);
    expect(navigate).toHaveBeenCalledWith(['/login'], { queryParams: { sessionExpired: 1 } });
  });

  it('lista usuarios y roles con el formato paginado del backend', async () => {
    await login();
    const ident = TestBed.inject(IdentApi);
    const page = await firstValueFrom(ident.users({ search: 'moreno' }));
    expect(page.total).toBe(1);
    expect(page.datos[0].roles.map((r) => r.role)).toEqual(['JEFE_DEPTO', 'ALMACEN']);
    const roles = await firstValueFrom(ident.roles());
    expect(roles.find((r) => r.code === 'REPARTIDOR')?.name).toBe('Repartidor');
  });

  it('el repartidor no puede listar usuarios (403 con código prohibido)', async () => {
    await firstValueFrom(auth.login({ email: 'sergio.pardo@amason.es', password: MOCK_PASSWORD }));
    const err = (await firstValueFrom(TestBed.inject(IdentApi).users()).catch((e: unknown) => e)) as ApiError;
    expect(err.status).toBe(403);
    expect(err.code).toBe('prohibido');
  });

  it('con la contraseña inicial, obliga a cambiarla y después deja seguir', async () => {
    const user = await firstValueFrom(auth.login({ email: 'nerea.castro@amason.es', password: MOCK_PASSWORD }));
    expect(user.mustChangePassword).toBe(true);
    expect(auth.homeUrl()).toBe('/cambiar-contrasena');

    const short = (await firstValueFrom(auth.changePassword(MOCK_PASSWORD, 'corta')).catch((e: unknown) => e)) as ApiError;
    expect(short.status).toBe(422);
    expect(short.fieldErrors['contrasena_nueva']).toBeDefined();

    const after = await firstValueFrom(auth.changePassword(MOCK_PASSWORD, 'una-contrasena-nueva-larga'));
    expect(after.mustChangePassword).toBe(false);
    expect(auth.homeUrl()).toBe('/panel');
  });

  it('al entrar, todos empiezan en «Mi panel», también el repartidor y quien tiene correo (18 dic)', async () => {
    await firstValueFrom(auth.login({ email: 'sergio.pardo@amason.es', password: MOCK_PASSWORD }));
    expect(auth.homeUrl()).toBe('/panel');
    await login();
    expect(auth.homeUrl()).toBe('/panel');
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
    expect(err.fieldErrors['to']?.[0]).toContain('ni un colaborador validado');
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
