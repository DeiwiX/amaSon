import { Injectable, InjectionToken, inject, signal } from '@angular/core';
import { API_CONFIG } from './api-config';
import { ServidorPropio } from './servidor-propio';

/**
 * Ejecutables conectados (ADR-0014, ADR-0016) [PROVISIONAL · PI-72]: dónde está el servidor y el
 * token de la sesión. Solo se usa con `environment.aplicacion`; la web normal sigue con la cookie.
 *
 * El servidor está en la red local, sin túneles ni servicios en la nube (requisito del cliente,
 * RNF-18). En el equipo marcado como servidor, antes se arranca el que lleva la app dentro
 * (`ServidorPropio`, ADR-0021). Al arrancar se prueban, en este orden, las direcciones que haya y se queda la primera
 * que responde a GET /api/v1/salud:
 *   1. la que se haya escrito a mano en la pantalla «Servidor» (/servidor);
 *   2. las del equipo del servidor (su nombre y su IP en la red local), que
 *      `npm run ejecutables` deja en `conexion.local.json` y van dentro de la app;
 *   3. la última que funcionó;
 *   4. la del entorno (127.0.0.1:8080, el propio equipo);
 *   5. si ninguna responde, recorre la red en la que está el aparato (las 254 direcciones de su
 *      subred, en el puerto del servidor). Así da igual en qué red esté (wifi del centro, punto de
 *      acceso de un móvil u otro): basta con que el servidor y el aparato estén en la misma.
 *      Solo en los ejecutables de escritorio y Android, que saben su propia IP (orden nativa
 *      `direcciones_locales`); la web no puede saberla.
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
const ESPERA_MS = 4000;
/** Al recorrer la red: espera por dirección y cuántas a la vez. */
const ESPERA_RED_MS = 1200;
const A_LA_VEZ = 32;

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
 * Lee las direcciones del servidor de `conexion.local.json`: `{"servidores": ["http://…", …]}`.
 * Se descarta lo que no sea una dirección http(s).
 */
export function direccionesDelFichero(cuerpo: unknown): string[] {
  if (!cuerpo || typeof cuerpo !== 'object') return [];
  const lista = (cuerpo as { servidores?: unknown }).servidores;
  if (!Array.isArray(lista)) return [];
  return lista
    .filter((d): d is string => typeof d === 'string')
    .map(normalizarDireccion)
    .filter((d): d is string => d !== null);
}

/**
 * Direcciones que hay que probar al recorrer la subred /24 de cada IP propia, en el puerto dado.
 * Se salta la propia IP y las que no son IPv4 privadas o del rango de los puntos de acceso.
 */
export function direccionesDeLaSubred(ipsPropias: readonly string[], puerto: string): string[] {
  const salida: string[] = [];
  for (const ip of ipsPropias) {
    const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(ip.trim());
    if (!m) continue;
    const [a, b, c, d] = m.slice(1).map(Number);
    if ([a, b, c, d].some((n) => n > 255) || a === 127 || (a === 169 && b === 254)) continue;
    for (let n = 1; n <= 254; n++) {
      if (n === d) continue;
      const dir = `http://${a}.${b}.${c}.${n}:${puerto}`;
      if (!salida.includes(dir)) salida.push(dir);
    }
  }
  return salida;
}

@Injectable({ providedIn: 'root' })
export class ServidorConectado {
  private readonly config = inject(API_CONFIG);
  private readonly porDefecto = origenDe(this.config.baseUrl);
  private readonly propio = inject(ServidorPropio);

  readonly estado = signal<EstadoServidor>('buscando');
  /** Dirección en uso (sin /api/v1). */
  readonly direccion = signal<string | null>(null);
  /** Dirección escrita a mano, si la hay. */
  readonly manual = signal<string | null>(almacen()?.getItem(CLAVE_MANUAL) ?? null);

  /** Busca el servidor y deja API_CONFIG apuntando a él. Nunca falla. */
  async descubrir(): Promise<boolean> {
    this.estado.set('buscando');
    // En el equipo servidor, la app arranca antes el servidor que lleva dentro (ADR-0021).
    await this.propio.arrancar();
    const candidatas: (string | null)[] = [
      this.manual(),
      ...(await this.delFichero()),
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
    // Ninguna responde: se busca en la red en la que está el aparato.
    const puerto = puertoDe([...vistas][0] ?? this.porDefecto);
    const enLaRed = await buscarEnLaRed(
      direccionesDeLaSubred(await direccionesLocales(), puerto).filter((d) => !vistas.has(d)),
    );
    if (enLaRed) {
      this.usar(enLaRed);
      almacen()?.setItem(CLAVE_ULTIMO, enLaRed);
      this.estado.set('conectado');
      return true;
    }
    // Nada responde: se deja la primera para que los errores digan a dónde se intentó.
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

  private async delFichero(): Promise<string[]> {
    try {
      const fichero = await fetchConEspera(FICHERO_CONEXION, { cache: 'no-store' });
      return fichero.ok ? direccionesDelFichero(await fichero.json()) : [];
    } catch {
      return [];
    }
  }
}

/** IP propias del aparato (orden nativa de Tauri). Vacío en la web o si falla. */
async function direccionesLocales(): Promise<string[]> {
  const tauri = (
    globalThis as {
      __TAURI_INTERNALS__?: { invoke?: (orden: string) => Promise<unknown> };
    }
  ).__TAURI_INTERNALS__;
  if (typeof tauri?.invoke !== 'function') return [];
  try {
    const ips = await tauri.invoke('direcciones_locales');
    return Array.isArray(ips) ? ips.filter((ip): ip is string => typeof ip === 'string') : [];
  } catch {
    return [];
  }
}

/** Prueba las direcciones por tandas y devuelve la primera que responde como servidor. */
async function buscarEnLaRed(direcciones: readonly string[]): Promise<string | null> {
  for (let i = 0; i < direcciones.length; i += A_LA_VEZ) {
    const tanda = direcciones.slice(i, i + A_LA_VEZ);
    const vivas = await Promise.all(tanda.map((d) => responde(d, ESPERA_RED_MS)));
    const encontrada = tanda.find((_, n) => vivas[n]);
    if (encontrada) return encontrada;
  }
  return null;
}

function puertoDe(direccion: string): string {
  try {
    const u = new URL(direccion);
    return u.port || (u.protocol === 'https:' ? '443' : '80');
  } catch {
    return '8080';
  }
}

async function responde(direccion: string, espera = ESPERA_MS): Promise<boolean> {
  try {
    const r = await fetchConEspera(`${direccion}/api/v1/salud`, { cache: 'no-store' }, espera);
    // 503 = el servidor responde pero la base de datos no: es el servidor, y el error se verá luego.
    if (r.status !== 200 && r.status !== 503) return false;
    const cuerpo = (await r.json()) as { version?: unknown };
    return typeof cuerpo.version === 'string';
  } catch {
    return false;
  }
}

function fetchConEspera(
  url: string,
  init: RequestInit = {},
  espera = ESPERA_MS,
): Promise<Response> {
  return fetch(url, { ...init, signal: AbortSignal.timeout(espera) });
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
