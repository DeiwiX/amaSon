import type { ArticuloEscaparate, CompraConfirmada, MiCompra, PeticionCompra } from '../../features/marketplace/marketplace.api';
import { MockEnvios, PuntoDeEntregaMock } from './mock-envios';
import { MockResult, problem } from './mock-backend';
import { ARTICULOS, MockPedidos } from './mock-pedidos';
import { MockTerceros } from './mock-terceros';

/**
 * Marketplace simulado con el contrato del módulo `marketplace` del backend (feature/HU-18-marketplace).
 * Escaparate público con los artículos del catálogo simulado; la compra (marketplace.comprar) crea el
 * pedido en MockPedidos (canal «marketplace», precio e impuesto del catálogo, RN-22) y la orden de envío
 * en MockEnvios en la misma operación, como hace el servidor solo a través de las interfaces de cada
 * módulo. Pago ficticio (PI-112). Datos FICTICIOS (RF-06), en memoria. [PROPUESTA · RL2]
 */

const DESCRIPCIONES: Record<string, string> = {
  '1': 'Auriculares de diadema con cancelación de ruido y 30 horas de batería.',
  '2': 'Funda acolchada con cremallera para portátiles de hasta 15 pulgadas.',
  '3': 'Lámpara regulable con tres tonos de luz y brazo articulado.',
  '4': 'Mochila de 25 litros con tejido impermeable y bolsillo para portátil.',
  '5': 'Cargador de pared USB-C de 65 W, válido para portátil y móvil.',
  '6': 'Guía de viaje de bolsillo, edición 2026. Se pide al distribuidor al comprarla.',
};

/** Unidades libres por artículo; null: no gestiona stock propio (se envía bajo pedido, dropshipping). */
function existenciasIniciales(): Record<string, number | null> {
  return { '1': 25, '2': 12, '3': 4, '4': 0, '5': 40, '6': null };
}

/** Proveedor preferente ficticio de los artículos que custodia el vendedor: ahí se recogen. [PROVISIONAL · PI-119, PI-120] */
const VENDEDOR = { proveedor_id: '3', nombre: 'Distribuciones Ficticias del Sur, S. L.', telefono: '954000222' };

/** Días desde la entrega para pedir la devolución (parámetro marketplace.plazo_devolucion_dias). [PROVISIONAL · PI-112] */
export const PLAZO_DEVOLUCION_DIAS = 14;

export class MockMarketplace {
  private existencias = existenciasIniciales();
  private compras: (MiCompra & { usuarioId: string })[] = [];

  constructor(
    private readonly terceros: MockTerceros,
    private readonly pedidos: MockPedidos,
    private readonly envios: MockEnvios,
    /** Punto de recogida que admite el envío, o el problema (RF-64). */
    private readonly puntoParaEntrega: (codigo: string) => PuntoDeEntregaMock | MockResult = () => problem(422, 'Revisa la compra', 'validacion', { punto_recogida: ['no existe ese punto de recogida'] }, 'punto_recogida'),
  ) {}

  reset(): void {
    this.existencias = existenciasIniciales();
    this.compras = [];
  }

  /** Rutas públicas del escaparate; null si no es una de ellas. */
  handlePublic(method: string, route: string, query: URLSearchParams): MockResult | null {
    if (method !== 'GET' || !route.startsWith('/marketplace/escaparate')) return null;
    if (route === '/marketplace/escaparate') {
      const q = (query.get('q') ?? '').trim().toLowerCase();
      const list = this.escaparate().filter((a) => !q || `${a.codigo} ${a.nombre}`.toLowerCase().includes(q));
      return { status: 200, body: page(list, query) };
    }
    const m = route.match(/^\/marketplace\/escaparate\/([^/]+)$/);
    const a = m ? this.escaparate().find((x) => x.id === decodeURIComponent(m[1])) : undefined;
    return a ? { status: 200, body: a } : problem(404, 'Ese artículo no está en el escaparate', 'no_encontrado');
  }

  /** /marketplace/compras y /marketplace/mis-compras, con sesión. */
  handle(method: string, route: string, body: unknown, perms: string[], usuarioId: string): MockResult | null {
    const dev = route.match(/^\/marketplace\/compras\/([^/]+)\/devolucion$/);
    if (route !== '/marketplace/compras' && route !== '/marketplace/mis-compras' && !dev) return null;
    if (!perms.includes('marketplace.comprar')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
    if (dev && method === 'POST') return this.devolver(decodeURIComponent(dev[1]), body as { motivo?: string | null } | null, usuarioId);
    if (route === '/marketplace/mis-compras' && method === 'GET') {
      const mias = this.compras.filter((c) => c.usuarioId === usuarioId)
        .map(({ usuarioId: _u, ...c }) => ({ ...c, ...this.envioDe(c.pedido_id) }))
        .sort((a, b) => b.momento.localeCompare(a.momento));
      return { status: 200, body: { datos: mias, pagina: 1, tam: mias.length || 50, total: mias.length } };
    }
    if (route === '/marketplace/compras' && method === 'POST') return this.comprar((body ?? {}) as PeticionCompra, usuarioId);
    return problem(405, 'Método no permitido', 'no_permitido');
  }

  private comprar(b: PeticionCompra, usuarioId: string): MockResult {
    const cliente = this.terceros.clientes.find((c) => c.usuarioId === usuarioId && c.estado === 'alta');
    // Como el servidor: 409 si la cuenta no tiene ficha de cliente vinculada.
    if (!cliente) return problem(409, 'Tu cuenta no tiene ficha de cliente', 'conflicto');
    const errors: string[] = [];
    if (!Array.isArray(b.lineas) || !b.lineas.length) errors.push('Añade al menos un artículo');
    const lineas = (b.lineas ?? []).map((l) => ({ articulo_id: String(l.articulo_id), cantidad: Number(l.cantidad) }));
    for (const l of lineas) {
      const a = ARTICULOS.find((x) => x.id === l.articulo_id);
      const libres = this.existencias[l.articulo_id];
      if (!a) errors.push(`El artículo ${l.articulo_id} no existe`);
      else if (!Number.isInteger(l.cantidad) || l.cantidad < 1 || l.cantidad > 9999) errors.push(`Cantidad no válida para ${a.nombre}`);
      else if (libres !== null && libres !== undefined && libres < l.cantidad) errors.push(`No hay unidades suficientes de ${a.nombre} (quedan ${libres})`);
    }
    if (errors.length) return problem(422, 'Revisa la compra', 'validacion', { lineas: errors });
    // Recoger en un punto (RF-63, RF-64): de alta, activo y con hueco; si no, 422 o 409 sin crear nada.
    let punto: PuntoDeEntregaMock | undefined;
    if (b.punto_recogida?.trim()) {
      const r = this.puntoParaEntrega(b.punto_recogida);
      if ('status' in r) return r;
      punto = r;
    }

    // Misma operación: pedido comercial + reserva + orden de envío (RF-143).
    const pedido = this.pedidos.crearPedidoMarketplace(cliente.id, lineas);
    for (const l of lineas) {
      const libres = this.existencias[l.articulo_id];
      if (libres !== null && libres !== undefined) this.existencias[l.articulo_id] = libres - l.cantidad;
    }
    // Como el servidor: si algo lo custodia el vendedor, la orden entera sale «desde el vendedor» con sus recogidas.
    const delVendedor = lineas.filter((l) => this.pedidos.origenStock(l.articulo_id) === 'vendedor');
    const orden = this.envios.crearOrden({
      pedido_id: pedido.id, pedido_codigo: pedido.codigo, unidades: lineas.reduce((s, l) => s + l.cantidad, 0),
      destino: { destinatario: [cliente.nombre, cliente.apellidos].filter(Boolean).join(' '), linea2: null, ...cliente.direccion },
      origen: delVendedor.length ? 'vendedor' : 'almacen_propio', almacen_id: delVendedor.length ? null : 'ALM-SEV', punto,
      recogidas: delVendedor.map((l) => {
        const v = VENDEDOR;
        return {
          proveedor_id: v.proveedor_id, telefono: v.telefono, unidades: l.cantidad,
          direccion: { destinatario: v.nombre, linea1: 'Polígono Ficticio de la Isla, nave 12', linea2: null, codigo_postal: '41703', localidad: 'Dos Hermanas', provincia: 'Sevilla', pais: 'ES' },
        };
      }),
    });
    this.compras.push({
      usuarioId, pedido_id: pedido.id, pedido_codigo: pedido.codigo, momento: pedido.momento, numero_lineas: pedido.numero_lineas,
      total: pedido.importes.total, orden_codigo: orden.codigo, estado_envio: orden.estado, plazo_entrega: orden.plazo_entrega,
    });
    const r: CompraConfirmada = { pedido_id: pedido.id, plazo_entrega: orden.plazo_entrega, pedido_codigo: pedido.codigo, orden_codigo: orden.codigo, total: pedido.importes.total };
    return { status: 201, body: r };
  }

  /** Envío y devolución de la compra, como «Mis compras» del servidor (RF-144, RF-78). */
  private envioDe(pedidoId: string, hoy = new Date()): Partial<MiCompra> {
    const e = this.envios.estadoPorPedido(pedidoId);
    const d = this.envios.devolucionDe(pedidoId);
    const hasta = e?.entregada_en ? devolverHasta(e.entregada_en) : null;
    return {
      orden_codigo: e?.orden_codigo ?? null, estado_envio: e?.estado ?? null, plazo_entrega: e?.plazo_entrega ?? null,
      devolucion_codigo: d?.codigo ?? null, estado_devolucion: d?.estado ?? null, devolver_hasta: hasta,
      puede_devolver: !!hasta && hoy.toISOString().slice(0, 10) <= hasta && (!d || d.estado === 'cancelada'),
    };
  }

  /** POST /marketplace/compras/{pedido_id}/devolucion (RF-73, RF-75). [PROVISIONAL · PI-112] */
  private devolver(pedidoId: string, b: { motivo?: string | null } | null, usuarioId: string): MockResult {
    const c = this.compras.find((x) => x.pedido_id === pedidoId && x.usuarioId === usuarioId);
    if (!c) return problem(404, 'No encontramos ese pedido', 'no_encontrado');
    const motivo = (b?.motivo ?? '').trim() || null;
    if (motivo && motivo.length > 500) return problem(422, 'El motivo es demasiado largo', 'validacion', { motivo: ['Como mucho 500 caracteres'] });
    const e = this.envios.estadoPorPedido(pedidoId);
    if (e?.entregada_en && new Date().toISOString().slice(0, 10) > devolverHasta(e.entregada_en)) {
      return problem(409, `El plazo para devolver este pedido terminó el ${devolverHasta(e.entregada_en)}`, 'conflicto');
    }
    const r = this.envios.crearDevolucion(pedidoId, motivo);
    if (typeof r === 'string') return problem(409, r, 'conflicto');
    return { status: 201, body: { pedido_id: pedidoId, pedido_codigo: c.pedido_codigo, devolucion_codigo: r.codigo, plazo_entrega: r.plazo_entrega, pago_vuelta: 'simulado' } };
  }

  private escaparate(): ArticuloEscaparate[] {
    return ARTICULOS.filter((a) => a.estado === 'alta').map((a) => {
      const existencias = this.existencias[a.id] ?? null;
      return {
        id: a.id, codigo: a.codigo, nombre: a.nombre, descripcion: DESCRIPCIONES[a.id] ?? null,
        precio_venta: { ...a.precio_venta }, porcentaje_impuesto: a.porcentaje_impuesto,
        disponible: existencias === null || existencias > 0, existencias, origen_stock: this.pedidos.origenStock(a.id),
      };
    });
  }
}

/** Último día (AAAA-MM-DD) para devolver: PLAZO_DEVOLUCION_DIAS naturales desde el día de la entrega (PI-55). */
function devolverHasta(entregadaEn: string): string {
  const d = new Date(entregadaEn.slice(0, 10) + 'T00:00:00Z');
  d.setUTCDate(d.getUTCDate() + PLAZO_DEVOLUCION_DIAS);
  return d.toISOString().slice(0, 10);
}

function page<T>(all: T[], query: URLSearchParams) {
  const tam = Math.min(200, Math.max(1, Number(query.get('tam')) || 50));
  const pagina = Math.max(1, Number(query.get('pagina')) || 1);
  return { datos: all.slice((pagina - 1) * tam, pagina * tam), pagina, tam, total: all.length };
}
