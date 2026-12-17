/**
 * Textos de los avisos por espacios en la contraseña, con claves `pantalla.elemento` (RF-139, RN-27,
 * ADR-0012).
 * [PROVISIONAL · RF-139] Están aquí hasta que el backend sirva /contenidos; entonces se leerán de allí
 * con las mismas claves.
 */
export const TEXTOS_ACCESO = {
  'acceso.aviso_espacios': 'Tu contraseña tiene espacios al principio o al final: comprueba que no se hayan colado al copiarla.',
  'cambio_clave.espacios': 'La nueva contraseña no puede empezar ni acabar en espacio.',
  'alta_cuenta.espacios': 'La contraseña inicial no puede empezar ni acabar en espacio.',
  'acceso.sin_cuenta': '¿Quieres comprar o enviar paquetes y aún no eres cliente?',
  'acceso.solicitar_alta': 'Solicita el alta',
} as const;

export type ClaveAcceso = keyof typeof TEXTOS_ACCESO;
export const ta = (k: ClaveAcceso): string => TEXTOS_ACCESO[k];

/** La contraseña empieza o acaba en espacio (ADR-0009: el servidor la compara tal cual, sin recortarla). */
export const tieneEspaciosEnLosExtremos = (clave: string): boolean => clave !== clave.trim();
