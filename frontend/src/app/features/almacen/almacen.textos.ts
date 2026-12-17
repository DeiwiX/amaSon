import { texto } from '../../core/contenidos/contenidos';
import { TipoMovimiento } from './almacen.api';

/**
 * Textos de la pantalla de almacén (RF-139, RN-27, ADR-0012). Se leen de `/api/v1/contenidos`;
 * estos son la copia de respaldo. [PROVISIONAL · RF-139] Falta sembrar estas claves en la base de datos.
 */
export const TEXTOS_ALMACEN = {
  'almacen.titulo': 'Almacén',
  'almacen.subtitulo': 'Existencias por almacén, movimientos y avisos de existencias bajas.',
  'almacen.pestana_existencias': 'Existencias',
  'almacen.pestana_movimientos': 'Movimientos',
  'almacen.pestana_alertas': 'Alertas',
  'almacen.registrar': 'Registrar movimiento',
  'almacen.buscar': 'Buscar artículo',
  'almacen.buscar_ayuda': 'Código, nombre o EAN',
  'almacen.almacen': 'Almacén',
  'almacen.todos': 'Todos',
  'almacen.solo_bajas': 'Solo con existencias bajas',
  'almacen.quitar_filtros': 'Quitar filtros',
  'almacen.col_articulo': 'Artículo',
  'almacen.col_almacen': 'Almacén',
  'almacen.col_cantidad': 'Hay',
  'almacen.col_reservada': 'Reservado',
  'almacen.col_disponible': 'Disponible',
  'almacen.col_umbral': 'Mínimo',
  'almacen.col_estado': 'Estado',
  'almacen.col_cuando': 'Cuándo',
  'almacen.col_tipo': 'Tipo',
  'almacen.col_obs': 'Observaciones',
  'almacen.bajo_minimo': 'Bajo mínimo',
  'almacen.correcto': 'Correcto',
  'almacen.lineas': 'líneas',
  'almacen.vacio': 'No hay existencias que cumplan los filtros.',
  'almacen.sin_movimientos': 'No hay movimientos.',
  'almacen.sin_alertas': 'No hay alertas abiertas.',
  'almacen.alertas_abiertas': 'Abiertas',
  'almacen.alertas_atendidas': 'Atendidas',
  'almacen.atender': 'Marcar como atendida',
  'almacen.atendida': 'Atendida',
  'almacen.quedaban': 'Quedaban {n}',
  'almacen.anterior': 'Anterior',
  'almacen.siguiente': 'Siguiente',
  'almacen.form_titulo': 'Registrar movimiento',
  'almacen.form_articulo': 'Artículo',
  'almacen.form_articulo_ayuda': 'Escribe para buscar',
  'almacen.form_tipo': 'Tipo',
  'almacen.form_cantidad': 'Cantidad',
  'almacen.form_cantidad_ajuste': 'Cantidad (en negativo para restar)',
  'almacen.form_cantidad_inventario': 'Unidades contadas',
  'almacen.form_obs': 'Observaciones',
  'almacen.form_guardar': 'Registrar',
  'almacen.form_cancelar': 'Cancelar',
  'almacen.registrado': 'Registrado: ahora hay {n}.',
  'almacen.sin_cambio': 'El recuento coincide: no hay nada que corregir.',
  'almacen.nueva_alerta': 'Ha quedado por debajo del mínimo: se ha abierto una alerta.',
  'almacen.umbral': 'Mínimo de este artículo',
  'almacen.umbral_ayuda': 'Vacío: el umbral general',
  'almacen.umbral_guardar': 'Guardar mínimo',
  'almacen.umbral_guardado': 'Mínimo guardado.',
  'almacen.nota': 'Los movimientos no se cambian ni se borran: para corregir, registra un ajuste (RNF-08).',
} as const;

export const TIPO_MOVIMIENTO_TEXTOS: Record<TipoMovimiento, string> = {
  entrada: 'Entrada',
  salida: 'Salida',
  ajuste: 'Ajuste',
  devolucion: 'Devolución',
  inventario: 'Inventario',
  merma: 'Merma',
};

export type ClaveAlmacen = keyof typeof TEXTOS_ALMACEN;
export const tal = (k: ClaveAlmacen, datos?: Record<string, string | number>): string => texto(k, TEXTOS_ALMACEN[k], datos);
/** Nombre del tipo de movimiento: clave `almacen.tipo_<tipo>`. */
export const tipoTexto = (tipo: string): string => texto(`almacen.tipo_${tipo}`, TIPO_MOVIMIENTO_TEXTOS[tipo as TipoMovimiento] ?? tipo);
