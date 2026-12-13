import { HttpClient } from '@angular/common/http';
import { Injectable, computed, inject, signal } from '@angular/core';
import { Observable, catchError, finalize, map, of, shareReplay, tap, throwError } from 'rxjs';
import { API_CONFIG, apiUrl } from '../api/api-config';
import {
  AccessRequest,
  AccessRequestReceipt,
  AuthSession,
  LoginRequest,
  User,
} from './auth.models';
import { TokenStore } from './token.store';

/** Rutas de auth que no llevan token ni deben disparar un refresco al dar 401. */
export const PUBLIC_AUTH_PATHS = [
  '/auth/login',
  '/auth/refresh',
  '/auth/access-requests',
  '/auth/password-recovery',
];

/** Rutas públicas por prefijo (no llevan token ni disparan refresco). */
export const PUBLIC_PATH_PREFIXES = ['/packages/', '/tracking/'];

@Injectable({ providedIn: 'root' })
export class AuthService {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private readonly tokens = inject(TokenStore);

  private readonly currentUser = signal<User | null>(null);
  private refreshInFlight: Observable<string> | null = null;
  /** Sube con cada sesión nueva; evita que un refresco antiguo que falla borre una sesión reciente. */
  private sessionVersion = 0;

  readonly user = this.currentUser.asReadonly();
  readonly isAuthenticated = computed(() => this.currentUser() !== null);

  login(request: LoginRequest): Observable<User> {
    return this.http
      .post<AuthSession>(apiUrl(this.config, '/auth/login'), request, { withCredentials: true })
      .pipe(
        tap((session) => {
          this.applySession(session);
          // Un refresco que arrancó antes del login ya no sirve: el siguiente 401 pedirá uno nuevo.
          this.refreshInFlight = null;
        }),
        map((session) => session.user),
      );
  }

  /**
   * Pide un token nuevo con la cookie de refresco. Si varias peticiones reciben
   * 401 a la vez, todas esperan al MISMO refresco en lugar de lanzar uno cada una.
   */
  refresh(): Observable<string> {
    if (!this.refreshInFlight) {
      const startedAt = this.sessionVersion;
      this.refreshInFlight = this.http
        .post<AuthSession>(apiUrl(this.config, '/auth/refresh'), null, { withCredentials: true })
        .pipe(
          tap((session) => this.applySession(session)),
          map((session) => session.accessToken),
          catchError((err: unknown) => {
            // Si mientras tanto se inició sesión (login), no la borres.
            if (this.sessionVersion === startedAt) this.clearSession();
            return throwError(() => err);
          }),
          finalize(() => (this.refreshInFlight = null)),
          shareReplay({ bufferSize: 1, refCount: false }),
        );
    }
    return this.refreshInFlight;
  }

  /** Al arrancar la app: si hay cookie de refresco válida, recupera la sesión sin pedir login. */
  restoreSession(): Observable<boolean> {
    return this.refresh().pipe(
      map(() => true),
      catchError(() => of(false)),
    );
  }

  logout(): Observable<void> {
    return this.http
      .post<void>(apiUrl(this.config, '/auth/logout'), null, { withCredentials: true })
      .pipe(
        catchError(() => of(undefined)),
        finalize(() => this.clearSession()),
        map(() => undefined),
      );
  }

  me(): Observable<User> {
    return this.http
      .get<User>(apiUrl(this.config, '/auth/me'))
      .pipe(tap((user) => this.currentUser.set(user)));
  }

  requestAccess(request: AccessRequest): Observable<AccessRequestReceipt> {
    return this.http.post<AccessRequestReceipt>(apiUrl(this.config, '/auth/access-requests'), request);
  }

  recoverPassword(email: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, '/auth/password-recovery'), { email });
  }

  hasPermission(permission: string): boolean {
    return this.currentUser()?.permissions.includes(permission) ?? false;
  }

  /** Pantalla de inicio según los permisos: el correo si lo tiene; si no, su panel. */
  homeUrl(): string {
    if (!this.isAuthenticated()) return '/paquete';
    return this.hasPermission('correo.consultar') ? '/correo' : '/panel';
  }

  /** Borra la sesión local sin llamar al servidor (p. ej. cuando el refresco falla). */
  clearSession(): void {
    this.tokens.clear();
    this.currentUser.set(null);
  }

  private applySession(session: AuthSession): void {
    this.sessionVersion++;
    this.tokens.set(session.accessToken, session.expiresIn);
    this.currentUser.set(session.user);
  }
}
