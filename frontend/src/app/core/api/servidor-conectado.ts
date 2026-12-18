import { Injectable, InjectionToken, inject, signal } from '@angular/core';
import { API_CONFIG } from './api-config';
import { ServidorPropio } from './servidor-propio';

/**
 * Ejecutables conectados (ADR-0014, ADR-0016) [PROVISIONAL · PI-72]: dónde está el servidor y el
 * token de la sesión. Solo se usa con `environment.aplicacion`; la web normal sigue con la cookie.
 *
 * El servidor está en la red local, sin túneles ni servicios en la nube (requisito del cliente,
 * RNF-18). En el equipo marcado como servidor, antes se arranca el que lleva la app dentro
 * (`ServidorPropio`, ADR-0021). Al arrancar se prueban A LA VEZ las direcciones que haya y se
 * queda la que responde a GET /api/v1/salud?bd=no (sin consultar la BD remota, para que su
 * latencia no cuente); si responden varias, gana la primera de esta lista:
 *   0. en el navegador, la del propio servidor que ha servido la página (ADR-0026): la web que
 *      se abre en http://<servidor>:8080 habla con ese mismo servidor;
 *   1. la que se haya escrito a mano en la pantalla «Servidor» (/servidor);
 *   2. las del equipo del servidor (su nombre y su IP en la red local), que
 *      `npm run ejecutables` deja en `conexion.local.json` y van dentro de la app;
 *   3. la última que funcionó;
 *   4. la del entorno (127.0.0.1:8080, el propio equipo);
 *   5. si ninguna responde, recorre la red en la que está el aparato (las 254 direcciones de su
 *      subred, en el puerto del servidor, por tandas que acaban en cuanto una responde). Así da igual en qué red esté (wifi del centro, punto de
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
/** Espera por dirección. En la red local el servidor contesta en milisegundos (RNF-03). */
const ESPERA_MS = 2500;
/** Al recorrer la red: espera por dirección y cuántas a la vez. */
const ESPERA_RED_MS = 1200;
const A_LA_VEZ = 64;
/** Si responde una dirección, lo que se espera como mucho a las de más prioridad aún sin respuesta. */
const GRACIA_MS = 300;

export type EstadoServidor = 'buscando' | 'conectado' | 'sin-servidor';

export function leerToken(): string | null {
  return almacen()?.getItem(CLAVE_TOKEN) ?? almacenDeLaSesion()?.getItem(CLAVE_TOKEN) ?? null;
}

/**
 * Guarda el token de la sesión de aplicación. Con «Mantener la sesión iniciada» (RF-152) se queda en
 * el equipo; sin marcarla, solo mientras la app sigue abierta (sessionStorage): al cerrarla, se olvida.
 */
export function guardarToken(token: string | null | undefined, mantener = true): void {
  if (!token) return;
  borrarToken();
  (mantener ? almacen() : almacenDeLaSesion())?.setItem(CLAVE_TOKEN, token);
}

export function borrarToken(): void {
  almacen()?.removeItem(CLAVE_TOKEN);
  almacenDeLaSesion()?.removeItem(CLAVE_TOKEN);
}

const CLAVE_EQUIPO = 'amason.equipo';

/**
 * Identificador al azar de este equipo (o navegador), guardado en él para siempre. Va al servidor al
 * entrar: quien vuelve desde el mismo equipo sustituye su sesión anterior en lugar de quedarse fuera
 * por la regla de una persona por cuenta (RF-151, RF-152). No identifica a la persona ni al equipo
 * fuera de amaSón.
 */
export function idEquipo(): string | undefined {
  const a = almacen();
  if (!a) return undefined;
  let id = a.getItem(CLAVE_EQUIPO);
  if (!id) {
    id = globalThis.crypto?.randomUUID?.() ?? Array.from({ length: 32 }, () => Math.floor(Math.random() * 16).toString(16)).join('');
    a.setItem(CLAVE_EQUIPO, id);
  }
  return id;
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
      origenDeLaPagina(),
      this.manual(),
      ...(await this.delFichero()),
      almacen()?.getItem(CLAVE_ULTIMO) ?? null,
      this.porDefecto,
    ];
    const vistas = new Set<string>();
    for (const c of candidatas) if (c) vistas.add(c);
    // Todas a la vez: una dirección que ya no existe (otra red) no hace esperar a las demás.
    const primera = await primeraQueResponde([...vistas], ESPERA_MS);
    if (primera) {
      this.usar(primera);
      almacen()?.setItem(CLAVE_ULTIMO, primera);
      this.estado.set('conectado');
      return true;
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

/**
 * Origen de la página si la ha servido un servidor por http(s) (la web publicada en el servidor,
 * ADR-0026). Null en las apps de Tauri, cuyo origen es el de la propia app.
 */
export function origenDeLaPagina(): string | null {
  if ((globalThis as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__) return null;
  const origen = (globalThis as { location?: { origin?: string; protocol?: string } }).location;
  if (!origen?.origin || !/^https?:$/.test(origen.protocol ?? '')) return null;
  return normalizarDireccion(origen.origin);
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
    const encontrada = await primeraQueResponde(direcciones.slice(i, i + A_LA_VEZ), ESPERA_RED_MS);
    if (encontrada) return encontrada;
  }
  return null;
}

/**
 * Prueba todas las direcciones a la vez y devuelve la de más prioridad (la primera de la lista)
 * que responde, sin esperar a que fallen las demás: en cuanto responde una, se da a las de más
 * prioridad que aún no han contestado {@link GRACIA_MS} como mucho. Null si no responde ninguna.
 */
export function primeraQueResponde(direcciones: readonly string[], espera: number): Promise<string | null> {
  if (direcciones.length === 0) return Promise.resolve(null);
  const resultados: (boolean | undefined)[] = direcciones.map(() => undefined);
  return new Promise((resolver) => {
    let decidido = false;
    let gracia: ReturnType<typeof setTimeout> | undefined;
    const terminar = (direccion: string | null) => {
      if (decidido) return;
      decidido = true;
      clearTimeout(gracia);
      resolver(direccion);
    };
    /** La de más prioridad que ha respondido; con `final`, aunque haya otras sin contestar. */
    const decidir = (final: boolean) => {
      for (let i = 0; i < direcciones.length; i++) {
        if (resultados[i] === true) return terminar(direcciones[i]);
        if (resultados[i] === undefined && !final) return;
      }
      if (resultados.every((r) => r !== undefined)) terminar(null);
    };
    direcciones.forEach((d, i) =>
      responde(d, espera).then((ok) => {
        resultados[i] = ok;
        if (ok && gracia === undefined) gracia = setTimeout(() => decidir(true), GRACIA_MS);
        decidir(false);
      }),
    );
  });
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
    // bd=no: el servidor contesta sin preguntar a la BD remota (los anteriores lo ignoran).
    const r = await fetchConEspera(`${direccion}/api/v1/salud?bd=no`, { cache: 'no-store' }, espera);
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

function almacenDeLaSesion(): Storage | null {
  try {
    return globalThis.sessionStorage ?? null;
  } catch {
    return null;
  }
}
