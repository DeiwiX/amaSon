import { HttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { Router, provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../api/provide-api';
import { AuthService, toUser } from './auth.service';

/** Contra el servidor "real" (HttpTestingController) y su contrato: sesión por cookie, sin tokens. */
describe('authInterceptor (sesión por cookie)', () => {
  let http: HttpClient;
  let ctrl: HttpTestingController;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: null }),
        provideHttpClientTesting(),
      ],
    });
    http = TestBed.inject(HttpClient);
    ctrl = TestBed.inject(HttpTestingController);
    // Al arrancar, la app pide los módulos activos y la sesión: respondemos «solo ident» y «sin sesión».
    ctrl.match('/api/v1/modulos').forEach((r) => r.flush([{ codigo: 'ident', nombre: 'Identidad', version: '0.1.0' }]));
    await Promise.resolve();
    ctrl.match('/api/v1/ident/sesion').forEach((r) => r.flush({ status: 401, codigo: 'no_autenticado' }, { status: 401, statusText: 'Unauthorized' }));
  });

  afterEach(() => ctrl.verify());

  it('al iniciar sesión envía correo, contraseña y tipo web, y luego lee la sesión', async () => {
    const done = firstValueFrom(TestBed.inject(AuthService).login({ email: ' ana@amason.es ', password: 'una-clave-larga' }));
    const post = ctrl.expectOne({ method: 'POST', url: '/api/v1/ident/sesion' });
    expect(post.request.body).toEqual({ correo: 'ana@amason.es', contrasena: 'una-clave-larga', tipo: 'web', mantener: false, equipo: expect.any(String) });
    expect(post.request.withCredentials).toBe(true);
    expect(post.request.headers.has('Authorization')).toBe(false);
    post.flush({ usuario: { id: '9', nombre_visible: 'Ana' }, debe_cambiar_contrasena: false, expira_en: '2026-12-13T20:00:00Z' });

    ctrl.expectOne({ method: 'GET', url: '/api/v1/ident/sesion' }).flush({
      usuario: { id: '9', nombre_visible: 'Ana' }, correo: 'ana@amason.es', es_superadministrador: false, debe_cambiar_contrasena: false,
      roles: [{ rol: 'JEFE_DEPTO', departamento: 'ALM' }],
    });
    const user = await done;
    expect(user.fullName).toBe('Ana');
    expect(user.department).toBe('ALM');
    // PROVISIONAL: permisos deducidos de la matriz aprobada.
    expect(user.permissions).toContain('ident.usuarios_ver');
  });

  it('usa los permisos del servidor si GET /ident/sesion los envía', async () => {
    const done = firstValueFrom(TestBed.inject(AuthService).me());
    ctrl.expectOne('/api/v1/ident/sesion').flush({
      usuario: { id: '9', nombre_visible: 'Ana' }, correo: 'ana@amason.es', es_superadministrador: false, debe_cambiar_contrasena: false,
      roles: [{ rol: 'JEFE_DEPTO', departamento: 'ALM' }], permisos: ['correo.mi_buzon_usar'],
    });
    expect((await done).permissions).toEqual(['correo.mi_buzon_usar']);
  });

  it('los módulos simulados siguen la matriz; los del servidor, lo que envía el servidor (P-21)', () => {
    const sesion = {
      usuario: { id: '4', nombre_visible: 'Sergio' }, correo: 'sergio@amason.es', es_superadministrador: false, debe_cambiar_contrasena: false,
      roles: [{ rol: 'REPARTIDOR', departamento: 'LOG' }], permisos: ['notif.mis_avisos_ver'],
    };
    const u = toUser(sesion, ['reparto']);
    expect(u.permissions).toContain('notif.mis_avisos_ver');
    expect(u.permissions).toContain('reparto.mis_entregas_registrar');
    // correo no es simulado aquí: si el servidor no lo envía, no se enseña.
    expect(u.permissions).not.toContain('correo.mi_buzon_usar');
    expect(toUser({ ...sesion, es_superadministrador: true, permisos: [] }).permissions).toContain('ident.parametros_gestionar');
  });

  it('envía la cookie a nuestra API y nada a dominios de terceros (T-FE-N02)', async () => {
    const ours = firstValueFrom(http.get('/api/v1/ident/usuarios'));
    const req = ctrl.expectOne('/api/v1/ident/usuarios');
    expect(req.request.withCredentials).toBe(true);
    req.flush({ datos: [], pagina: 1, tam: 50, total: 0 });
    await ours;

    const other = firstValueFrom(http.get('https://otro-dominio.test/datos'));
    const ext = ctrl.expectOne('https://otro-dominio.test/datos');
    expect(ext.request.withCredentials).toBe(false);
    ext.flush({});
    await other;
  });

  it('un 401 en una petición privada cierra la sesión local y lleva al login (T-FE-N02)', async () => {
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate');
    const done = firstValueFrom(http.get('/api/v1/ident/usuarios')).catch((e: unknown) => e);
    ctrl.expectOne('/api/v1/ident/usuarios').flush({ title: 'Sin sesión', status: 401, codigo: 'no_autenticado' }, { status: 401, statusText: 'Unauthorized' });
    await done;
    expect(navigate).toHaveBeenCalledWith(['/login'], { queryParams: { sessionExpired: 1 } });
  });

  it('ADR-0009: con la sesión abierta, un 401 la cierra en la aplicación y lleva al acceso (T-FE-N02)', async () => {
    const auth = TestBed.inject(AuthService);
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    const entrar = firstValueFrom(auth.login({ email: 'ana@amason.es', password: 'una-clave-larga' }));
    ctrl.expectOne({ method: 'POST', url: '/api/v1/ident/sesion' }).flush({
      usuario: { id: '9', nombre_visible: 'Ana' }, debe_cambiar_contrasena: false, expira_en: '2026-12-13T20:00:00Z',
    });
    ctrl.expectOne({ method: 'GET', url: '/api/v1/ident/sesion' }).flush({
      usuario: { id: '9', nombre_visible: 'Ana' }, correo: 'ana@amason.es', es_superadministrador: false, debe_cambiar_contrasena: false,
      roles: [{ rol: 'JEFE_DEPTO', departamento: 'ALM' }],
    });
    await entrar;
    expect(auth.isAuthenticated()).toBe(true);

    // El servidor da la sesión por caducada a mitad de trabajo.
    const caducada = firstValueFrom(http.get('/api/v1/ident/usuarios')).catch((e: unknown) => e);
    ctrl.expectOne('/api/v1/ident/usuarios').flush({ title: 'Sin sesión', status: 401, codigo: 'no_autenticado' }, { status: 401, statusText: 'Unauthorized' });
    await caducada;
    expect(auth.isAuthenticated()).toBe(false);
    expect(auth.user()).toBeNull();
    expect(navigate).toHaveBeenCalledWith(['/login'], { queryParams: { sessionExpired: 1 } });
  });

  it('un 401 en GET /ident/sesion no redirige: solo significa «sin sesión» (T-FE-N02)', async () => {
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate');
    const done = firstValueFrom(TestBed.inject(AuthService).restoreSession());
    ctrl.expectOne('/api/v1/modulos').flush([{ codigo: 'ident', nombre: 'Identidad', version: '0.1.0' }]);
    await Promise.resolve();
    ctrl.expectOne('/api/v1/ident/sesion').flush({ status: 401, codigo: 'no_autenticado' }, { status: 401, statusText: 'Unauthorized' });
    expect(await done).toBe(false);
    expect(navigate).not.toHaveBeenCalled();
    // Con solo `ident` activo, el correo no se ofrece aunque se tenga el permiso.
    expect(TestBed.inject(AuthService).isModuleActive('correo')).toBe(false);
  });
});
