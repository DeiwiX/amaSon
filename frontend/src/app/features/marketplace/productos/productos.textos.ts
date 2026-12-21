import { conContenidos } from '../../../core/contenidos/contenidos';
import { EstadoProducto } from './productos.api';

/**
 * Textos de las pantallas de productos de clientes, con claves `pantalla.elemento` (RF-139, RN-27,
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_PRODUCTOS = conContenidos({
  'mis_productos.titulo': 'Mis productos',
  'mis_productos.subtitulo': 'Rellena la ficha de lo que quieres vender en el Marketplace. amaSón la revisa y, cuando la publica, tu producto aparece en el escaparate y Logística lo recoge en tu dirección cuando alguien lo compra.',
  'mis_productos.nuevo': 'Proponer un producto',
  'mis_productos.ficha_nueva': 'Nuevo producto',
  'mis_productos.ficha_corregir': 'Corregir el producto',
  'mis_productos.nombre': 'Nombre del producto',
  'mis_productos.descripcion': 'Descripción para el comprador',
  'mis_productos.fabricante': 'Marca o fabricante (opcional)',
  'mis_productos.ean': 'Código de barras EAN (opcional)',
  'mis_productos.precio': 'Precio sin IVA (€)',
  'mis_productos.peso': 'Peso en gramos (opcional)',
  'mis_productos.medidas': 'Medidas en milímetros: largo, ancho y alto (opcional)',
  'mis_productos.enviar': 'Enviar a revisión',
  'mis_productos.cancelar': 'Cancelar',
  'mis_productos.corregir': 'Corregir',
  'mis_productos.retirar': 'Retirar',
  'mis_productos.retirar_confirmar': '¿Seguro? Si está a la venta, dejará de verse en el Marketplace.',
  'mis_productos.enviado': 'Producto enviado. Te avisaremos cuando amaSón lo revise.',
  'mis_productos.corregido': 'Producto corregido y enviado otra vez a revisión.',
  'mis_productos.retirado': 'Producto retirado.',
  'mis_productos.vacio': 'Aún no has propuesto ningún producto.',
  'mis_productos.precio_malo': 'Escribe el precio en euros, por ejemplo 12,50.',
  'revision.titulo': 'Productos de clientes',
  'revision.subtitulo': 'Fichas que envían los clientes para vender en el Marketplace. Al publicar una, se crea el artículo en el catálogo con la mercancía en el local del cliente.',
  'revision.publicar': 'Publicar',
  'revision.rechazar': 'Rechazar',
  'revision.retirar': 'Retirar de la venta',
  'revision.impuesto': 'Impuesto',
  'revision.precio_venta': 'Precio de venta sin IVA (€)',
  'revision.precio_ayuda': 'Vacío: el que propone el cliente',
  'revision.codigo': 'Código del artículo (opcional)',
  'revision.motivo': 'Motivo para el cliente',
  'revision.publicado': 'Publicado: ya está en el escaparate.',
  'revision.rechazado': 'Rechazado. El cliente puede corregirlo y volver a enviarlo.',
  'revision.retirado_ok': 'Retirado del Marketplace.',
  'revision.vacio': 'No hay productos con ese filtro.',
  'revision.motivo_falta': 'Escribe el motivo: lo lee el cliente.',
} as const);

/** Nombre visible de cada estado. [PROVISIONAL · RF-139] */
export const ESTADOS_PRODUCTO: Record<EstadoProducto, string> = {
  pendiente: 'Pendiente de revisión',
  publicado: 'A la venta',
  rechazado: 'Rechazado',
  retirado: 'Retirado',
};
