import { conContenidos } from '../../core/contenidos/contenidos';
import { OrigenStock } from './catalogo.api';

/**
 * Textos de la pantalla de artículos, con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_CATALOGO = conContenidos({
  'articulos.titulo': 'Artículos',
  'articulos.subtitulo': 'Catálogo de amaSón y dónde está la mercancía de cada artículo.',
  'articulos.buscar': 'Buscar',
  'articulos.buscar_ayuda': 'Nombre o código',
  'articulos.total': 'artículos',
  'articulos.vacio': 'No hay artículos que coincidan.',
  'articulos.col_codigo': 'Código',
  'articulos.col_nombre': 'Artículo',
  'articulos.col_estado': 'Estado',
  'articulos.col_origen': 'Dónde está la mercancía',
  'articulos.guardado': 'Guardado.',
  'articulos.nota': 'Si la tiene el vendedor, al comprarlo Logística la recoge en su proveedor preferente (provisional PI-119, PI-120).',
  'articulos.col_foto': 'Foto',
  'articulos.foto_cambiar': 'Cambiar foto',
  'articulos.foto_poner': 'Poner foto',
  'articulos.foto_quitar': 'Quitar',
  'articulos.foto_formato': 'La foto tiene que ser PNG, JPEG, WebP o SVG.',
  'articulos.foto_grande': 'La foto pesa más de 2 MB.',
  'articulos.anterior': 'Anterior',
  'articulos.siguiente': 'Siguiente',
  'articulos.existencias': 'Existencias',
  'articulos.existencias_todas': 'Todas',
  'articulos.existencias_con': 'Con unidades en almacén',
  'articulos.existencias_sin': 'Sin unidades',
  'articulos.precio_desde': 'Precio mínimo (€)',
  'articulos.precio_hasta': 'Precio máximo (€)',
  'articulos.precio_mal': 'Escribe un importe, por ejemplo 12,50',
  'articulos.quitar_filtros': 'Quitar filtros',
  'articulos.col_precio': 'Precio',
  'articulos.col_acciones': 'Acciones',
  'articulos.ordenar': 'Ordenar por',
  'articulos.nuevo': 'Nuevo artículo',
  'articulos.ver': 'Ver ficha',
  'articulos.editar': 'Editar',
  'articulos.alta_titulo': 'Nuevo artículo',
  'articulos.edicion_titulo': 'Editar artículo',
  'articulos.f_nombre': 'Nombre',
  'articulos.f_precio': 'Precio de venta sin impuestos (€)',
  'articulos.f_impuesto': 'Impuesto',
  'articulos.f_fabricante': 'Fabricante (opcional)',
  'articulos.f_elige': 'Elige…',
  'articulos.guardar': 'Guardar',
  'articulos.cancelar': 'Cancelar',
  'articulos.falta_nombre': 'Indica el nombre del artículo',
  'articulos.falta_precio': 'Indica el precio de venta',
  'articulos.precio_no_valido': 'El precio de venta no es válido: tiene que ser cero o más, con coma para los céntimos (12,50)',
  'articulos.falta_impuesto': 'Elige el tipo de impuesto',
  'articulos.creado': 'Artículo creado.',
  'articulos.ficha': 'Ficha del artículo',
  'articulos.cerrar': 'Cerrar',
  'articulos.fabricante': 'Fabricante',
  'articulos.impuesto': 'Impuesto',
  'articulos.proveedores': 'Proveedores',
  'articulos.sin_proveedores': 'Ningún proveedor sirve este artículo todavía.',
  'articulos.col_proveedor': 'Proveedor',
  'articulos.col_precio_compra': 'Precio de compra',
  'articulos.preferente': 'Preferente',
  'articulos.nota_proveedores': 'Se compra al proveedor preferente (PI-99). El precio de compra solo lo ve quien mantiene los artículos.',
} as const);

export type ClaveCatalogo = keyof typeof TEXTOS_CATALOGO;

export const ORIGEN_STOCK_TEXTOS: Record<OrigenStock, string> = {
  almacen_propio: 'En un almacén de amaSón',
  vendedor: 'La tiene el vendedor',
};
