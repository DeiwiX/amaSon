import { HttpClient } from '@angular/common/http';
import { DestroyRef, Injectable, effect, inject } from '@angular/core';
import { Router } from '@angular/router';
import { API_CONFIG, apiUrl } from '../api/api-config';
import { toApiError } from '../api/api-error';
import { AuthService } from './auth.service';

/** Cada cuánto se avisa al servidor de que la sesión sigue en uso. */
export const INTERVALO_SESION_VIVA_MS = 60_000;

/**
 * Una sola persona por cuenta (RNF-05; parámetros `ident.sesion_unica` e
 * `ident.sesion_minutos_inactividad` del servidor). El servidor rechaza entrar desde otro equipo
 * mientras la sesión se use, y da por abandonada la que lleva unos minutos (5 por defecto) sin
 * peticiones. Mientras la aplicación está abierta con sesión, este servicio pregunta cada minuto
 * por la sesión (GET /ident/sesion) para que no se dé por abandonada aunque nadie toque nada.
 *
 * Si el servidor responde 401, la sesión ya no vale (se cerró o caducó): se lleva al login.
 */
@Injectable({ providedIn: 'root' })
export class SesionViva {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private temporizador: ReturnType<typeof setInterval> | null = null;

  constructor() {
    effect(() => {
      if (this.auth.isAuthenticated()) this.arrancar();
      else this.parar();
    });
    inject(DestroyRef).onDestroy(() => this.parar());
  }

  /** Avisa al servidor de que la sesión sigue en uso. */
  latido(): void {
    this.http.get(apiUrl(this.config, '/ident/sesion')).subscribe({
      error: (err: unknown) => {
        // Sin red no se hace nada: se reintenta en el siguiente latido.
        if (!toApiError(err).isUnauthorized || !this.auth.isAuthenticated()) return;
        this.auth.clearSession();
        this.router.navigate(['/login'], { queryParams: { sessionExpired: 1 } }).catch(() => undefined);
      },
    });
  }

  private arrancar(): void {
    if (this.temporizador !== null) return;
    this.temporizador = setInterval(() => this.latido(), INTERVALO_SESION_VIVA_MS);
  }

  private parar(): void {
    if (this.temporizador === null) return;
    clearInterval(this.temporizador);
    this.temporizador = null;
  }
}
