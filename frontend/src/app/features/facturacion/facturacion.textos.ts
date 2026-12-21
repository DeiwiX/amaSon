import { conContenidos } from '../../core/contenidos/contenidos';
import { toApiError } from '../../core/api/api-error';
import type { EstadoAlbaran, EstadoPago, OrigenFactura, TipoFactura } from './facturacion.api';

/**
 * Textos de «Facturación» y «Mis facturas», con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_FACTURACION = conContenidos({
  'facturacion.titulo': 'Facturación',
  'facturacion.aviso':
    'Las facturas al contado salen solas al cobrar el pedido. Los cobros de clientes con pagos acumulados o a plazos ' +
    'se registran a cuenta y se facturan al vencer el periodo (un mes, salvo que se acuerde otro). ' +
    'Para corregir una factura emitida, se emite una rectificativa.',
  'facturacion.pestana_facturas': 'Facturas',
  'facturacion.pestana_albaranes': 'Albaranes',
  'facturacion.pestana_cobros': 'Cobros',
  'facturacion.pestana_iva': 'IVA',
  'facturacion.cierre': 'Facturar periodos vencidos',
  'facturacion.cierre_ayuda': 'El servidor lo hace solo cada hora; este botón lo adelanta.',
  'facturacion.vacio_facturas': 'No hay facturas con esos filtros.',
  'facturacion.vacio_albaranes': 'No hay albaranes con esos filtros.',
  'facturacion.vacio_cobros': 'Todavía no hay cobros.',
  'facturacion.vacio_iva': 'No hay facturas emitidas ese año.',
  'facturacion.rectificar': 'Rectificar',
  'facturacion.rectificar_ayuda':
    'Se emite una factura rectificativa de la serie R por el importe completo, en negativo. La original queda como estaba.',
  'facturacion.descargar': 'Descargar PDF',
  'facturacion.cobrar': 'Cobrar lo pendiente',
  'facturacion.cobro_a_cuenta': 'Cobro registrado. Se facturará al cierre del periodo.',
  'mis_facturas.titulo': 'Mis facturas',
  'mis_facturas.aviso': 'Tus facturas, de la más reciente a la más antigua. Puedes descargarlas en PDF.',
  'mis_facturas.vacio': 'Todavía no tienes facturas.',
  'mis_facturas.pagar': 'Pagar ahora',
  'mis_facturas.pago_ficticio': 'Pago de prueba: no se cobra nada de verdad.',
} as const);

export type ClaveFacturacion = keyof typeof TEXTOS_FACTURACION;
export const tf = (k: ClaveFacturacion): string => TEXTOS_FACTURACION[k];

export const ESTADOS_PAGO: Record<EstadoPago, string> = {
  pendiente: 'Pendiente',
  parcial: 'Cobro parcial',
  pagada: 'Pagada',
  vencida: 'Vencida',
  reembolsada: 'Reembolsada',
  anulada: 'Anulada',
};

export const TIPOS_FACTURA: Record<TipoFactura, string> = {
  ordinaria: 'Ordinaria',
  rectificativa: 'Rectificativa',
};

export const ORIGENES: Record<OrigenFactura, string> = {
  automatica: 'Automática',
  manual: 'Manual',
  solicitud_cliente: 'A petición del cliente',
};

export const ESTADOS_ALBARAN: Record<EstadoAlbaran, string> = {
  emitido: 'Emitido',
  entregado: 'Entregado',
  anulado: 'Anulado',
};

export const MODALIDADES: Record<string, string> = {
  efectivo: 'Efectivo',
  tarjeta: 'Tarjeta',
  acumulado: 'Pagos acumulados',
  plazos: 'A plazos',
  por_envio: 'Por envío',
};

/** 2026-12-16 → 16/12/2026 */
export function fecha(iso: string | null | undefined): string {
  if (!iso) return '';
  const [a, m, d] = iso.slice(0, 10).split('-');
  return d && m && a ? `${d}/${m}/${a}` : iso;
}

/** 21 → «21 %» */
export function porcentaje(n: number): string {
  return `${n.toLocaleString('es-ES')} %`;
}

/** Nombre de cada campo en los mensajes de error del servidor. */
const NOMBRES_CAMPO: Record<string, string> = {
  motivo: 'Motivo', modalidad: 'Forma de pago', importe_cent: 'Importe', tam: 'Tamaño de página', pagina: 'Página',
  desde: 'Desde', hasta: 'Hasta', anio: 'Año', estado_pago: 'Estado', tipo: 'Tipo', cliente_id: 'Cliente',
};

/** Mensaje de error para la pantalla (con el campo, si el servidor lo nombra). */
export function errorFacturacion(e: unknown): string {
  const err = toApiError(e);
  const campo = Object.keys(err.fieldErrors)[0];
  if (!campo) return err.detail || err.title;
  const msg = err.fieldErrors[campo][0].replace(/^dato no válido en «[^»]*»:\s*/, '');
  return `${NOMBRES_CAMPO[campo] ?? campo}: ${msg}`;
}
