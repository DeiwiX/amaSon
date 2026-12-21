import { conContenidos } from '../../core/contenidos/contenidos';
import { EstadoOrden, OrigenMercancia, TipoOrden } from './envios.api';

/**
 * Textos de las pantallas de Logística, con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 * Lenguaje de Logística: admisión, transporte, ruteo y entrega (RL2 §6.3).
 */
export const TEXTOS_LOGISTICA = conContenidos({
  'ordenes.titulo': 'Envíos',
  'ordenes.subtitulo': 'Órdenes del Marketplace y envíos directos: admisión, transporte, ruteo y entrega.',
  'ordenes.buscar': 'Buscar',
  'ordenes.buscar_ayuda': 'Orden, pedido o localidad',
  'ordenes.tipo': 'Tipo',
  'ordenes.estado': 'Estado',
  'ordenes.todos': 'Todos',
  'ordenes.quitar_filtros': 'Quitar filtros',
  'ordenes.total': 'órdenes',
  'ordenes.vacio': 'No hay órdenes de envío.',
  'ordenes.vacio_filtros': 'Ninguna orden cumple los filtros.',
  'ordenes.col_orden': 'Orden',
  'ordenes.col_pedido': 'Pedido',
  'ordenes.col_origen': 'Origen',
  'ordenes.col_destino': 'Destino',
  'ordenes.col_plazo': 'Plazo',
  'ordenes.col_estado': 'Estado',
  'ordenes.col_actualizada': 'Último cambio',
  'ordenes.anterior': 'Anterior',
  'ordenes.siguiente': 'Siguiente',
  'ordenes.nuevo_pedido': 'Nuevo pedido entre puntos',
  'ordenes.modificar_pedido': 'Modificar el pedido',
  'ordenes.eliminar_pedido': 'Eliminar el pedido',
  'ordenes.pedido_puntos_ayuda':
    'Un pedido entre puntos se recoge en el punto de origen y se lleva al de destino, que tienen que ser distintos y estar de alta. ' +
    'Sigue el mismo camino que las demás órdenes. Se puede cambiar mientras no ha salido; solo se elimina recién dado de alta (después, se cancela).',
  'ordenes.nota': 'Estados provisionales hasta validar el flujo con Logística (RL2).',
  'orden.volver': 'Volver a las órdenes',
  'orden.titulo': 'Orden de envío',
  'orden.datos': 'Datos de la orden',
  'orden.pedido': 'Pedido',
  'orden.origen': 'Origen de la mercancía',
  'orden.almacen': 'Almacén',
  'orden.destino': 'Destino',
  'orden.plazo': 'Plazo de entrega',
  'orden.historial': 'Historial',
  'orden.cambiar': 'Cambiar el estado',
  'orden.nuevo_estado': 'Nuevo estado',
  'orden.elige': 'Elige el estado',
  'orden.nota': 'Nota (opcional)',
  'orden.nota_obligatoria': 'Nota (obligatoria en una incidencia)',
  'orden.unidades': 'Unidades',
  'orden.nota_ayuda': 'Por ejemplo: sale en la ruta de la mañana',
  'orden.guardar': 'Guardar el cambio',
  'orden.guardado': 'Estado cambiado. Se avisa al comprador.',
  'orden.final': 'La orden está cerrada: ya no cambia de estado.',
  'orden.sin_permiso': 'Puedes consultar la orden, pero no cambiar su estado.',
  'orden.aviso_provisional': 'El aviso al comprador es provisional (PI-122).',
  'orden.tipo': 'Tipo',
  'orden.motivo': 'Motivo de la devolución',
  'orden.pago_vuelta': 'Envío de vuelta',
  'orden.pago_simulado': 'Pagado (sin cobro real, provisional PI-112)',
  'orden.pago_pendiente': 'Pendiente de pago: no se recoge hasta pagarlo',
  'orden.destino_devolucion': 'Vuelve a',
  'orden.recogidas': 'Dónde recoger',
  'orden.recogidas_vendedor': 'La mercancía la tiene el vendedor (provisional PI-119, PI-120).',
  'orden.recogidas_cliente': 'Se recoge en la dirección donde se entregó.',
  'orden.recogidas_directo': 'Se recoge en la dirección que dio quien contrata el envío.',
  'orden.sin_pedido': 'Sin pedido (envío directo)',
  'orden.pago_envio': 'Pago del envío',
  'orden.pago_envio_pendiente': 'Pendiente de pago: no se recoge hasta pagarlo',
  'orden.telefono': 'Teléfono',
  'orden.preparacion': 'Preparación en el almacén',
  'orden.preparar': 'Marcar los paquetes como preparados',
  'orden.preparar_ayuda': 'Cuando los paquetes estén listos para salir. La orden sigue en preparación hasta que entre en una ruta de reparto.',
  'orden.preparada': 'Paquetes preparados el',
  'orden.preparada_ok': 'Paquetes preparados. Entrarán en la próxima ruta de reparto.',
  'orden.recorrido': 'Recorrido',
} as const);

export type ClaveLogistica = keyof typeof TEXTOS_LOGISTICA;

export const ESTADO_ORDEN_TEXTOS: Record<EstadoOrden, string> = {
  recibida: 'Recibida en admisión',
  en_preparacion: 'En preparación',
  recogida_pendiente: 'Pendiente de recogida',
  recogida: 'Recogida',
  en_transito: 'En transporte',
  en_reparto: 'En reparto',
  en_punto: 'En el punto de recogida',
  entregada: 'Entregada',
  en_centro: 'En el centro logístico',
  devuelta: 'Devuelta',
  incidencia: 'Con incidencia',
  cancelada: 'Cancelada',
};

export const ORIGEN_TEXTOS: Record<OrigenMercancia, string> = {
  almacen_propio: 'Almacén propio',
  vendedor: 'Vendedor',
  cliente: 'Comprador (devolución)',
};

/** En un envío directo la mercancía la entrega quien contrata (RF-145). */
export const ORIGEN_DIRECTO_TEXTO = 'Particular o empresa (envío directo)';

export const TIPO_ORDEN_TEXTOS: Record<TipoOrden, string> = {
  entrega: 'Entrega',
  devolucion: 'Devolución',
  directo: 'Envío directo',
};
