import { HttpErrorResponse, HttpInterceptorFn, HttpRequest } from '@angular/common/http';
import { inject } from '@angular/core';
import { Router } from '@angular/router';
import { catchError, throwError } from 'rxjs';
import { API_CONFIG } from '../api/api-config';
import { SESION_POR_TOKEN, leerToken } from '../api/servidor-conectado';
import { AuthService, PUBLIC_PATH_PREFIXES, SESSION_PATHS } from './auth.service';

/**
 * Sesión por cookie (ADR-0009): no hay token que añadir ni que renovar en web.
 * 1. Las peticiones a NUESTRA API van con credenciales (la cookie amason_sesion). En los ejecutables
 *    conectados (ADR-0014) van, en cambio, con `Authorization: Bearer <token>` y sin cookie.
 * 2. Si una petición privada responde 401, la sesión ha caducado o se ha cerrado:
 *    se borra la sesión local y se lleva al login.
 * 3. Si responde 409 (`conflicto`) y el usuario tiene la contraseña inicial sin cambiar, se lleva a
 *    cambiar la contraseña, que es lo único que el servidor deja hacer hasta entonces.
 */
export const authInterceptor: HttpInterceptorFn = (req, next) => {
  const config = inject(API_CONFIG);
  if (!isApiRequest(req, config.baseUrl)) return next(req);

  const auth = inject(AuthService);
  const router = inject(Router);
  const token = inject(SESION_POR_TOKEN) ? leerToken() : null;
  const withCookie = inject(SESION_POR_TOKEN)
    ? token
      ? req.clone({ setHeaders: { Authorization: `Bearer ${token}` } })
      : req
    : req.clone({ withCredentials: true });
  if (isSessionOrPublic(req, config.baseUrl)) return next(withCookie);

  return next(withCookie).pipe(
    catchError((err: unknown) => {
      if (err instanceof HttpErrorResponse && err.status === 401) {
        auth.clearSession();
        router.navigate(['/login'], { queryParams: { sessionExpired: 1 } }).catch(() => undefined);
      }
      if (err instanceof HttpErrorResponse && err.status === 409 && auth.user()?.mustChangePassword) {
        router.navigate(['/cambiar-contrasena']).catch(() => undefined);
      }
      return throwError(() => err);
    }),
  );
};

function isApiRequest(req: HttpRequest<unknown>, baseUrl: string): boolean {
  return req.url.startsWith(baseUrl);
}

function isSessionOrPublic(req: HttpRequest<unknown>, baseUrl: string): boolean {
  const path = req.url.slice(baseUrl.replace(/\/+$/, '').length).split('?')[0];
  return (
    path === '/contenidos' ||
    path === '/contenidos/fallos' ||
    SESSION_PATHS.some((p) => path === p || path.startsWith(`${p}/`)) ||
    PUBLIC_PATH_PREFIXES.some((p) => path.startsWith(p))
  );
}
