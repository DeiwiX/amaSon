import { HttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { AuthService } from '../auth/auth.service';
import { API_CONFIG } from './api-config';
import { provideApi } from './provide-api';
import {
  ServidorConectado,
  direccionPublicada,
  leerToken,
  normalizarDireccion,
} from './servidor-conectado';

const TUNEL = 'https://abc-def.trycloudflare.com';
const GIST = 'https://api.github.com/gists/123';

/** fetch falso: conexion.local.json apunta al gist, el gist publica el túnel y responden los servidores indicados. */
function fetchFalso(vivos: string[], publicada: string | null = TUNEL) {
  return vi.fn(async (url: string) => {
    const json = (cuerpo: unknown, status = 200) =>
      new Response(JSON.stringify(cuerpo), { status });
    if (url === 'conexion.local.json')
      return publicada ? json({ descubrimiento: GIST }) : new Response('', { status: 404 });
    if (url === GIST)
      return json({
        url: GIST,
        files: { 'servidor.json': { content: JSON.stringify({ url: publicada }) } },
      });
    const base = url.replace(/\/api\/v1\/salud$/, '');
    if (vivos.includes(base)) return json({ estado: 'ok', version: '0.1.0', bd: 'ok' });
    throw new TypeError('Failed to fetch');
  });
}

describe('servidor de los ejecutables conectados (ADR-0014)', () => {
  beforeEach(() => localStorage.clear());
  afterEach(() => vi.unstubAllGlobals());

  it('normaliza la dirección escrita a mano', () => {
    expect(normalizarDireccion(' https://abc.trycloudflare.com/ ')).toBe(
      'https://abc.trycloudflare.com',
    );
    expect(normalizarDireccion('192.168.1.20:8080')).toBe('http://192.168.1.20:8080');
    expect(normalizarDireccion('http://127.0.0.1:8080/api/v1')).toBe('http://127.0.0.1:8080');
    expect(normalizarDireccion('')).toBeNull();
    expect(normalizarDireccion('http://')).toBeNull();
  });

  it('lee la dirección publicada en un gist o en un JSON simple', () => {
    expect(
      direccionPublicada({ files: { 'servidor.json': { content: `{"url":"${TUNEL}/"}` } } }),
    ).toBe(TUNEL);
    expect(direccionPublicada({ url: TUNEL })).toBe(TUNEL);
    // La API de gists trae también su propio `url`: manda el contenido de servidor.json.
    expect(
      direccionPublicada({
        url: GIST,
        files: { 'servidor.json': { content: JSON.stringify({ url: TUNEL }) } },
      }),
    ).toBe(TUNEL);
    expect(direccionPublicada({ url: GIST, files: {} })).toBeNull();
    expect(
      direccionPublicada({ files: { 'servidor.json': { content: 'no es json' } } }),
    ).toBeNull();
    expect(direccionPublicada(null)).toBeNull();
  });

  describe('búsqueda al arrancar', () => {
    let servidor: ServidorConectado;
    beforeEach(() => {
      TestBed.configureTestingModule({
        providers: [
          { provide: API_CONFIG, useFactory: () => ({ baseUrl: 'http://127.0.0.1:8080/api/v1' }) },
        ],
      });
      servidor = TestBed.inject(ServidorConectado);
    });

    it('usa la dirección publicada del túnel', async () => {
      vi.stubGlobal('fetch', fetchFalso([TUNEL]));
      expect(await servidor.descubrir()).toBe(true);
      expect(servidor.direccion()).toBe(TUNEL);
      expect(TestBed.inject(API_CONFIG).baseUrl).toBe(`${TUNEL}/api/v1`);
      expect(servidor.estado()).toBe('conectado');
    });

    it('la escrita a mano va primero; si no responde, sigue con las demás', async () => {
      servidor.fijarManual('http://192.168.1.20:8080');
      vi.stubGlobal('fetch', fetchFalso(['http://192.168.1.20:8080', TUNEL]));
      await servidor.descubrir();
      expect(servidor.direccion()).toBe('http://192.168.1.20:8080');

      vi.stubGlobal('fetch', fetchFalso([TUNEL]));
      await servidor.descubrir();
      expect(servidor.direccion()).toBe(TUNEL);
    });

    it('sin publicación, prueba el propio equipo; si nada responde, lo dice', async () => {
      vi.stubGlobal('fetch', fetchFalso(['http://127.0.0.1:8080'], null));
      expect(await servidor.descubrir()).toBe(true);
      expect(servidor.direccion()).toBe('http://127.0.0.1:8080');

      localStorage.clear();
      vi.stubGlobal('fetch', fetchFalso([]));
      expect(await servidor.descubrir()).toBe(false);
      expect(servidor.estado()).toBe('sin-servidor');
    });
  });

  describe('sesión por token', () => {
    let ctrl: HttpTestingController;
    const api = `${TUNEL}/api/v1`;

    beforeEach(async () => {
      vi.stubGlobal('fetch', fetchFalso([TUNEL]));
      TestBed.configureTestingModule({
        providers: [
          provideRouter([]),
          provideApi({
            production: true,
            apiBaseUrl: 'http://127.0.0.1:8080/api/v1',
            mockBackend: null,
            aplicacion: true,
          }),
          provideHttpClientTesting(),
        ],
      });
      ctrl = TestBed.inject(HttpTestingController);
      TestBed.inject(HttpClient);
      // El arranque busca el servidor (fetch) y después pide módulos y sesión al túnel.
      await TestBed.inject(ServidorConectado).descubrir();
      ctrl
        .match(`${api}/modulos`)
        .forEach((r) => r.flush([{ codigo: 'ident', nombre: 'Identidad', version: '0.1.0' }]));
      await Promise.resolve();
      ctrl
        .match(`${api}/ident/sesion`)
        .forEach((r) =>
          r.flush({ codigo: 'no_autenticado' }, { status: 401, statusText: 'Unauthorized' }),
        );
    });

    afterEach(() => ctrl.verify());

    it('pide sesión de aplicación, guarda el token y lo envía sin cookie', async () => {
      const auth = TestBed.inject(AuthService);
      const done = firstValueFrom(
        auth.login({ email: 'ana@amason.es', password: 'una-clave-larga' }),
      );
      const post = ctrl.expectOne({ method: 'POST', url: `${api}/ident/sesion` });
      expect(post.request.body).toEqual({
        correo: 'ana@amason.es',
        contrasena: 'una-clave-larga',
        tipo: 'aplicacion',
      });
      expect(post.request.withCredentials).toBe(false);
      post.flush({
        usuario: { id: '9', nombre_visible: 'Ana' },
        debe_cambiar_contrasena: false,
        expira_en: '2027-01-14T08:00:00Z',
        token: 'tok-123',
      });

      const me = ctrl.expectOne({ method: 'GET', url: `${api}/ident/sesion` });
      expect(me.request.headers.get('Authorization')).toBe('Bearer tok-123');
      me.flush({
        usuario: { id: '9', nombre_visible: 'Ana' },
        correo: 'ana@amason.es',
        es_superadministrador: false,
        debe_cambiar_contrasena: false,
        roles: [],
      });
      await done;
      expect(leerToken()).toBe('tok-123');

      auth.logout().subscribe();
      ctrl
        .expectOne({ method: 'DELETE', url: `${api}/ident/sesion` })
        .flush(null, { status: 204, statusText: 'No Content' });
      expect(leerToken()).toBeNull();
    });
  });
});
