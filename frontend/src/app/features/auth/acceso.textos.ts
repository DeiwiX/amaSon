import { conContenidos } from '../../core/contenidos/contenidos';

/**
 * Textos de la pantalla de acceso (avisos por espacios en la contraseña y enlace para solicitar el alta), con claves `pantalla.elemento` (RF-139, RN-27,
 * ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_ACCESO = conContenidos({
  'acceso.aviso_espacios': 'Tu contraseña tiene espacios al principio o al final: comprueba que no se hayan colado al copiarla.',
  'cambio_clave.espacios': 'La nueva contraseña no puede empezar ni acabar en espacio.',
  'alta_cuenta.espacios': 'La contraseña inicial no puede empezar ni acabar en espacio.',
  'acceso.sin_cuenta': '¿Quieres comprar o enviar paquetes y aún no eres cliente?',
  'acceso.solicitar_alta': 'Solicitar el alta',
  'acceso.cerrar': 'Cerrar',
  'acceso.volver': 'Volver',
  'acceso.volver_ayuda': 'Volver a la pantalla anterior',
  'acceso.mantener': 'Mantener la sesión iniciada',
  'acceso.mantener_ayuda': 'Si no lo marcas, al cerrar la aplicación tendrás que volver a entrar. No lo marques en un equipo compartido.',
  'acceso.alta_explicacion': 'Pide el alta y administración te dará tu cuenta de cliente.',
} as const);

export type ClaveAcceso = keyof typeof TEXTOS_ACCESO;
export const ta = (k: ClaveAcceso): string => TEXTOS_ACCESO[k];

/** La contraseña empieza o acaba en espacio (ADR-0009: el servidor la compara tal cual, sin recortarla). */
export const tieneEspaciosEnLosExtremos = (clave: string): boolean => clave !== clave.trim();
