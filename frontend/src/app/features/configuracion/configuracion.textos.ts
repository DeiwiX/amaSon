import { conContenidos } from '../../core/contenidos/contenidos';

/**
 * Textos de la pantalla de configuración, con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_CONFIGURACION = conContenidos({
  'configuracion.titulo': 'Configuración',
  'configuracion.subtitulo': 'Parámetros del sistema. Solo el superadministrador puede cambiarlos y cada cambio queda en la auditoría.',
  'configuracion.buscar': 'Buscar',
  'configuracion.buscar_ayuda': 'Nombre o clave del parámetro',
  'configuracion.col_parametro': 'Parámetro',
  'configuracion.col_valor': 'Valor',
  'configuracion.col_cambio': 'Último cambio',
  'configuracion.guardar': 'Guardar',
  'configuracion.deshacer': 'Deshacer',
  'configuracion.guardado': 'Guardado. Vale desde ahora.',
  'configuracion.sin_cambios': 'Valor inicial',
  'configuracion.vacio': 'No hay parámetros que coincidan.',
  'configuracion.si': 'Sí',
  'configuracion.megas': 'MB',
  'configuracion.bloqueado_pi113': 'La primera versión va en español y en euros. Se podrá cambiar cuando se decida qué idiomas y monedas habrá (PI-113).',
  'configuracion.nota_devolucion': 'Por ley, al consumidor no se le pueden dar menos de 14 días para desistir. Pendiente de asesor legal (PI-112).',
  'configuracion.nota_auditoria': 'Acordado: un año (365 días) (PI-94, RNF-13).',
} as const);

export type ClaveConfiguracion = keyof typeof TEXTOS_CONFIGURACION;

/** Título de cada grupo por el prefijo de la clave; un prefijo que no esté aquí se enseña tal cual. */
export const GRUPOS_CONFIGURACION: Record<string, string> = {
  moneda: 'General',
  ident: 'Acceso',
  contenidos: 'Textos e imágenes',
  auditoria: 'Auditoría',
  docs: 'Documentos',
  correo: 'Correo',
  stock: 'Almacén',
  almacen: 'Almacén',
  puntos: 'Puntos de recogida',
  envios: 'Envíos',
  reparto: 'Reparto',
  flota: 'Flota',
  marketplace: 'Marketplace',
  facturacion: 'Facturación',
  rrhh: 'Plantilla',
};

/**
 * [PROVISIONAL · PI-113] Parámetros que se ven pero no se cambian desde aquí mientras PI-113 siga
 * pendiente (decisión C-1 del 17 dic 2026): no hay más idiomas ni monedas y cambiarlos dejaría
 * textos sin respaldo.
 */
export const BLOQUEADOS: Record<string, ClaveConfiguracion> = {
  'moneda.defecto': 'configuracion.bloqueado_pi113',
  'contenidos.idioma_defecto': 'configuracion.bloqueado_pi113',
};

/** Notas que se enseñan junto a algunos parámetros. [PROVISIONAL] mientras sigan abiertos sus PI. */
export const NOTAS: Record<string, ClaveConfiguracion> = {
  'marketplace.plazo_devolucion_dias': 'configuracion.nota_devolucion',
  'auditoria.retencion_dias': 'configuracion.nota_auditoria',
};
