import { signal } from '@angular/core';

/**
 * Textos e imágenes de la aplicación por clave `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 *
 * El servidor los sirve en `GET /api/v1/contenidos`; `ContenidosService` los carga al arrancar y los
 * deja aquí. Cada pantalla pide su texto con `texto(clave, respaldo)`: si el servidor lo tiene, se usa
 * el suyo; si no ha respondido o le falta la clave, la copia de respaldo que va en la compilación
 * (los diccionarios `*.textos.ts`). Nunca se enseña la clave ni un hueco (RN-27).
 *
 * Son funciones sueltas con señales, y no un servicio, para que los diccionarios de cada pantalla
 * (`tb`, `tm`…) las usen sin inyectar nada; al leer una señal, la plantilla se repinta sola cuando
 * llegan los textos del servidor.
 */

/** Imagen pública: `url` lleva su huella en `v`, así que se puede guardar en caché sin miedo. */
export interface ImagenContenido {
  url: string;
  huella?: string;
  texto_alternativo?: string | null;
  ancho?: number | null;
  alto?: number | null;
}

/** null mientras no haya respondido el servidor (o si no responde): entonces todo sale del respaldo. */
const textosServidor = signal<Readonly<Record<string, string>> | null>(null);
const imagenesServidor = signal<Readonly<Record<string, ImagenContenido>>>({});
let alFaltar: ((clave: string) => void) | null = null;

/**
 * Texto de una clave. `respaldo` es el de la copia incluida en la aplicación; `datos` rellena los
 * marcadores `{nombre}` que lleve el texto.
 */
export function texto(clave: string, respaldo: string, datos?: Record<string, string | number>): string {
  const servidor = textosServidor();
  let valor = servidor?.[clave];
  if (valor === undefined) {
    // Solo es una falta si el servidor ya respondió y no la tiene (RN-27: se le avisa).
    if (servidor) alFaltar?.(clave);
    valor = respaldo;
  }
  return datos ? rellenar(valor, datos) : valor;
}

/** Imagen de una clave, o null si el servidor no la tiene (la pantalla usa su copia de respaldo). */
export function imagen(clave: string): ImagenContenido | null {
  return imagenesServidor()[clave] ?? null;
}

/** Sustituye los marcadores `{nombre}`; los que no tengan dato se dejan como están. */
export function rellenar(valor: string, datos: Record<string, string | number>): string {
  return valor.replace(/\{(\w+)\}/g, (m, k: string) => (k in datos ? String(datos[k]) : m));
}

/** Los fija `ContenidosService` al recibirlos del servidor (o de su copia en caché). */
export function fijarContenidos(textos: Record<string, string>, imagenes: Record<string, ImagenContenido>): void {
  textosServidor.set(textos);
  imagenesServidor.set(imagenes);
}

/** Vuelve al respaldo: lo usan las pruebas y el cierre de la aplicación. */
export function olvidarContenidos(): void {
  textosServidor.set(null);
  imagenesServidor.set({});
}

/** Quién se entera de las claves que faltan en el servidor (para avisarle, RN-27). */
export function alFaltarClave(fn: ((clave: string) => void) | null): void {
  alFaltar = fn;
}
