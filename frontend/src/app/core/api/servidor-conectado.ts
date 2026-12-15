import { Injectable, InjectionToken, inject, signal } from '@angular/core';
import { API_CONFIG } from './api-config';

/**
 * Ejecutables conectados (ADR-0014) [PROVISIONAL · PI-72]: dónde está el servidor y el token de la
 * sesión. Solo se usa con `environment.aplicacion`; la web normal sigue con la cookie.
 *
 * Al arrancar se prueban, en este orden, las direcciones que haya y se queda la primera que
 * responde a GET /api/v1/salud:
 *   1. la que se haya escrito a mano en la pantalla «Servidor» (/servidor);
 *   2. la publicada por `despliegue/arrancar-conectado.ps1` (la del túnel de Cloudflare, que
 *      cambia cada vez), que se lee de la dirección de `conexion.local.json` (va dentro de la app);
 *   3. la última que funcionó;
 *   4. la del entorno (127.0.0.1:8080, el propio equipo).
 */

/** true si la sesión va por token (ejecutables conectados) y no por cookie. */
export const SESION_POR_TOKEN = new InjectionToken<boolean>('SESION_POR_TOKEN', {
  factory: () => false,
});

const CLAVE_TOKEN = 'amason.token';
const CLAVE_MANUAL = 'amason.servidor.manual';
const CLAVE_ULTIMO = 'amason.servidor.ultimo';
/** Fichero que se mete en la app al compilar (public/conexion.local.json, fuera del repositorio). */
const FICHERO_CONEXION = 'conexion.local.json';
const ESPERA_MS = 6000;

export type EstadoServidor = 'buscando' | 'conectado' | 'sin-servidor';

export function leerToken(): string | null {
  return almacen()?.getItem(CLAVE_TOKEN) ?? null;
}

export function guardarToken(token: string | null | undefined): void {
  if (token) almacen()?.setItem(CLAVE_TOKEN, token);
}

export function borrarToken(): void {
  almacen()?.removeItem(CLAVE_TOKEN);
}

/** Quita espacios y barras finales, y la ruta de la API si se ha pegado entera. Null si no es http(s). */
export function normalizarDireccion(texto: string): string | null {
  let t = texto
    .trim()
    .replace(/\/+$/, '')
    .replace(/\/api\/v1$/, '');
  if (!t || /^https?:$/i.test(t)) return null;
  if (!/^https?:\/\//i.test(t)) t = `http://${t}`;
  try {
    const u = new URL(t);
    return u.pathname === '/' ? u.origin : `${u.origin}${u.pathname.replace(/\/+$/, '')}`;
  } catch {
    return null;
  }
}

/**
 * Lee la dirección publicada. Admite el JSON de la API de gists de GitHub
 * (`files["servidor.json"].content`) o directamente `{"url": "…"}`.
 * Se mira antes `files`: el JSON del gist también trae un `url` (el del propio gist en la API).
 */
export function direccionPublicada(cuerpo: unknown): string | null {
  if (!cuerpo || typeof cuerpo !== 'object') return null;
  const c = cuerpo as { url?: unknown; files?: unknown };
  if (c.files && typeof c.files === 'object') {
    const contenido = (c.files as Record<string, { content?: unknown } | undefined>)[
      'servidor.json'
    ]?.content;
    if (typeof contenido !== 'string') return null;
    try {
      return direccionPublicada(JSON.parse(contenido));
    } catch {
      return null;
    }
  }
  return typeof c.url === 'string' ? normalizarDireccion(c.url) : null;
}

@Injectable({ providedIn: 'root' })
export class ServidorConectado {
  private readonly config = inject(API_CONFIG);
  private readonly porDefecto = origenDe(this.config.baseUrl);

  readonly estado = signal<EstadoServidor>('buscando');
  /** Dirección en uso (sin /api/v1). */
  readonly direccion = signal<string | null>(null);
  /** Dirección escrita a mano, si la hay. */
  readonly manual = signal<string | null>(almacen()?.getItem(CLAVE_MANUAL) ?? null);

  /** Busca el servidor y deja API_CONFIG apuntando a él. Nunca falla. */
  async descubrir(): Promise<boolean> {
    this.estado.set('buscando');
    const candidatas: (string | null)[] = [
      this.manual(),
      await this.publicada(),
      almacen()?.getItem(CLAVE_ULTIMO) ?? null,
      this.porDefecto,
    ];
    const vistas = new Set<string>();
    for (const c of candidatas) {
      if (!c || vistas.has(c)) continue;
      vistas.add(c);
      if (await responde(c)) {
        this.usar(c);
        almacen()?.setItem(CLAVE_ULTIMO, c);
        this.estado.set('conectado');
        return true;
      }
    }
    // Ninguna responde: se deja la primera para que los errores digan a dónde se intentó.
    this.usar([...vistas][0] ?? this.porDefecto);
    this.estado.set('sin-servidor');
    return false;
  }

  /** Guarda (o borra, con null) la dirección escrita a mano. */
  fijarManual(direccion: string | null): void {
    if (direccion) almacen()?.setItem(CLAVE_MANUAL, direccion);
    else almacen()?.removeItem(CLAVE_MANUAL);
    this.manual.set(direccion);
  }

  /** true si la dirección responde como servidor de amaSón. */
  probar(direccion: string): Promise<boolean> {
    return responde(direccion);
  }

  private usar(direccion: string): void {
    this.direccion.set(direccion);
    this.config.baseUrl = `${direccion}/api/v1`;
  }

  private async publicada(): Promise<string | null> {
    try {
      const fichero = await fetchConEspera(FICHERO_CONEXION);
      if (!fichero.ok) return null;
      const { descubrimiento } = (await fichero.json()) as { descubrimiento?: unknown };
      if (typeof descubrimiento !== 'string' || !descubrimiento.startsWith('https://')) return null;
      const r = await fetchConEspera(descubrimiento, {
        headers: { Accept: 'application/vnd.github+json' },
        cache: 'no-store',
      });
      return r.ok ? direccionPublicada(await r.json()) : null;
    } catch {
      return null;
    }
  }
}

async function responde(direccion: string): Promise<boolean> {
  try {
    const r = await fetchConEspera(`${direccion}/api/v1/salud`, { cache: 'no-store' });
    // 503 = el servidor responde pero la base de datos no: es el servidor, y el error se verá luego.
    if (r.status !== 200 && r.status !== 503) return false;
    const cuerpo = (await r.json()) as { version?: unknown };
    return typeof cuerpo.version === 'string';
  } catch {
    return false;
  }
}

function fetchConEspera(url: string, init: RequestInit = {}): Promise<Response> {
  return fetch(url, { ...init, signal: AbortSignal.timeout(ESPERA_MS) });
}

function origenDe(baseUrl: string): string {
  return normalizarDireccion(baseUrl) ?? 'http://127.0.0.1:8080';
}

function almacen(): Storage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}
