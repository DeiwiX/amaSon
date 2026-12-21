import { conContenidos } from '../../core/contenidos/contenidos';
import { toApiError } from '../../core/api/api-error';
import type { OrigenMovimiento, TipoMovimiento, TipoUbicacion } from './almacen.api';

/**
 * Textos de la pantalla «Almacén», con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_ALMACEN = conContenidos({
  'almacen.titulo': 'Almacén',
  'almacen.subtitulo': 'Existencias de cada artículo, lo que entra y sale, y los avisos de existencias bajas.',
  'almacen.pestana_existencias': 'Existencias',
  'almacen.pestana_movimientos': 'Movimientos',
  'almacen.pestana_alertas': 'Alertas',
  'almacen.pestana_almacenes': 'Almacenes',
  'almacen.registrar': 'Registrar movimiento',
  'almacen.buscar': 'Buscar artículo',
  'almacen.buscar_ayuda': 'Código, nombre, EAN o fabricante',
  'almacen.almacen': 'Almacén',
  'almacen.todos': 'Todos',
  'almacen.solo_bajas': 'Solo bajo mínimo',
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
  'almacen.col_origen': 'Origen',
  'almacen.col_obs': 'Observaciones',
  'almacen.col_al_saltar': 'Había al saltar',
  'almacen.bajo_minimo': 'Bajo mínimo',
  'almacen.correcto': 'Correcto',
  'almacen.existencias_una': 'existencia',
  'almacen.existencias_varias': 'existencias',
  'almacen.movimientos_uno': 'movimiento',
  'almacen.movimientos_varios': 'movimientos',
  'almacen.alertas_una': 'alerta',
  'almacen.alertas_varias': 'alertas',
  'almacen.vacio': 'No hay existencias con esos filtros.',
  'almacen.sin_almacen': 'Todavía no hay ningún almacén dado de alta. Pide a tu jefe de almacén o a administración que lo den de alta.',
  'almacen.sin_movimientos': 'No hay movimientos con esos filtros.',
  'almacen.sin_alertas': 'No hay alertas con esos filtros.',
  'almacen.alertas_abiertas': 'Abiertas',
  'almacen.alertas_atendidas': 'Atendidas',
  'almacen.atender': 'Marcar como atendida',
  'almacen.atendida': 'Atendida',
  'almacen.cambiar_minimo': 'Cambiar mínimo',
  'almacen.pedir_proveedor': 'Pedir al proveedor',
  'almacen.ver_movimientos': 'Ver sus movimientos',
  'almacen.filtro_articulo': 'Solo el artículo',
  'almacen.filtro_tipo': 'Tipo',
  'almacen.cualquier_tipo': 'Cualquier tipo',
  'almacen.desde': 'Desde',
  'almacen.hasta': 'Hasta',
  'almacen.anterior': 'Anterior',
  'almacen.siguiente': 'Siguiente',
  'almacen.cargando': 'Cargando…',
  'almacen.ficha_titulo': 'Artículo',
  'almacen.form_titulo': 'Registrar movimiento',
  'almacen.form_articulo': 'Artículo',
  'almacen.form_articulo_ayuda': 'Escribe al menos dos letras para buscar',
  'almacen.form_articulo_falta': 'Elige un artículo',
  'almacen.form_tipo': 'Tipo',
  'almacen.form_cantidad': 'Unidades',
  'almacen.form_cantidad_entra': 'Unidades que entran',
  'almacen.form_cantidad_sale': 'Unidades que salen',
  'almacen.form_cantidad_ajuste': 'Ajuste (en negativo para restar)',
  'almacen.form_cantidad_inventario': 'Unidades contadas',
  'almacen.form_cantidad_falta': 'Escribe un número entero',
  'almacen.form_ubicacion': 'Ubicación (si la sabes)',
  'almacen.form_sin_ubicacion': 'Sin indicar',
  'almacen.form_obs': 'Observaciones',
  'almacen.form_guardar': 'Registrar',
  'almacen.form_cerrar': 'Cerrar',
  'almacen.form_nota': 'Un movimiento no se puede cambiar ni borrar. Si te equivocas, registra otro que lo corrija.',
  'almacen.registrado': 'Hecho. Ahora hay {n} unidades.',
  'almacen.sin_cambio': 'El recuento coincide con lo que había: no se ha apuntado nada.',
  'almacen.nueva_alerta': 'Ha quedado por debajo del mínimo: se ha abierto una alerta.',
  'almacen.umbral': 'Mínimo de este artículo',
  'almacen.umbral_actual': 'Ahora se aplica {n}.',
  'almacen.umbral_ayuda': 'Déjalo vacío para usar el mínimo general (lo cambia el superadministrador en Configuración).',
  'almacen.umbral_guardar': 'Guardar mínimo',
  'almacen.umbral_guardado': 'Mínimo guardado.',
  'almacen.umbral_falta': 'Escribe un número entero de cero o más, o déjalo vacío',
  'almacen.alerta_atendida': 'Alerta marcada como atendida.',
  'almacenes.nuevo': 'Nuevo almacén',
  'almacenes.de_alta': 'De alta',
  'almacenes.de_baja': 'De baja',
  'almacenes.todos': 'Todos',
  'almacenes.col_codigo': 'Código',
  'almacenes.col_nombre': 'Nombre',
  'almacenes.col_estado': 'Estado',
  'almacenes.vacio': 'No hay almacenes con ese estado.',
  'almacenes.ficha': 'Ficha',
  'almacenes.codigo': 'Código',
  'almacenes.codigo_ayuda': 'Letras, números, guiones y puntos; se guarda en mayúsculas. No se puede cambiar después.',
  'almacenes.nombre': 'Nombre',
  'almacenes.linea1': 'Dirección',
  'almacenes.linea2': 'Piso, nave, puerta…',
  'almacenes.codigo_postal': 'Código postal',
  'almacenes.localidad': 'Localidad',
  'almacenes.provincia': 'Provincia',
  'almacenes.dar_alta': 'Dar de alta',
  'almacenes.guardar': 'Guardar cambios',
  'almacenes.modificar': 'Modificar',
  'almacenes.cancelar': 'Cancelar',
  'almacenes.unidades': 'Unidades guardadas',
  'almacenes.alta': 'Alta',
  'almacenes.baja': 'Baja',
  'almacenes.motivo_baja': 'Motivo de la baja',
  'almacenes.dar_baja': 'Dar de baja',
  'almacenes.baja_ayuda': 'Solo se puede dar de baja un almacén vacío: antes hay que sacar o mover sus existencias. La baja se puede deshacer.',
  'almacenes.reactivar': 'Reactivar',
  'almacenes.ubicaciones': 'Ubicaciones',
  'almacenes.ubicaciones_ayuda': 'Pasillo-estante-hueco (por ejemplo A-01-03). Una ubicación que ya aparece en algún movimiento no se borra: cambia su uso.',
  'almacenes.sin_ubicaciones': 'Este almacén aún no tiene ubicaciones.',
  'almacenes.col_ubicacion': 'Ubicación',
  'almacenes.col_uso': 'Uso',
  'almacenes.col_capacidad': 'Capacidad',
  'almacenes.capacidad_ayuda': 'Vacío: sin límite',
  'almacenes.anadir_ubicacion': 'Añadir',
  'almacenes.guardar_ubicacion': 'Guardar',
  'almacenes.borrar_ubicacion': 'Borrar',
  'almacenes.creado': 'Almacén {codigo} dado de alta.',
  'almacenes.guardado': 'Almacén {codigo} guardado.',
  'almacenes.dado_baja': 'Almacén {codigo} dado de baja.',
  'almacenes.reactivado': 'Almacén {codigo} reactivado.',
  'almacenes.ubicacion_creada': 'Ubicación {codigo} añadida.',
  'almacenes.ubicacion_guardada': 'Ubicación {codigo} guardada.',
  'almacenes.ubicacion_borrada': 'Ubicación {codigo} borrada.',
  'almacenes.solo_consulta': 'Solo el jefe de almacén y administración crean y cambian almacenes y ubicaciones.',
  'almacen.nota': 'Las alertas no se cierran solas al reponer: alguien tiene que marcarlas como atendidas.',
} as const);

export type ClaveAlmacen = keyof typeof TEXTOS_ALMACEN;

/** Texto de la clave, con `{marcas}` sustituidas. */
export const tal = (k: ClaveAlmacen, datos?: Record<string, string | number>): string =>
  Object.entries(datos ?? {}).reduce((t, [m, v]) => t.replaceAll(`{${m}}`, String(v)), TEXTOS_ALMACEN[k] as string);

/** Claves `almacen.tipo_<tipo>`. */
export const TIPO_MOVIMIENTO_TEXTOS: Record<TipoMovimiento, string> = {
  entrada: 'Entrada',
  salida: 'Salida',
  ajuste: 'Ajuste',
  devolucion: 'Devolución',
  inventario: 'Inventario (recuento)',
  merma: 'Merma',
};

/** Claves `almacen.origen_<origen>`. */
export const ORIGEN_TEXTOS: Record<OrigenMovimiento, string> = {
  manual: 'A mano',
  compra: 'Compra',
  albaran: 'Albarán',
  devolucion: 'Devolución',
  inventario: 'Inventario',
};

/** Claves `almacenes.uso_<tipo>`. */
export const USO_UBICACION_TEXTOS: Record<TipoUbicacion, string> = {
  articulos: 'Artículos',
  paquetes: 'Paquetes',
  devoluciones: 'Devoluciones',
  cancelados: 'Pedidos cancelados',
  muelle: 'Muelle de carga',
};

export const tipoTexto = (tipo: string): string => TIPO_MOVIMIENTO_TEXTOS[tipo as TipoMovimiento] ?? tipo;
export const origenTexto = (origen: string): string => ORIGEN_TEXTOS[origen as OrigenMovimiento] ?? origen;

/** Etiqueta del campo cantidad según el tipo de movimiento. */
export function etiquetaCantidad(tipo: TipoMovimiento): string {
  switch (tipo) {
    case 'entrada':
    case 'devolucion':
      return tal('almacen.form_cantidad_entra');
    case 'salida':
    case 'merma':
      return tal('almacen.form_cantidad_sale');
    case 'ajuste':
      return tal('almacen.form_cantidad_ajuste');
    case 'inventario':
      return tal('almacen.form_cantidad_inventario');
  }
}

/**
 * Cuánto cambió las existencias un movimiento ya guardado. El servidor guarda siempre la variación
 * con signo (`dominio::variacion`): una salida de 5 se guarda como −5 y un recuento, como la diferencia.
 */
export function variacionDe(m: { cantidad: number }): number {
  return m.cantidad;
}

/** +5 / −3 */
export function conSigno(n: number): string {
  return n > 0 ? `+${n}` : n < 0 ? `−${Math.abs(n)}` : '0';
}

/** RFC 3339 (UTC) → «16/12/2026 08:00» en la hora local. */
export function fechaHora(iso: string | null | undefined): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const dos = (n: number) => String(n).padStart(2, '0');
  return `${dos(d.getDate())}/${dos(d.getMonth() + 1)}/${d.getFullYear()} ${dos(d.getHours())}:${dos(d.getMinutes())}`;
}

/** Mensaje de error del servidor para la pantalla y el campo que lo causa, si lo nombra. */
export function errorAlmacen(e: unknown): { campo: string | null; texto: string } {
  const err = toApiError(e);
  const campo = Object.keys(err.fieldErrors)[0] ?? null;
  if (!campo) return { campo: null, texto: err.detail || err.title };
  return { campo, texto: err.fieldErrors[campo][0] ?? err.title };
}
