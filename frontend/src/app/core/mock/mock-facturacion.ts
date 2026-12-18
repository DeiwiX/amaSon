import type {
  Albaran,
  CobroFactura,
  EstadoPago,
  Factura,
  FacturaDetalle,
  LineaFactura,
  Pago,
  ResumenIva,
} from '../../features/facturacion/facturacion.api';
import type { PedidoFicha } from '../../features/pedidos/pedidos.api';
import { MockResult, problem } from './mock-backend';
import { MockPedidos } from './mock-pedidos';
import { MockTerceros } from './mock-terceros';

/**
 * Facturación simulada con el contrato del módulo `facturacion` del servidor (/facturacion/...):
 * la factura sale sola al cobrar el pedido, ya emitida (PI-66); series por tipo y año sin huecos
 * (`A2026-000001`, `R2026-000001`); rectificativa total; albaranes ligados a la factura (PI-102);
 * cobros, IVA por trimestre y «Mis facturas». Las facturas de periodo de los clientes con pagos
 * acumulados no se simulan (el cierre responde que no hay nada que facturar).
 * Datos FICTICIOS (RF-06), en memoria: se reinician al recargar.
 */

const EUR = (centimos: number) => ({ centimos, moneda: 'EUR' });

interface FacturaMock {
  id: string;
  serie: string;
  numero: number;
  tipo: 'ordinaria' | 'rectificativa';
  cliente_id: string;
  pedido_id: string | null;
  fecha_emision: string;
  fecha_vencimiento: string;
  origen: 'automatica' | 'manual' | 'solicitud_cliente';
  rectifica_id: string | null;
  lineas: LineaFactura[];
}

interface PagoMock extends Pago {
  factura_id: string;
}

const hoy = () => new Date().toISOString().slice(0, 10);

export class MockFacturacion {
  private facturas: FacturaMock[] = [];
  private pagos: PagoMock[] = [];
  private albaranes: Albaran[] = [];

  constructor(
    private readonly pedidos: MockPedidos,
    private readonly terceros: MockTerceros,
  ) {
    this.reset();
  }

  reset(): void {
    this.facturas = [];
    this.pagos = [];
    this.albaranes = [];
    // Los pedidos ya salidos del almacén se cobraron con tarjeta: su factura salió sola (PI-66).
    for (const p of this.pedidos.lista()) {
      if (['enviado', 'en_reparto', 'recibido'].includes(p.estado)) {
        const f = this.emitir(p, p.momento.slice(0, 10));
        this.cobro(f, 'tarjeta', p.momento);
        this.albaranes.push({
          id: String(this.albaranes.length + 1), codigo: `ALB-2026-${String(this.albaranes.length + 1).padStart(6, '0')}`,
          pedido_id: p.id, pedido_codigo: p.codigo, fecha: p.momento.slice(0, 10),
          estado: p.estado === 'recibido' ? 'entregado' : 'emitido', factura_id: f.id,
        });
      }
    }
  }

  /** Atiende /facturacion/...; null si la ruta no es de este módulo. */
  handle(method: string, route: string, q: URLSearchParams, body: unknown, perms: string[], userId: string): MockResult | null {
    if (!route.startsWith('/facturacion/')) return null;
    const r = this.route(method, route, q, (body ?? {}) as Record<string, unknown>, perms, userId);
    return r.body !== undefined ? { ...r, body: structuredClone(r.body) } : r;
  }

  private route(method: string, route: string, q: URLSearchParams, b: Record<string, unknown>, perms: string[], userId: string): MockResult {
    const has = (p: string) => perms.includes(p);
    const deny = (p: string) => problem(403, 'Forbidden', 'prohibido', undefined, undefined, `no tienes permiso para esta operación (${p})`);
    let m: RegExpMatchArray | null;

    if (route === '/facturacion/facturas' && method === 'GET') {
      if (!has('facturacion.facturas_ver')) return deny('facturacion.facturas_ver');
      const estado = q.get('estado_pago'), tipo = q.get('tipo'), desde = q.get('desde'), hasta = q.get('hasta');
      const lista = this.facturas
        .map((f) => this.api(f))
        .filter((f) => (!estado || f.estado_pago === estado) && (!tipo || f.tipo === tipo))
        .filter((f) => (!desde || f.fecha_emision >= desde) && (!hasta || f.fecha_emision <= hasta));
      return pagina(lista.reverse(), q);
    }
    if (route === '/facturacion/facturas/cierre' && method === 'POST') {
      if (!has('facturacion.facturas_emitir')) return deny('facturacion.facturas_emitir');
      return { status: 200, body: { emitidas: [], errores: [] } };
    }
    if ((m = route.match(/^\/facturacion\/facturas\/([^/]+)(\/pdf|\/rectificar|\/cobros)?$/))) {
      const f = this.facturas.find((x) => x.id === m![1]);
      const accion = m[2];
      if (!accion && method === 'GET') {
        if (!has('facturacion.facturas_ver')) return deny('facturacion.facturas_ver');
        return f ? { status: 200, body: this.detalle(f) } : noEncontrada();
      }
      if (accion === '/pdf' && method === 'GET') {
        if (!has('facturacion.facturas_ver')) return deny('facturacion.facturas_ver');
        return f ? { status: 200, body: this.pdf(f) } : noEncontrada();
      }
      if (accion === '/rectificar' && method === 'POST') {
        if (!has('facturacion.facturas_rectificar')) return deny('facturacion.facturas_rectificar');
        if (!f) return noEncontrada();
        const motivo = String(b['motivo'] ?? '').trim();
        if (!motivo) return problem(422, 'Unprocessable Entity', 'validacion', { motivo: ['no puede estar vacío'] }, 'motivo');
        if (f.tipo === 'rectificativa') return problem(409, 'Conflict', 'conflicto', undefined, undefined, 'una rectificativa no se rectifica');
        if (this.facturas.some((x) => x.rectifica_id === f.id)) return problem(409, 'Conflict', 'conflicto', undefined, undefined, 'la factura ya está rectificada');
        const r = this.nueva('rectificativa', f.cliente_id, null, f.id, hoy(), 'manual',
          f.lineas.map((l) => ({ ...l, cantidad: l.cantidad, base: EUR(-l.base.centimos), cuota: EUR(-l.cuota.centimos) })));
        const api = this.api(r);
        return { status: 201, body: { id: r.id, codigo: api.codigo, cliente_id: r.cliente_id, total: api.total } };
      }
      if (accion === '/cobros' && method === 'POST') {
        if (!has('facturacion.pagos_registrar')) return deny('facturacion.pagos_registrar');
        if (!f) return noEncontrada();
        const pendiente = this.api(f).pendiente.centimos;
        if (pendiente <= 0) return problem(409, 'Conflict', 'conflicto', undefined, undefined, 'la factura no tiene nada pendiente');
        return { status: 201, body: { id: this.cobro(f, String(b['modalidad'] ?? 'efectivo')).id } };
      }
    }
    if (route === '/facturacion/iva' && method === 'GET') {
      if (!has('facturacion.facturas_ver')) return deny('facturacion.facturas_ver');
      return { status: 200, body: this.iva(Number(q.get('anio') ?? new Date().getFullYear())) };
    }
    if ((m = route.match(/^\/facturacion\/pedidos\/([^/]+)\/cobro$/)) && method === 'POST') {
      if (!has('facturacion.pagos_registrar')) return deny('facturacion.pagos_registrar');
      const p = this.pedidos.lista().find((x) => x.id === m![1]);
      if (!p) return problem(404, 'Not Found', 'no_encontrado', undefined, undefined, 'no existe ese pedido');
      if (p.estado === 'cancelado') return problem(409, 'Conflict', 'conflicto', undefined, undefined, 'el pedido está cancelado');
      if (this.facturas.some((f) => f.pedido_id === p.id)) return problem(409, 'Conflict', 'conflicto', undefined, undefined, 'el pedido ya está cobrado');
      const modalidad = String(b['modalidad'] ?? '');
      if (modalidad !== 'efectivo' && modalidad !== 'tarjeta') {
        return problem(422, 'Unprocessable Entity', 'validacion', { modalidad: ['debe ser «efectivo» o «tarjeta»'] }, 'modalidad');
      }
      const f = this.emitir(p, hoy());
      const pago = this.cobro(f, modalidad);
      const api = this.api(f);
      return { status: 201, body: { factura: { id: f.id, codigo: api.codigo, cliente_id: f.cliente_id, total: api.total }, pago_id: pago.id } };
    }
    if (route === '/facturacion/albaranes' && method === 'GET') {
      if (!has('facturacion.albaranes_ver')) return deny('facturacion.albaranes_ver');
      return pagina([...this.albaranes].reverse(), q);
    }
    if (route === '/facturacion/pagos' && method === 'GET') {
      if (!has('facturacion.pagos_ver')) return deny('facturacion.pagos_ver');
      return pagina([...this.pagos].reverse().map(({ factura_id: _f, ...p }) => p), q);
    }
    if ((m = route.match(/^\/facturacion\/pagos\/([^/]+)\/reembolsos$/)) && method === 'POST') {
      if (!has('facturacion.pagos_registrar')) return deny('facturacion.pagos_registrar');
      return this.reembolsar(m[1], b);
    }

    // ---- Portal del cliente ----
    const cliente = this.terceros.clientes.find((c) => c.usuarioId === userId);
    const suya = (id: string) => this.facturas.find((f) => f.id === id && f.cliente_id === cliente?.id);
    if (route === '/facturacion/mis-facturas' && method === 'GET') {
      if (!has('facturacion.mis_facturas_ver')) return deny('facturacion.mis_facturas_ver');
      return pagina(this.facturas.filter((f) => cliente && f.cliente_id === cliente.id).map((f) => this.api(f)).reverse(), q);
    }
    if ((m = route.match(/^\/facturacion\/mis-facturas\/([^/]+)(\/pdf|\/pagar)?$/))) {
      if (!has('facturacion.mis_facturas_ver')) return deny('facturacion.mis_facturas_ver');
      const f = suya(m[1]);
      if (!f) return noEncontrada();
      if (!m[2] && method === 'GET') return { status: 200, body: this.detalle(f) };
      if (m[2] === '/pdf' && method === 'GET') return { status: 200, body: this.pdf(f) };
      if (m[2] === '/pagar' && method === 'POST') {
        if (!has('facturacion.mis_pagos_realizar')) return deny('facturacion.mis_pagos_realizar');
        if (this.api(f).pendiente.centimos <= 0) return problem(409, 'Conflict', 'conflicto', undefined, undefined, 'la factura ya está pagada');
        return { status: 201, body: { id: this.cobro(f, 'tarjeta').id } };
      }
    }
    return problem(404, 'Not Found', 'no_encontrado', undefined, undefined, 'ruta no encontrada');
  }

  // ---------- Emisión y cobro ----------

  private emitir(p: PedidoFicha, fecha: string): FacturaMock {
    const lineas: LineaFactura[] = p.lineas.map((l, i) => ({
      linea: i + 1, concepto: `${l.articulo_nombre} · ${p.codigo}`, cantidad: l.cantidad,
      precio_unitario: l.precio_unitario, porcentaje_impuesto: l.porcentaje_impuesto,
      base: l.importes.base, cuota: l.importes.impuesto,
    }));
    return this.nueva('ordinaria', p.cliente_id, p.id, null, fecha, 'automatica', lineas);
  }

  private nueva(tipo: FacturaMock['tipo'], cliente: string, pedido: string | null, rectifica: string | null, fecha: string,
    origen: FacturaMock['origen'], lineas: LineaFactura[]): FacturaMock {
    const serie = `${tipo === 'ordinaria' ? 'A' : 'R'}${fecha.slice(0, 4)}`;
    const numero = Math.max(0, ...this.facturas.filter((f) => f.serie === serie).map((f) => f.numero)) + 1;
    const f: FacturaMock = {
      id: String(this.facturas.length + 1), serie, numero, tipo, cliente_id: cliente, pedido_id: pedido,
      fecha_emision: fecha, fecha_vencimiento: fecha, origen, rectifica_id: rectifica, lineas,
    };
    this.facturas.push(f);
    return f;
  }

  private cobro(f: FacturaMock, modalidad: string, momento = new Date().toISOString()): PagoMock {
    const importe = this.api(f).pendiente;
    const p: PagoMock = {
      id: String(this.pagos.length + 1), cliente_id: f.cliente_id, tipo: 'cobro', momento, importe, modalidad,
      estado: 'confirmado', referencia: modalidad === 'tarjeta' ? `FICTICIO-${this.pagos.length + 1}` : null,
      pago_original_id: null, factura_id: f.id,
    };
    this.pagos.push(p);
    return p;
  }

  private reembolsar(id: string, b: Record<string, unknown>): MockResult {
    const cobro = this.pagos.find((p) => p.id === id);
    if (!cobro) return problem(404, 'Not Found', 'no_encontrado', undefined, undefined, 'no existe ese pago');
    const motivo = typeof b['motivo'] === 'string' ? b['motivo'].trim() : '';
    if (!motivo || Array.from(motivo).length > 500) {
      return problem(422, 'Unprocessable Entity', 'validacion', { motivo: ['debe tener entre 1 y 500 caracteres'] }, 'motivo');
    }
    if (cobro.tipo !== 'cobro' || cobro.estado !== 'confirmado') {
      return problem(409, 'Conflict', 'conflicto', undefined, undefined, 'solo se reembolsa un cobro confirmado');
    }
    const reembolsado = this.pagos
      .filter((p) => p.pago_original_id === id && p.tipo === 'reembolso' && p.estado === 'confirmado')
      .reduce((s, p) => s + p.importe.centimos, 0);
    const disponible = cobro.importe.centimos - reembolsado;
    if (disponible <= 0) {
      return problem(409, 'Conflict', 'conflicto', undefined, undefined, 'el cobro ya está reembolsado entero');
    }
    const importe = b['importe_cent'] ?? disponible;
    if (typeof importe !== 'number' || !Number.isSafeInteger(importe) || importe <= 0 || importe > disponible) {
      return problem(422, 'Unprocessable Entity', 'validacion', { importe_cent: ['debe ser positivo y no superar lo que queda por reembolsar'] }, 'importe_cent');
    }
    const factura = this.facturas.find((f) => f.id === cobro.factura_id);
    if (factura?.tipo === 'ordinaria') {
      const saldo = this.api(factura);
      if (saldo.cobrado.centimos <= importe && saldo.estado_pago !== 'anulada') {
        return problem(409, 'Conflict', 'conflicto', undefined, undefined,
          'para reembolsar la factura entera emite antes su factura rectificativa (PI-104)');
      }
    }
    const reembolsoId = String(this.pagos.length + 1);
    this.pagos.push({
      id: reembolsoId, cliente_id: cobro.cliente_id, tipo: 'reembolso', momento: new Date().toISOString(),
      importe: EUR(importe), modalidad: cobro.modalidad, estado: 'confirmado',
      referencia: cobro.modalidad === 'tarjeta' ? `FICTICIO-${reembolsoId}` : null,
      pago_original_id: id, factura_id: cobro.factura_id,
    });
    return { status: 201, body: { id: reembolsoId } };
  }

  // ---------- Vistas ----------

  private api(f: FacturaMock): Factura {
    const c = this.terceros.clientes.find((x) => x.id === f.cliente_id);
    const base = f.lineas.reduce((s, l) => s + l.base.centimos, 0);
    const imp = f.lineas.reduce((s, l) => s + l.cuota.centimos, 0);
    const cobrado = this.pagos.filter((p) => p.factura_id === f.id && p.estado === 'confirmado')
      .reduce((s, p) => s + (p.tipo === 'cobro' ? 1 : -1) * p.importe.centimos, 0);
    const total = base + imp;
    const rectificada = this.facturas.some((x) => x.rectifica_id === f.id);
    const pendiente = rectificada ? 0 : total - cobrado;
    const estado: EstadoPago = rectificada ? 'anulada' : cobrado >= total ? 'pagada'
      : f.fecha_vencimiento < hoy() ? 'vencida' : cobrado > 0 ? 'parcial' : 'pendiente';
    return {
      id: f.id, codigo: `${f.serie}-${String(f.numero).padStart(6, '0')}`, serie: f.serie, numero: f.numero, tipo: f.tipo,
      cliente_id: f.cliente_id, cliente_codigo: c?.codigo ?? '', cliente_nombre: [c?.nombre, c?.apellidos].filter(Boolean).join(' '),
      pedido_id: f.pedido_id, fecha_emision: f.fecha_emision, periodo_desde: null, periodo_hasta: null,
      fecha_vencimiento: f.fecha_vencimiento, base: EUR(base), impuestos: EUR(imp), total: EUR(total),
      cobrado: EUR(cobrado), pendiente: EUR(pendiente), estado_pago: estado, origen: f.origen, rectifica_id: f.rectifica_id,
    };
  }

  private detalle(f: FacturaMock): FacturaDetalle {
    const ref = (x: FacturaMock | undefined) => (x ? { id: x.id, codigo: this.api(x).codigo } : null);
    const cobros: CobroFactura[] = this.pagos.filter((p) => p.factura_id === f.id)
      .map((p) => ({ pago_id: p.id, momento: p.momento, tipo: p.tipo, importe: p.importe, modalidad: p.modalidad }));
    return {
      factura: this.api(f),
      pedido_codigo: this.pedidos.lista().find((p) => p.id === f.pedido_id)?.codigo ?? null,
      lineas: f.lineas,
      albaranes: this.albaranes.filter((a) => a.factura_id === f.id).map((a) => ({ id: a.id, codigo: a.codigo })),
      cobros,
      rectificada_por: ref(this.facturas.find((x) => x.rectifica_id === f.id)),
      rectifica: ref(this.facturas.find((x) => x.id === f.rectifica_id)),
    };
  }

  private iva(anio: number): ResumenIva[] {
    const grupos = new Map<string, ResumenIva>();
    for (const f of this.facturas.filter((x) => x.fecha_emision.startsWith(String(anio)))) {
      const trimestre = Math.floor((Number(f.fecha_emision.slice(5, 7)) - 1) / 3) + 1;
      for (const l of f.lineas) {
        const k = `${trimestre}-${l.porcentaje_impuesto}`;
        const g = grupos.get(k) ?? { trimestre, porcentaje_impuesto: l.porcentaje_impuesto, base: EUR(0), cuota: EUR(0) };
        g.base.centimos += l.base.centimos;
        g.cuota.centimos += l.cuota.centimos;
        grupos.set(k, g);
      }
    }
    return [...grupos.values()].sort((a, b) => a.trimestre - b.trimestre || a.porcentaje_impuesto - b.porcentaje_impuesto);
  }

  private pdf(f: FacturaMock): Blob {
    const a = this.api(f);
    return new Blob([`Factura ${a.codigo} (simulada, datos ficticios). Total ${(a.total.centimos / 100).toFixed(2)} EUR.`], { type: 'application/pdf' });
  }
}

function noEncontrada(): MockResult {
  return problem(404, 'Not Found', 'no_encontrado', undefined, undefined, 'no existe esa factura');
}

function pagina<T>(lista: T[], q: URLSearchParams): MockResult {
  const n = Math.max(1, Number(q.get('pagina') ?? 1));
  const tam = Math.min(200, Math.max(1, Number(q.get('tam') ?? 50)));
  return { status: 200, body: { datos: lista.slice((n - 1) * tam, n * tam), pagina: n, tam, total: lista.length } };
}
