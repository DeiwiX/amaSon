import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../api/provide-api';
import { AuthService } from '../auth/auth.service';
import { MailApi } from '../../features/mail/data/mail.api';
import { TrackingApi } from '../../features/tracking/tracking.api';
import { DEMO_SETUP } from './demo-backend';
import { MockBackend } from './mock-backend';

const settle = () => new Promise((r) => setTimeout(r, 0));

/** Modo demo: ident contra el servidor real; correo y seguimiento simulados en el navegador. */
describe('Modo demo (servidor real + correo y seguimiento simulados)', () => {
  let ctrl: HttpTestingController;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: DEMO_SETUP }), provideHttpClientTesting()],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    ctrl = TestBed.inject(HttpTestingController);
    // Arranque: el servidor real solo tiene ident y no hay sesión.
    ctrl.match('/api/v1/modulos').forEach((r) => r.flush([{ codigo: 'ident', nombre: 'Identidad', version: '0.1.0' }]));
    await settle();
    ctrl.match('/api/v1/ident/sesion').forEach((r) => r.flush({ status: 401, codigo: 'no_autenticado' }, { status: 401, statusText: 'Unauthorized' }));
    await settle();
  });

  // La carga de textos e imágenes al arrancar (RF-139) no es lo que se prueba aquí.
  afterEach(() => {
    ctrl.match((r) => r.url.includes('/contenidos')).forEach((r) => r.flush({ idioma: 'es', textos: {}, imagenes: {} }));
    ctrl.verify();
  });

  it('añade los módulos que falten en el servidor, también envíos y Marketplace (RL2)', () => {
    const auth = TestBed.inject(AuthService);
    expect(auth.activeModules()).toEqual(['ident', 'correo', 'envios', 'marketplace', 'reparto', 'pedidos', 'terceros', 'docs', 'notif', 'catalogo', 'almacen']);
  });

  it('el seguimiento por número de pedido no llega al servidor', async () => {
    const t = await firstValueFrom(TestBed.inject(TrackingApi).get('PED-2038'));
    expect(t.orderNumber).toBe('PED-2038');
    ctrl.expectNone('/api/v1/envios/seguimiento/PED-2038');
  });

  it('el correo simulado usa la sesión real y no llega al servidor', async () => {
    const auth = TestBed.inject(AuthService);
    const login = firstValueFrom(auth.login({ email: 'admin@amason.test', password: 'una-clave-larga' }));
    ctrl.expectOne({ method: 'POST', url: '/api/v1/ident/sesion' }).flush({ usuario: { id: '1', nombre_visible: 'Admin' }, debe_cambiar_contrasena: false, expira_en: '2026-12-13T20:00:00Z' });
    await settle();
    ctrl.expectOne({ method: 'GET', url: '/api/v1/ident/sesion' }).flush({
      usuario: { id: '1', nombre_visible: 'Admin' }, correo: 'admin@amason.test', roles: [], es_superadministrador: true, debe_cambiar_contrasena: false,
    });
    await login;
    const mail = TestBed.inject(MailApi);
    await firstValueFrom(mail.send({ to: ['lucia.moreno@amason.es'], subject: 'Hola', bodyText: '.' }));
    const folders = await firstValueFrom(mail.folders());
    expect(folders.find((f) => f.id === 'sent')?.totalCount).toBe(1);
    ctrl.expectNone('/api/v1/mail/folders');
  });
});
