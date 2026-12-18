import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { ApiError } from '../../../core/api/api-error';
import { provideApi } from '../../../core/api/provide-api';
import { MailApi } from './mail.api';

const settle = () => new Promise((r) => setTimeout(r, 0));
const mensaje = {
  id: '7', hilo: 'h7', saliente: false, de: { correo: 'ana@amason.es', nombre: 'Ana' }, para: [{ correo: 'yo@amason.es', nombre: null }],
  cc: [], asunto: 'Hola', extracto: 'Qué tal', momento: '2026-12-13T10:00:00Z', carpeta: 'entrada', leido: false, destacado: true,
};

/** Con el módulo `correo` real en el servidor, MailApi habla con /api/v1/correo. */
describe('Correo contra el módulo real del servidor', () => {
  let ctrl: HttpTestingController;
  let api: MailApi;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: null }), provideHttpClientTesting()],
    });
    ctrl = TestBed.inject(HttpTestingController);
    ctrl.match('/api/v1/modulos').forEach((r) =>
      r.flush([{ codigo: 'ident', nombre: 'Identidad', version: '0.1.0' }, { codigo: 'correo', nombre: 'Correo', version: '0.1.0' }]),
    );
    await settle();
    ctrl.match('/api/v1/ident/sesion').forEach((r) => r.flush({ codigo: 'no_autenticado' }, { status: 401, statusText: 'Unauthorized' }));
    await settle();
    api = TestBed.inject(MailApi);
  });

  // La carga de textos e imágenes al arrancar (RF-139) no es lo que se prueba aquí.
  afterEach(() => {
    ctrl.match((r) => r.url.includes('/contenidos')).forEach((r) => r.flush({ idioma: 'es', textos: {}, imagenes: {} }));
    ctrl.verify();
  });

  it('lista la bandeja de entrada con los nombres del servidor traducidos', async () => {
    const done = firstValueFrom(api.list({ folder: 'inbox', q: 'hola', unreadOnly: true, pageSize: 20 }));
    const req = ctrl.expectOne((r) => r.url === '/api/v1/correo/mensajes');
    expect(req.request.params.get('carpeta')).toBe('entrada');
    expect(req.request.params.get('buscar')).toBe('hola');
    expect(req.request.params.get('no_leidos')).toBe('true');
    req.flush({ datos: [mensaje], pagina: 1, tam: 20, total: 1 });
    const page = await done;
    expect(page.total).toBe(1);
    expect(page.items[0]).toMatchObject({ id: '7', threadId: 'h7', folderId: 'inbox', subject: 'Hola', isStarred: true, from: { name: 'Ana', email: 'ana@amason.es' } });
  });

  it('envía con los campos del servidor y devuelve el correo enviado', async () => {
    const done = firstValueFrom(api.send({ to: ['ana@amason.es'], subject: 'Re', bodyText: 'Texto', inReplyTo: '7' }));
    const post = ctrl.expectOne({ method: 'POST', url: '/api/v1/correo/mensajes' });
    expect(post.request.body).toEqual({ para: ['ana@amason.es'], cc: [], asunto: 'Re', cuerpo: 'Texto', responde_a: '7' });
    post.flush({ id: '8' }, { status: 201, statusText: 'Created' });
    await settle();
    ctrl.expectOne('/api/v1/correo/mensajes/8').flush({ ...mensaje, id: '8', carpeta: 'enviados', cuerpo: 'Texto' });
    const m = await done;
    expect(m.folderId).toBe('sent');
    expect(m.bodyText).toBe('Texto');
  });

  it('mover a la papelera usa DELETE y los borradores dan un error claro', async () => {
    const done = firstValueFrom(api.batch(['7'], 'trash'));
    ctrl.expectOne({ method: 'DELETE', url: '/api/v1/correo/mensajes/7' }).flush(null, { status: 204, statusText: 'No Content' });
    await done;
    const err = (await firstValueFrom(api.createDraft({ subject: 'x' })).catch((e: unknown) => e)) as ApiError;
    expect(err.status).toBe(501);
  });
});

/**
 * Si al arrancar no se pudo leer /modulos (el servidor aún no estaba listo), el correo no debe irse a
 * las rutas simuladas /mail/*, que el servidor no tiene («no encontrado: ruta» en una cuenta nueva).
 */
describe('Correo con los módulos sin leer al arrancar', () => {
  let ctrl: HttpTestingController;
  let api: MailApi;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: null }), provideHttpClientTesting()],
    });
    ctrl = TestBed.inject(HttpTestingController);
    ctrl.match('/api/v1/modulos').forEach((r) => r.error(new ProgressEvent('error'), { status: 0, statusText: 'Unknown Error' }));
    await settle();
    ctrl.match('/api/v1/ident/sesion').forEach((r) => r.flush({ codigo: 'no_autenticado' }, { status: 401, statusText: 'Unauthorized' }));
    await settle();
    ctrl.match((r) => r.url.includes('/contenidos')).forEach((r) => r.flush({ idioma: 'es', textos: {}, imagenes: {} }));
    api = TestBed.inject(MailApi);
  });

  afterEach(() => ctrl.verify());

  it('pide la bandeja al módulo real y una bandeja vacía no es un error', async () => {
    const done = firstValueFrom(api.list({ folder: 'inbox', pageSize: 20 }));
    ctrl.expectOne((r) => r.url === '/api/v1/correo/mensajes').flush({ datos: [], pagina: 1, tam: 20, total: 0 });
    const page = await done;
    expect(page.total).toBe(0);
    expect(page.items).toEqual([]);
  });
});
