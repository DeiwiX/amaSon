import { texto } from '../core/contenidos/contenidos';

/**
 * Textos de la campana de avisos y de los avisos críticos (RF-139, RN-27, ADR-0012). Se leen de
 * `/api/v1/contenidos`; estos son la copia de respaldo. Los textos de cada aviso (`titulo`, `cuerpo`)
 * ya vienen resueltos del servidor.
 * [PROVISIONAL · RF-139] Falta sembrar estas claves en la base de datos (`docs/guia-modulos.md` §7).
 */
export const TEXTOS_AVISOS = {
  'avisos.campana': 'Avisos',
  'avisos.campana_sin_leer': 'Avisos: {n} sin leer',
  'avisos.titulo': 'Avisos',
  'avisos.marcar_todos': 'Marcar todos como leídos',
  'avisos.vacio': 'No tienes avisos.',
  'avisos.cargando': 'Cargando…',
  'avisos.confirmar': 'Confirmar que lo he visto',
  'avisos.confirmado': 'Confirmado',
  'avisos.cerrar': 'Cerrar',
  'avisos.ver': 'Ver',
  'avisos.critico': 'Aviso importante',
  'avisos.sin_directo': 'Sin conexión en directo: se comprueba cada poco.',
} as const;

export type ClaveAvisos = keyof typeof TEXTOS_AVISOS;
export const tav = (k: ClaveAvisos, datos?: Record<string, string | number>): string => texto(k, TEXTOS_AVISOS[k], datos);
