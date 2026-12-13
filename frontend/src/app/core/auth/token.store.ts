import { Injectable, signal } from '@angular/core';

/**
 * Guarda el token de acceso SOLO en memoria (nunca en localStorage), para que un
 * script inyectado no pueda leerlo. Si se recarga la página se pierde, y la sesión
 * se recupera con POST /auth/refresh gracias a la cookie HttpOnly.
 *
 * En Tauri 2 no hay cookie de refresco fiable entre orígenes: cuando se integre,
 * esta clase tendrá una variante nativa que guarde el token de refresco en el
 * almacén seguro del sistema. El resto de la app no tendrá que cambiar.
 */
@Injectable({ providedIn: 'root' })
export class TokenStore {
  private readonly token = signal<string | null>(null);
  private expiresAt = 0;

  readonly accessToken = this.token.asReadonly();

  set(accessToken: string, expiresInSeconds: number): void {
    this.token.set(accessToken);
    this.expiresAt = Date.now() + expiresInSeconds * 1000;
  }

  clear(): void {
    this.token.set(null);
    this.expiresAt = 0;
  }

  /** true si el token caduca en menos de `marginSeconds`. */
  isExpiringSoon(marginSeconds = 30): boolean {
    return this.token() !== null && Date.now() > this.expiresAt - marginSeconds * 1000;
  }
}
