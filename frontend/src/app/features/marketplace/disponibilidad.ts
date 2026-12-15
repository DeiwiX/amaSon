import { ArticuloEscaparate } from './marketplace.api';
import { ClaveMarketplace } from './marketplace.textos';

/** Por debajo de estas unidades se avisa de «Últimas unidades». */
const POCAS = 5;

/** Etiqueta y clase CSS de disponibilidad de un artículo del escaparate. */
export function disponibilidad(a: ArticuloEscaparate): { clave: ClaveMarketplace; clase: string } {
  if (!a.disponible || a.existencias === 0) return { clave: 'escaparate.agotado', clase: 'dispo agotado' };
  if (a.existencias !== null && a.existencias <= POCAS) return { clave: 'escaparate.ultimas', clase: 'dispo pocas' };
  return { clave: 'escaparate.disponible', clase: 'dispo' };
}

/** Precio con IVA, en céntimos, de una unidad. */
export function conIva(a: ArticuloEscaparate): number {
  return Math.round(a.precio_venta.centimos * (1 + a.porcentaje_impuesto / 100));
}
