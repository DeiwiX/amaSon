import { HttpClient, HttpErrorResponse, HttpHeaders } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { firstValueFrom } from 'rxjs';
import { API_CONFIG, apiUrl } from '../api/api-config';
import { ImagenContenido, alFaltarClave, fijarContenidos } from './contenidos';

interface RespuestaContenidos {
  idioma: string;
  textos: Record<string, string>;
  imagenes: Record<string, ImagenContenido>;
}

const CLAVE_CACHE = 'amason.contenidos';
const CLAVE_ETAG = 'amason.contenidos.etag';
/** Espera antes de avisar de las claves que faltan, para mandarlas juntas. */
const ESPERA_FALLOS_MS = 3000;

/**
 * Carga los textos e imágenes de `GET /api/v1/contenidos` (RF-139, ADR-0012) al arrancar.
 *
 * - Se guardan en el navegador con su `ETag`: la próxima vez se envía `If-None-Match` y, si no ha
 *   cambiado nada, el servidor responde 304 sin cuerpo (RNF-03).
 * - Si el servidor no responde, se usa la última copia guardada o, si no hay, el respaldo incluido
 *   en la aplicación.
 * - Las claves que la aplicación usa y el servidor no tiene se le avisan una vez por sesión con
 *   `POST /api/v1/contenidos/fallos` (RN-27).
 *
 * [PROVISIONAL · PI-113] Solo idioma `es` (RNF-16 queda preparado con el parámetro `idioma`).
 */
@Injectable({ providedIn: 'root' })
export class ContenidosService {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private readonly avisadas = new Set<string>();
  private pendientes = new Map<string, Set<string>>();
  private temporizador: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    alFaltarClave((clave) => this.anotarFalta(clave));
  }

  /** Nunca falla: en el peor caso la aplicación sigue con su copia de respaldo. */
  async cargar(): Promise<void> {
    const guardado = leerCache();
    if (guardado) this.fijar(guardado);
    const etag = guardado ? almacen()?.getItem(CLAVE_ETAG) : null;
    try {
      const res = await firstValueFrom(
        this.http.get<RespuestaContenidos>(apiUrl(this.config, '/contenidos'), {
          params: { idioma: 'es' },
          headers: etag ? new HttpHeaders({ 'If-None-Match': etag }) : undefined,
          observe: 'response',
        }),
      );
      if (res.body) {
        this.fijar(res.body);
        guardarCache(res.body, res.headers.get('ETag'));
      }
    } catch (e) {
      // 304: lo guardado sigue valiendo. Cualquier otro error: se queda lo que haya.
      if (!(e instanceof HttpErrorResponse && e.status === 304)) return;
    }
  }

  private fijar(c: RespuestaContenidos): void {
    // Un servidor sin ningún contenido (el simulado, o una base de datos sin sembrar) no cuenta:
    // se sigue con el respaldo y no se le avisa de cada clave.
    if (!Object.keys(c.textos ?? {}).length && !Object.keys(c.imagenes ?? {}).length) return;
    const imagenes: Record<string, ImagenContenido> = {};
    for (const [clave, img] of Object.entries(c.imagenes ?? {})) imagenes[clave] = { ...img, url: this.urlAbsoluta(img.url) };
    fijarContenidos(c.textos ?? {}, imagenes);
  }

  /**
   * El servidor da las imágenes con su ruta de la API (`/api/v1/contenidos/imagenes/…`). En la web
   * va en el mismo dominio; en los ejecutables conectados la API está en otro, así que se le pone delante.
   */
  private urlAbsoluta(url: string): string {
    if (/^(https?:|data:|blob:)/i.test(url)) return url;
    const m = url.match(/^\/api\/v1(\/.*)$/);
    return m ? apiUrl(this.config, m[1]) : url;
  }

  private anotarFalta(clave: string): void {
    if (this.avisadas.has(clave)) return;
    this.avisadas.add(clave);
    const pantalla = clave.split('.')[0];
    if (!this.pendientes.has(pantalla)) this.pendientes.set(pantalla, new Set());
    this.pendientes.get(pantalla)!.add(clave);
    clearTimeout(this.temporizador);
    this.temporizador = setTimeout(() => this.avisarFaltas(), ESPERA_FALLOS_MS);
  }

  private avisarFaltas(): void {
    const lotes = this.pendientes;
    this.pendientes = new Map();
    for (const [pantalla, claves] of lotes) {
      this.http
        .post(apiUrl(this.config, '/contenidos/fallos'), { pantalla, claves: [...claves], motivo: 'falta' })
        .subscribe({ error: () => undefined });
    }
  }
}

function almacen(): Storage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}

function leerCache(): RespuestaContenidos | null {
  try {
    const t = almacen()?.getItem(CLAVE_CACHE);
    return t ? (JSON.parse(t) as RespuestaContenidos) : null;
  } catch {
    return null;
  }
}

function guardarCache(c: RespuestaContenidos, etag: string | null): void {
  try {
    almacen()?.setItem(CLAVE_CACHE, JSON.stringify(c));
    if (etag) almacen()?.setItem(CLAVE_ETAG, etag);
    else almacen()?.removeItem(CLAVE_ETAG);
  } catch {
    // Sin espacio o sin almacenamiento: la próxima vez se vuelve a descargar entero.
  }
}
