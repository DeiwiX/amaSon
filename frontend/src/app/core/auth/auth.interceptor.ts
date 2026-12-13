import { HttpErrorResponse, HttpInterceptorFn, HttpRequest } from '@angular/common/http';
import { inject } from '@angular/core';
import { Router } from '@angular/router';
import { catchError, switchMap, throwError } from 'rxjs';
import { API_CONFIG } from '../api/api-config';
import { AuthService, PUBLIC_AUTH_PATHS, PUBLIC_PATH_PREFIXES } from './auth.service';
import { TokenStore } from './token.store';

/**
 * 1. Añade `Authorization: Bearer <token>` a las peticiones de NUESTRA API
 *    (nunca a dominios de terceros).
 * 2. Si el servidor responde 401, renueva el token una sola vez y repite la
 *    petición. Si la renovación falla, cierra la sesión local y lleva al login.
 */
export const authInterceptor: HttpInterceptorFn = (req, next) => {
  const config = inject(API_CONFIG);
  const tokens = inject(TokenStore);
  const auth = inject(AuthService);
  const router = inject(Router);

  if (!isApiRequest(req, config.baseUrl) || isPublicAuthRequest(req, config.baseUrl)) {
    return next(req);
  }

  const withToken = (token: string | null) =>
    token ? req.clone({ setHeaders: { Authorization: `Bearer ${token}` } }) : req;

  return next(withToken(tokens.accessToken())).pipe(
    catchError((err: unknown) => {
      if (!(err instanceof HttpErrorResponse) || err.status !== 401) {
        return throwError(() => err);
      }
      return auth.refresh().pipe(
        catchError((refreshErr: unknown) => {
          auth.clearSession();
          router.navigate(['/login'], { queryParams: { sessionExpired: 1 } }).catch(() => undefined);
          return throwError(() => refreshErr);
        }),
        switchMap((newToken) => next(withToken(newToken))),
      );
    }),
  );
};

function isApiRequest(req: HttpRequest<unknown>, baseUrl: string): boolean {
  return req.url.startsWith(baseUrl);
}

function isPublicAuthRequest(req: HttpRequest<unknown>, baseUrl: string): boolean {
  const path = req.url.slice(baseUrl.replace(/\/+$/, '').length);
  return (
    PUBLIC_AUTH_PATHS.some((p) => path === p || path.startsWith(`${p}?`)) ||
    PUBLIC_PATH_PREFIXES.some((p) => path.startsWith(p))
  );
}
