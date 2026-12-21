import { conContenidos } from '../../core/contenidos/contenidos';

/**
 * Textos de la pantalla de tipos de impuesto, con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_IMPUESTOS = conContenidos({
  'impuestos.titulo': 'Tipos de impuesto',
  'impuestos.subtitulo': 'Los porcentajes que se pueden poner en los artículos. Un porcentaje no se cambia: se da de alta otro tipo y se cierra el anterior.',
  'impuestos.nuevo': 'Nuevo tipo',
  'impuestos.solo_vigentes': 'Solo los vigentes hoy',
  'impuestos.total': 'tipos de impuesto',
  'impuestos.vacio': 'No hay tipos de impuesto.',
  'impuestos.col_codigo': 'Código',
  'impuestos.col_nombre': 'Nombre',
  'impuestos.col_porcentaje': 'Porcentaje',
  'impuestos.col_desde': 'Vigente desde',
  'impuestos.col_hasta': 'Vigente hasta',
  'impuestos.col_estado': 'Estado',
  'impuestos.vigente': 'Vigente',
  'impuestos.cerrado': 'Cerrado',
  'impuestos.futuro': 'Futuro',
  'impuestos.sin_fin': 'Sin fin',
  'impuestos.modificar': 'Modificar',
  'impuestos.cerrar_hoy': 'Cerrar hoy',
  'impuestos.cerrar_hoy_ayuda': 'Hoy será su último día de vigencia: desde mañana no se podrá poner en artículos nuevos.',
  'impuestos.guardar': 'Guardar',
  'impuestos.cancelar': 'Cancelar',
  'impuestos.quitar_fin': 'Quitar el fin de la vigencia',
  'impuestos.ayuda_codigo': 'Letras sin tilde, cifras o guion bajo, por ejemplo IVA5',
  'impuestos.ayuda_porcentaje': 'Para cambiar el porcentaje, da de alta un tipo nuevo y cierra este.',
  'impuestos.creado': 'Tipo de impuesto creado.',
  'impuestos.guardado': 'Guardado.',
  'impuestos.duplicado': 'Ya existe un tipo con ese código.',
  'impuestos.solo_lectura': 'Solo Administración y Contabilidad pueden dar de alta o cambiar tipos de impuesto.',
} as const);

export type ClaveImpuestos = keyof typeof TEXTOS_IMPUESTOS;
