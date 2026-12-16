import { texto } from '../../core/contenidos/contenidos';

/**
 * Textos de «Mi panel» (RF-139, RN-27, ADR-0012). Se leen de `/api/v1/contenidos`; estos son la copia
 * de respaldo. Los nombres de las opciones van con las claves `modulos.<id>` y `modulos.<id>_suyo`.
 * [PROVISIONAL · RF-139] Falta sembrar estas claves en la base de datos.
 */
export const TEXTOS_PANEL = {
  'panel.hola': 'Hola, {nombre}',
  'panel.usuario': 'Usuario',
  'panel.superadmin': 'Superadministrador',
  'panel.opciones': '{n} opciones a tu alcance',
  'panel.permisos': '{n} permisos según tus roles',
  'panel.correo': 'Correo',
  'panel.correo_sin_leer': 'sin leer en tu bandeja',
  'panel.disponible': 'Disponible',
  'panel.sin_opciones': 'Tu rol todavía no tiene opciones asignadas.',
  'panel.salir': 'Cerrar sesión',
  'panel.menu_principal': 'Menú principal',
  'panel.tab_panel': 'Panel',
  'panel.tab_reparto': 'Reparto',
  'panel.tab_mi_punto': 'Mi punto',
  'panel.tab_pedidos': 'Pedidos',
  'panel.tab_correo': 'Correo',
  'panel.tab_usuarios': 'Usuarios',
  'panel.tab_salir': 'Salir',
} as const;

export type ClavePanel = keyof typeof TEXTOS_PANEL;
export const tp = (k: ClavePanel, datos?: Record<string, string | number>): string => texto(k, TEXTOS_PANEL[k], datos);
