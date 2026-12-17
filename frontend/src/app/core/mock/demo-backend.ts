import { HttpEvent, HttpInterceptorFn, HttpResponse } from '@angular/common/http';
import { inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { MockBackendSetup } from '../../../environments/environment.model';
import { API_CONFIG } from '../api/api-config';
import { AuthService } from '../auth/auth.service';
import { InfoModulo } from '../auth/ident.models';
import { MockBackend, mockResponse, problem } from './mock-backend';
import { MOCK_MODULES } from './mock-data';

/**
 * Módulos que el modo demo añade a los del servidor real si aún no los tiene. Envíos y Marketplace
 * entran para enseñar el recorrido de la compra hasta la bandeja de Logística (RL2). [PROPUESTA · RL2]
 */
const SIMULATED = MOCK_MODULES.filter((m) => ['correo', 'envios', 'reparto', 'pedidos', 'terceros', 'docs', 'marketplace', 'notif', 'catalogo', 'almacen'].includes(m.codigo));

/**
 * MODO DEMO (`npm run start:demo`): todo va al servidor real del equipo salvo lo que el backend aún
 * no tiene, que se simula en el navegador con datos ficticios:
 *   - correo interno (/mail/*, /directory/*), con el usuario que ha iniciado sesión de verdad;
 *   - envíos y Marketplace, si el servidor aún no los tiene: escaparate y compra (/marketplace/*),
 *     bandeja de órdenes (/envios/ordenes) y seguimiento público (/envios/seguimiento/{numero});
 *   - autorizar a otra persona a recibir un pedido (/seguimiento/pedidos/{numero}/autorizacion);
 *   - «Mi reparto» del repartidor (/reparto/*): ruta del día y entregas con documento y firma;
 *   - pedidos, artículos y clientes, si el servidor aún no tiene el módulo pedidos;
 *   - clientes y proveedores, si el servidor aún no tiene el módulo terceros;
 *   - la gestión documental (/docs/*), si el servidor no tiene activo el módulo docs.
 * GET /modulos devuelve los del servidor más el correo, para que el menú lo enseñe.
 * Cuando el backend tenga correo o envíos, se quita su parte de aquí y se adapta el cliente.
 * [PROVISIONAL: solo para demostraciones; nunca en producción]
 */
export const demoBackendInterceptor: HttpInterceptorFn = (req, next): Observable<HttpEvent<unknown>> => {
  const base = inject(API_CONFIG).baseUrl.replace(/\/+$/, '');
  if (!req.url.startsWith(base)) return next(req);
  const path = req.url.slice(base.length);
  const route = path.split('?')[0];
  const backend = inject(MockBackend);

  if (req.method === 'GET' && route === '/modulos') {
    return next(req).pipe(
      map((ev) => {
        if (!(ev instanceof HttpResponse)) return ev;
        const real = (ev.body as InfoModulo[] | null) ?? [];
        const extra = SIMULATED.filter((s) => !real.some((m) => m.codigo === s.codigo));
        return ev.clone({ body: [...real, ...extra] });
      }),
    );
  }

  const auth = inject(AuthService);
  // Envíos y Marketplace: al servidor en cuanto los tenga; si no, al simulado (también sus rutas públicas).
  const modulo = route.match(/^\/(envios|marketplace)\//)?.[1];
  if (modulo && !auth.isModuleSimulated(modulo)) return next(req);

  const pub = backend.handlePublic(req.method, route, req.body, new URLSearchParams(req.params.toString()));
  if (pub) return mockResponse(backend, req, pub);

  if (modulo) {
    const user = auth.user();
    if (!user) return mockResponse(backend, req, problem(401, 'No has iniciado sesión', 'no_autenticado'));
    const q = new URLSearchParams(req.params.toString());
    const res = modulo === 'envios'
      ? backend.envios.handle(req.method, route, q, req.body, user.permissions, user.fullName, user.id)
      : backend.marketplace.handle(req.method, route, req.body, user.permissions, user.id);
    return mockResponse(backend, req, res ?? problem(404, 'No se ha encontrado', 'no_encontrado'));
  }

  if (route.startsWith('/reparto')) {
    const user = inject(AuthService).user();
    if (!user) return mockResponse(backend, req, problem(401, 'No has iniciado sesión', 'no_autenticado'));
    return mockResponse(backend, req, backend.reparto.handle(req.method, route, req.body, user.permissions) ?? problem(404, 'No se ha encontrado', 'no_encontrado'));
  }

  // Pedidos y artículos: solo si el servidor aún no tiene el módulo pedidos.
  const pedidosSimulados = auth.isModuleSimulated('pedidos');
  // Clientes y proveedores: si el servidor no tiene `terceros`, o los clientes si los pedidos son
  // simulados (un pedido simulado tiene que encontrar a su cliente). [PROVISIONAL]
  const terceros = auth.isModuleSimulated('terceros') ? /^\/terceros\/(clientes|proveedores|solicitudes)(\/|$)/ : /^\/terceros\/clientes(\/|$)/;
  if ((pedidosSimulados || auth.isModuleSimulated('terceros')) && terceros.test(route)) {
    const user = auth.user();
    if (!user) return mockResponse(backend, req, problem(401, 'No has iniciado sesión', 'no_autenticado'));
    const res = backend.terceros.handle(req.method, route, new URLSearchParams(req.params.toString()), req.body, user.permissions);
    return mockResponse(backend, req, res ?? problem(404, 'No se ha encontrado', 'no_encontrado'));
  }
  // Catálogo, almacén y avisos: al simulado solo si el servidor no tiene el módulo. Los artículos van
  // también al simulado si los pedidos lo son (un pedido simulado cita artículos simulados).
  const propio = route.match(/^\/(catalogo|almacen|notif)\//)?.[1];
  if (propio && (auth.isModuleSimulated(propio) || (propio === 'catalogo' && pedidosSimulados))) {
    const user = auth.user();
    if (!user) return mockResponse(backend, req, problem(401, 'No has iniciado sesión', 'no_autenticado'));
    const q = new URLSearchParams(req.params.toString());
    const res = propio === 'catalogo' ? backend.pedidos.handle(req.method, route, q, req.body, user.permissions, user.id)
      : propio === 'almacen' ? backend.almacen.handle(req.method, route, q, req.body, user.permissions, user.id)
      : backend.notif.handle(req.method, route, q, user.permissions, user.id);
    return mockResponse(backend, req, res ?? problem(404, 'No se ha encontrado', 'no_encontrado'));
  }
  if (pedidosSimulados && /^\/pedidos(\/|$)/.test(route)) {
    const user = auth.user();
    if (!user) return mockResponse(backend, req, problem(401, 'No has iniciado sesión', 'no_autenticado'));
    const res = backend.pedidos.handle(req.method, route, new URLSearchParams(req.params.toString()), req.body, user.permissions, user.id);
    return mockResponse(backend, req, res ?? problem(404, 'No se ha encontrado', 'no_encontrado'));
  }

  // Gestión documental: solo si el servidor no tiene activo el módulo docs.
  if (auth.isModuleSimulated('docs') && route.startsWith('/docs/')) {
    const user = auth.user();
    if (!user) return mockResponse(backend, req, problem(401, 'No has iniciado sesión', 'no_autenticado'));
    const res = backend.docs.handle(req.method, route, new URLSearchParams(req.params.toString()), req.body, req.headers.get('Content-Type'), user);
    return mockResponse(backend, req, res ?? problem(404, 'No se ha encontrado', 'no_encontrado'));
  }

  if (route.startsWith('/mail') || route.startsWith('/directory')) {
    const user = inject(AuthService).user();
    if (!user) return mockResponse(backend, req, problem(401, 'No has iniciado sesión', 'no_autenticado'));
    const author = { id: user.id, fullName: user.fullName, email: user.email };
    return mockResponse(backend, req, backend.handleMail(req, path, author, user.permissions));
  }

  return next(req);
};

/** Servidor real + correo y seguimiento simulados. Lo importa solo environment.demo.ts. */
export const DEMO_SETUP: MockBackendSetup = {
  interceptor: demoBackendInterceptor,
  demoLogin: null,
  demoPackages: ['PED-2038', 'PED-2017', 'PED-2041'],
};
