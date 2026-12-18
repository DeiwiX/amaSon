import { OrigenStock } from './catalogo.api';

/**
 * Textos de la pantalla de artículos, con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * [PROVISIONAL · RF-139] Están aquí hasta que el backend sirva /contenidos.
 */
export const TEXTOS_CATALOGO = {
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
} as const;

export type ClaveCatalogo = keyof typeof TEXTOS_CATALOGO;

export const ORIGEN_STOCK_TEXTOS: Record<OrigenStock, string> = {
  almacen_propio: 'En un almacén de amaSón',
  vendedor: 'La tiene el vendedor',
};
