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
  direccionesDeLaSubred,
  direccionesDelFichero,
  leerToken,
  normalizarDireccion,
  primeraQueResponde,
} from './servidor-conectado';

const EQUIPO = 'http://servidor-amason:8080';
const IP = 'http://192.168.1.20:8080';

/** fetch falso: conexion.local.json trae las direcciones del equipo del servidor y responden las indicadas. */
function fetchFalso(vivos: string[], fichero: string[] | null = [EQUIPO, IP]) {
  return vi.fn(async (url: string) => {
    const json = (cuerpo: unknown, status = 200) =>
      new Response(JSON.stringify(cuerpo), { status });
    if (url === 'conexion.local.json')
      return fichero ? json({ servidores: fichero }) : new Response('', { status: 404 });
    const base = url.replace(/\/api\/v1\/salud(\?bd=no)?$/, '');
    if (vivos.includes(base)) return json({ estado: 'ok', version: '0.1.0', bd: 'ok' });
    throw new TypeError('Failed to fetch');
  });
}

describe('servidor de los ejecutables conectados (ADR-0014, ADR-0016)', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
  });
  afterEach(() => vi.unstubAllGlobals());

  it('normaliza la dirección escrita a mano', () => {
    expect(normalizarDireccion(' http://servidor-amason:8080/ ')).toBe(EQUIPO);
    expect(normalizarDireccion('192.168.1.20:8080')).toBe('http://192.168.1.20:8080');
    expect(normalizarDireccion('http://127.0.0.1:8080/api/v1')).toBe('http://127.0.0.1:8080');
    expect(normalizarDireccion('')).toBeNull();
    expect(normalizarDireccion('http://')).toBeNull();
  });

  it('lee las direcciones del equipo del servidor del fichero de conexión', () => {
    expect(direccionesDelFichero({ servidores: [`${EQUIPO}/`, '192.168.1.20:8080'] })).toEqual([
      EQUIPO,
      IP,
    ]);
    expect(direccionesDelFichero({ servidores: ['', 3, null] })).toEqual([]);
    // El formato antiguo (dirección de un gist) ya no se usa: nada sale a la nube.
    expect(direccionesDelFichero({ descubrimiento: 'https://api.github.com/gists/1' })).toEqual([]);
    expect(direccionesDelFichero(null)).toEqual([]);
  });

  it('calcula las direcciones de la subred de cada IP propia, sin la propia', () => {
    const lista = direccionesDeLaSubred(['10.91.254.139'], '8080');
    expect(lista).toHaveLength(253);
    expect(lista[0]).toBe('http://10.91.254.1:8080');
    expect(lista).not.toContain('http://10.91.254.139:8080');
    expect(direccionesDeLaSubred(['127.0.0.1', '169.254.3.4', 'nada', '300.1.1.1'], '8080')).toEqual([]);
  });

  it('prueba las direcciones a la vez: una que no contesta no hace esperar a las demás', async () => {
    const muerta = 'http://192.168.43.9:8080';
    vi.stubGlobal(
      'fetch',
      vi.fn((url: string, init?: RequestInit) => {
        if (url.startsWith(muerta))
          // Como una IP de otra red: no contesta hasta que vence la espera.
          return new Promise<Response>((_, rechazar) =>
            init?.signal?.addEventListener('abort', () => rechazar(new TypeError('timeout'))),
          );
        expect(url).toBe(`${IP}/api/v1/salud?bd=no`);
        return Promise.resolve(new Response(JSON.stringify({ estado: 'ok', version: '0.1.0', bd: 'sin_comprobar' })));
      }),
    );
    const inicio = Date.now();
    expect(await primeraQueResponde([muerta, IP], 5000)).toBe(IP);
    expect(Date.now() - inicio).toBeLessThan(1500);
    expect(await primeraQueResponde([], 5000)).toBeNull();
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

    it('usa la primera dirección del equipo del servidor que responde', async () => {
      vi.stubGlobal('fetch', fetchFalso([IP]));
      expect(await servidor.descubrir()).toBe(true);
      expect(servidor.direccion()).toBe(IP);
      expect(TestBed.inject(API_CONFIG).baseUrl).toBe(`${IP}/api/v1`);
      expect(servidor.estado()).toBe('conectado');
    });

    it('en la web servida por el servidor, usa ese mismo servidor antes que la escrita a mano (ADR-0026)', async () => {
      servidor.fijarManual('http://10.0.0.5:8080');
      vi.stubGlobal('location', { origin: EQUIPO, protocol: 'http:' });
      vi.stubGlobal('fetch', fetchFalso(['http://10.0.0.5:8080', EQUIPO]));
      await servidor.descubrir();
      expect(servidor.direccion()).toBe(EQUIPO);
    });

    it('la escrita a mano va primero; si no responde, sigue con las demás', async () => {
      servidor.fijarManual('http://10.0.0.5:8080');
      vi.stubGlobal('fetch', fetchFalso(['http://10.0.0.5:8080', EQUIPO]));
      await servidor.descubrir();
      expect(servidor.direccion()).toBe('http://10.0.0.5:8080');

      vi.stubGlobal('fetch', fetchFalso([EQUIPO]));
      await servidor.descubrir();
      expect(servidor.direccion()).toBe(EQUIPO);
    });

    it('sin fichero de conexión, prueba el propio equipo; si nada responde, lo dice', async () => {
      vi.stubGlobal('fetch', fetchFalso(['http://127.0.0.1:8080'], null));
      expect(await servidor.descubrir()).toBe(true);
      expect(servidor.direccion()).toBe('http://127.0.0.1:8080');

      localStorage.clear();
      vi.stubGlobal('fetch', fetchFalso([]));
      expect(await servidor.descubrir()).toBe(false);
      expect(servidor.estado()).toBe('sin-servidor');
    });

    it('si nada responde, recorre la red del aparato (punto de acceso de un móvil)', async () => {
      const enLaRed = 'http://10.91.254.139:8080';
      vi.stubGlobal('fetch', fetchFalso([enLaRed]));
      vi.stubGlobal('__TAURI_INTERNALS__', {
        invoke: vi.fn(async (orden: string) => (orden === 'direcciones_locales' ? ['10.91.254.20'] : null)),
      });
      expect(await servidor.descubrir()).toBe(true);
      expect(servidor.direccion()).toBe(enLaRed);
      expect(localStorage.getItem('amason.servidor.ultimo')).toBe(enLaRed);
    });
  });

  describe('sesión por token', () => {
    let ctrl: HttpTestingController;
    const api = `${EQUIPO}/api/v1`;

    beforeEach(async () => {
      vi.stubGlobal('fetch', fetchFalso([EQUIPO]));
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
      // El arranque busca el servidor (fetch) y después pide módulos y sesión al servidor.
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

    // La carga de textos e imágenes al arrancar (RF-139) no es lo que se prueba aquí.
  afterEach(() => {
    ctrl.match((r) => r.url.includes('/contenidos')).forEach((r) => r.flush({ idioma: 'es', textos: {}, imagenes: {} }));
    ctrl.verify();
  });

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
        mantener: false,
        equipo: expect.any(String),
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
      // Sin «Mantener la sesión iniciada», solo mientras la app sigue abierta (RF-152).
      expect(sessionStorage.getItem('amason.token')).toBe('tok-123');
      expect(localStorage.getItem('amason.token')).toBeNull();

      auth.logout().subscribe();
      ctrl
        .expectOne({ method: 'DELETE', url: `${api}/ident/sesion` })
        .flush(null, { status: 204, statusText: 'No Content' });
      expect(leerToken()).toBeNull();
    });

    it('con «Mantener la sesión iniciada» guarda el token en el equipo y manda siempre el mismo equipo', async () => {
      const auth = TestBed.inject(AuthService);
      const sesion = { usuario: { id: '9', nombre_visible: 'Ana' }, correo: 'ana@amason.es', es_superadministrador: false, debe_cambiar_contrasena: false, roles: [], permisos: [] };
      const done = firstValueFrom(auth.login({ email: 'ana@amason.es', password: 'una-clave-larga', keep: true }));
      const post = ctrl.expectOne({ method: 'POST', url: `${api}/ident/sesion` });
      expect(post.request.body.mantener).toBe(true);
      const equipo = post.request.body.equipo as string;
      expect(equipo.length).toBeGreaterThanOrEqual(16);
      post.flush({ usuario: sesion.usuario, debe_cambiar_contrasena: false, expira_en: '2027-01-14T08:00:00Z', token: 'tok-456', sesion });
      await done;
      expect(localStorage.getItem('amason.token')).toBe('tok-456');
      expect(sessionStorage.getItem('amason.token')).toBeNull();

      // El identificador del equipo no cambia de un inicio de sesión a otro.
      const otra = firstValueFrom(auth.login({ email: 'ana@amason.es', password: 'una-clave-larga' }));
      const post2 = ctrl.expectOne({ method: 'POST', url: `${api}/ident/sesion` });
      expect(post2.request.body.equipo).toBe(equipo);
      post2.flush({ usuario: sesion.usuario, debe_cambiar_contrasena: false, expira_en: '2027-01-14T08:00:00Z', token: 'tok-789', sesion });
      await otra;
      expect(localStorage.getItem('amason.token')).toBeNull();
      expect(sessionStorage.getItem('amason.token')).toBe('tok-789');
    });

    it('si el inicio de sesión ya trae roles y permisos, no los vuelve a pedir', async () => {
      const auth = TestBed.inject(AuthService);
      const done = firstValueFrom(auth.login({ email: 'ana@amason.es', password: 'una-clave-larga' }));
      ctrl.expectOne({ method: 'POST', url: `${api}/ident/sesion` }).flush({
        usuario: { id: '9', nombre_visible: 'Ana' },
        debe_cambiar_contrasena: false,
        expira_en: '2027-01-14T08:00:00Z',
        token: 'tok-456',
        sesion: {
          usuario: { id: '9', nombre_visible: 'Ana' },
          correo: 'ana@amason.es',
          es_superadministrador: false,
          debe_cambiar_contrasena: false,
          roles: [],
          permisos: ['correo.mi_buzon_usar'],
        },
      });
      const usuario = await done;
      // afterEach comprueba que no ha habido un GET /ident/sesion de más.
      expect(usuario.permissions).toContain('correo.mi_buzon_usar');
      expect(auth.user()?.email).toBe('ana@amason.es');
    });
  });
});
