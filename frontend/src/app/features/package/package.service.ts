import { HttpClient } from '@angular/common/http';
import { Injectable, inject, signal } from '@angular/core';
import { Observable, map, tap } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';

const STORAGE_KEY = 'amason.packageId';
/**
 * Número de pedido: 2–4 letras, guion opcional, año opcional y 4–10 cifras. Acepta el formato
 * real del backend (PED-2026-000123) y el del simulado (PED-2041). [VALIDAR]
 */
export const PACKAGE_ID_PATTERN = /^[A-Z]{2,4}-?(\d{4}-)?\d{4,10}$/;

/**
 * Paso previo al inicio de sesión: el número de pedido (seguimiento sin cuenta, RF-26, PI-70).
 * Se guarda en sessionStorage para que sobreviva a una recarga de la pantalla
 * de login, pero no al cerrar la pestaña. No es un dato secreto.
 */
@Injectable({ providedIn: 'root' })
export class PackageService {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private readonly current = signal<string | null>(read());

  readonly packageId = this.current.asReadonly();

  static normalize(raw: string): string {
    return raw.trim().toUpperCase().replace(/\s+/g, '');
  }

  /** Comprueba en el servidor que el pedido existe y, si es así, lo recuerda. */
  verify(raw: string): Observable<string> {
    const id = PackageService.normalize(raw);
    return this.http
      .get<unknown>(apiUrl(this.config, `/envios/seguimiento/${encodeURIComponent(id)}`))
      .pipe(
        tap(() => this.set(id)),
        map(() => id),
      );
  }

  clear(): void {
    this.set(null);
  }

  /** Guarda un ID que ya se ha comprobado (p. ej. al abrir /seguimiento/:id directamente). */
  remember(id: string): void {
    this.set(PackageService.normalize(id));
  }

  private set(id: string | null): void {
    this.current.set(id);
    try {
      if (id) sessionStorage.setItem(STORAGE_KEY, id);
      else sessionStorage.removeItem(STORAGE_KEY);
    } catch {
      /* almacenamiento no disponible: se queda solo en memoria */
    }
  }
}

function read(): string | null {
  try {
    return sessionStorage.getItem(STORAGE_KEY);
  } catch {
    return null;
  }
}
