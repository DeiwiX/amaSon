import { texto } from '../../core/contenidos/contenidos';

/**
 * Textos de la pantalla de acceso y de los avisos por espacios en la contraseña (RF-139, RN-27, ADR-0012).
 * Se leen de `/api/v1/contenidos`; estos son la copia de respaldo. Los cinco primeros coinciden con lo que
 * siembra la migración `backend/modulos/ident/migraciones/20261214113710_ident_contenidos_acceso.sql`.
 * [PROVISIONAL · RF-139] Los avisos por espacios todavía no están sembrados en el servidor.
 */
export const TEXTOS_ACCESO = {
  'acceso.titulo': 'Entrar en amaSón',
  'acceso.campo_usuario': 'Correo corporativo',
  'acceso.campo_clave': 'Contraseña',
  'acceso.boton_entrar': 'Entrar',
  'acceso.error_credenciales': 'El usuario o la contraseña no son correctos.',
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
} as const;

export type ClaveAcceso = keyof typeof TEXTOS_ACCESO;
export const ta = (k: ClaveAcceso): string => texto(k, TEXTOS_ACCESO[k]);

/** La contraseña empieza o acaba en espacio (ADR-0009: el servidor la compara tal cual, sin recortarla). */
export const tieneEspaciosEnLosExtremos = (clave: string): boolean => clave !== clave.trim();
