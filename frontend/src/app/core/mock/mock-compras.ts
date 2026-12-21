import type {
  EstadoCompra,
  FacturaCompraFicha,
  LineaCompra,
  PagoCompra,
  PedidoCompraFicha,
} from '../../features/compras/compras.api';
import type { Importe } from '../../features/pedidos/pedidos.api';
import { MockResult, problem } from './mock-backend';
import { ARTICULOS, MockPedidos } from './mock-pedidos';
import { MockTerceros } from './mock-terceros';

/**
 * Compras a proveedores simuladas con el contrato del módulo `compras` del backend Rust
 * (/compras/pedidos, /recepciones, /facturas, /pagos, /iva, /reposicion); el destino se elige con
 * /almacen/almacenes. Reglas como en el servidor: estados, recepción sin pasarse de lo pedido,
 * desglose de IVA que cuadra con el total y pagos que no superan lo pendiente. Datos FICTICIOS
 * (RF-06), en memoria: se pierden al recargar.
 */

const EUR = (centimos: number): Importe => ({ centimos, moneda: 'EUR' });

/** Almacén destino: el mismo del simulado de `almacen` (que sirve `/almacen/almacenes`). */
const ALMACENES = [{ id: '1', codigo: 'ALM-01', nombre: 'Centro logístico', estado: 'alta' }];

/** Qué proveedor sirve cada artículo y a qué precio (proveedor preferente primero; PI-99). */
const CONDICIONES: { articulo: string; proveedor: string; precio: number }[] = [
  { articulo: '1', proveedor: '1', precio: 2450 },
  { articulo: '3', proveedor: '1', precio: 1390 },
  { articulo: '5', proveedor: '1', precio: 1720 },
  { articulo: '2', proveedor: '2', precio: 980 },
  { articulo: '4', proveedor: '2', precio: 2600 },
];

/** Existencias libres en el centro de Málaga, para el pedido automático. */
const EXISTENCIAS_INICIALES: Record<string, number> = { '1': 0, '2': 10, '3': 0, '4': 3, '5': 1 };

interface PedidoMock extends PedidoCompraFicha {
  /** Solo en el simulado: si lo creó la revisión automática. */
  automatico?: boolean;
}

interface FacturaMock extends FacturaCompraFicha {
  pagos: PagoCompra[];
}

const SIGUIENTE: Partial<Record<string, { desde: EstadoCompra[]; a: EstadoCompra }>> = {
  enviar: { desde: ['borrador'], a: 'enviado' },
  confirmar: { desde: ['enviado'], a: 'confirmado' },
  reactivar: { desde: ['cancelado'], a: 'borrador' },
};

export class MockCompras {
  private pedidos: PedidoMock[] = [];
  private facturas: FacturaMock[] = [];
  private existencias: Record<string, number> = {};
  private seq = 0;
  private avisadosSinProveedor = new Set<string>();

  constructor(
    private readonly terceros: MockTerceros,
    private readonly ventas: MockPedidos,
  ) {
    this.reset();
  }

  reset(): void {
    this.existencias = { ...EXISTENCIAS_INICIALES };
    this.avisadosSinProveedor.clear();
    this.seq = 100;
    this.pedidos = [];
    this.facturas = [];
    const a = this.alta('1', '1', null, [{ articulo_id: '1', cantidad: 20 }, { articulo_id: '5', cantidad: 10 }], '2026-12-02');
    this.estado(a, 'recibido');
    a.lineas.forEach((l) => (l.cantidad_recibida = l.cantidad));
    a.recepciones = a.lineas.map((l, i) => ({
      movimiento_id: String(900 + i), linea: l.linea, articulo_id: l.articulo_id, cantidad: l.cantidad,
      momento: '2026-12-05T09:30:00Z', usuario_id: '2', observaciones: `Albarán del proveedor ALB-77120 · ${a.codigo}`,
    }));
    this.totales(a);
    const b = this.alta('2', '2', null, [{ articulo_id: '2', cantidad: 30 }, { articulo_id: '4', cantidad: 6 }], '2026-12-10');
    this.estado(b, 'recibido_parcial');
    b.lineas[0].cantidad_recibida = 30;
    b.recepciones = [{ movimiento_id: '910', linea: 1, articulo_id: '2', cantidad: 30, momento: '2026-12-14T11:00:00Z', usuario_id: '2',
      observaciones: `Albarán del proveedor TX-5521 · ${b.codigo}` }];
    this.totales(b);
    const c = this.alta('3', '1', null, [{ articulo_id: '3', cantidad: 12 }], '2026-12-15');
    this.estado(c, 'enviado');
    this.alta('4', '2', null, [{ articulo_id: '4', cantidad: 4 }], '2026-12-16');
    this.facturas = [
      // Vence dentro de 14 días, contados desde hoy: con una fecha fija (era el 4 ene 2027) pasaba a
      // «vencida» con el calendario. La 2 sí está vencida a propósito.
      this.factura('1', '1', 'EF-2026-1187', '1', '2026-12-05', dentroDeDias(14), a.importes.total.centimos,
        [{ porcentaje: 21, base_cent: a.importes.base.centimos, cuota_cent: a.importes.impuesto.centimos }]),
      this.factura('2', '2', 'TP-88301', null, '2026-10-20', '2026-11-19', 36_300, [{ porcentaje: 21, base_cent: 30_000, cuota_cent: 6_300 }]),
    ];
    this.facturas[0].pagos.push({ id: '1', factura_id: '1', fecha: '2026-12-10', importe: EUR(20_000), metodo: 'transferencia', referencia: 'TRF-4410', registrado_por: '2' });
    this.recalcular(this.facturas[0]);
  }

  /** Proveedores que sirven el artículo, el preferente primero (como `catalogo`, PI-99). */
  proveedoresDe(articuloId: string): { proveedor_id: string; codigo: string; razon_social: string; estado_proveedor: string; precio_compra: Importe; preferente: boolean }[] {
    return CONDICIONES.filter((c) => c.articulo === articuloId).map((c, i) => {
      const p = this.terceros.listaProveedores().find((x) => x.id === c.proveedor);
      return {
        proveedor_id: c.proveedor, codigo: p?.codigo ?? '', razon_social: p?.razon_social ?? '', estado_proveedor: p?.estado ?? 'alta',
        precio_compra: EUR(c.precio), preferente: i === 0,
      };
    });
  }

  handle(method: string, route: string, q: URLSearchParams, body: unknown, perms: string[], userId: string): MockResult | null {
    if (!route.startsWith('/compras/')) return null;
    const puede = (p: string) => perms.includes(`compras.${p}`);
    const prohibido = () => problem(403, 'No tienes permiso para esta acción', 'prohibido');
    const b = (body ?? {}) as Record<string, unknown>;

    if (route === '/compras/pedidos') {
      if (method === 'GET') return puede('pedidos_ver') ? { status: 200, body: this.listar(q) } : prohibido();
      if (method === 'POST') return puede('pedidos_crear') ? this.crear(b) : prohibido();
    }
    if (method === 'POST' && route === '/compras/reposicion') return puede('pedidos_crear') ? this.reponer() : prohibido();
    const m = route.match(/^\/compras\/pedidos\/([^/]+)(?:\/([a-z]+))?$/);
    if (m) {
      const p = this.pedidos.find((x) => x.id === decodeURIComponent(m[1]));
      if (!p) return problem(404, 'No existe ese pedido de compra', 'no_encontrado');
      const accion = m[2];
      if (!accion && method === 'GET') return puede('pedidos_ver') ? { status: 200, body: this.visible(p) } : prohibido();
      if (method !== 'POST' || !accion) return null;
      if (accion === 'recepciones') return puede('pedidos_modificar') ? this.recibir(p, b, userId) : prohibido();
      if (accion === 'cancelar') {
        if (!puede('pedidos_dar_baja')) return prohibido();
        if (!['borrador', 'enviado', 'confirmado'].includes(p.estado) || p.unidades_recibidas > 0) {
          return problem(409, 'Solo se cancela un pedido al que no ha llegado nada', 'conflicto');
        }
        this.estado(p, 'cancelado');
        return { status: 204 };
      }
      if (accion === 'eliminar') {
        if (!puede('pedidos_eliminar')) return prohibido();
        if (!['borrador', 'cancelado'].includes(p.estado) || this.facturas.some((f) => f.pedido_id === p.id)) {
          return problem(409, 'Solo se eliminan borradores o pedidos cancelados sin facturas', 'conflicto');
        }
        this.pedidos = this.pedidos.filter((x) => x !== p);
        return { status: 204 };
      }
      const paso = SIGUIENTE[accion];
      if (paso) {
        if (!puede(accion === 'reactivar' ? 'pedidos_dar_baja' : 'pedidos_modificar')) return prohibido();
        if (!paso.desde.includes(p.estado)) return problem(409, `Un pedido «${p.estado}» no puede pasar a «${paso.a}»`, 'conflicto');
        this.estado(p, paso.a);
        return { status: 204 };
      }
      return null;
    }

    if (route === '/compras/facturas') {
      if (method === 'GET') return puede('facturas_ver') ? { status: 200, body: this.listarFacturas(q) } : prohibido();
      if (method === 'POST') return puede('facturas_gestionar') ? this.registrarFactura(b) : prohibido();
    }
    const f = route.match(/^\/compras\/facturas\/([^/]+)(\/pagos)?$/);
    if (f) {
      const fac = this.facturas.find((x) => x.id === decodeURIComponent(f[1]));
      if (!fac) return problem(404, 'No existe esa factura de proveedor', 'no_encontrado');
      if (!f[2] && method === 'GET') {
        if (!puede('facturas_ver')) return prohibido();
        const { pagos: _, ...ficha } = fac;
        return { status: 200, body: ficha };
      }
      if (f[2] && method === 'GET') return puede('pagos_ver') ? { status: 200, body: fac.pagos } : prohibido();
      if (f[2] && method === 'POST') return puede('pagos_registrar') ? this.pagar(fac, b, userId) : prohibido();
    }
    if (method === 'GET' && route === '/compras/iva') return puede('facturas_ver') ? this.iva(q) : prohibido();
    return null;
  }

  // ---------------------------------------------------------------------------------------------

  private alta(id: string, proveedorId: string, ventaId: string | null, lineas: { articulo_id: string; cantidad: number; precio?: number }[],
    fecha: string): PedidoMock {
    const prov = this.terceros.listaProveedores().find((p) => p.id === proveedorId)!;
    const alm = ALMACENES[0];
    const venta = ventaId ? this.ventas.lista().find((v) => v.id === ventaId) : null;
    const p: PedidoMock = {
      id, codigo: `COM-2026-${id.padStart(6, '0')}`, proveedor_id: prov.id, proveedor_codigo: prov.codigo, proveedor_nombre: prov.razon_social,
      almacen_destino_id: alm.id, almacen_codigo: alm.codigo, almacen_nombre: alm.nombre,
      pedido_venta_id: venta?.id ?? null, pedido_venta_codigo: venta?.codigo ?? null, fecha, estado: 'borrador',
      numero_lineas: 0, unidades: 0, unidades_recibidas: 0, importes: { base: EUR(0), impuesto: EUR(0), total: EUR(0) },
      lineas: lineas.map((l, i) => this.linea(i + 1, l.articulo_id, l.cantidad, l.precio ?? this.precio(l.articulo_id, proveedorId) ?? 0)),
      recepciones: [],
    };
    this.totales(p);
    this.pedidos.unshift(p);
    return p;
  }

  private linea(n: number, articuloId: string, cantidad: number, precio: number): LineaCompra {
    const a = ARTICULOS.find((x) => x.id === articuloId)!;
    return {
      linea: n, articulo_id: a.id, articulo_codigo: a.codigo, articulo_nombre: a.nombre, cantidad, cantidad_recibida: 0,
      precio_unitario: EUR(precio), porcentaje_impuesto: a.porcentaje_impuesto,
      importes: { base: EUR(0), impuesto: EUR(0), total: EUR(0) },
    };
  }

  private precio(articuloId: string, proveedorId: string): number | null {
    return CONDICIONES.find((c) => c.articulo === articuloId && c.proveedor === proveedorId)?.precio ?? null;
  }

  private totales(p: PedidoMock): void {
    let base = 0, imp = 0;
    for (const l of p.lineas) {
      const b = l.cantidad * l.precio_unitario.centimos;
      const i = Math.round((b * l.porcentaje_impuesto) / 100);
      l.importes = { base: EUR(b), impuesto: EUR(i), total: EUR(b + i) };
      base += b;
      imp += i;
    }
    p.importes = { base: EUR(base), impuesto: EUR(imp), total: EUR(base + imp) };
    p.numero_lineas = p.lineas.length;
    p.unidades = p.lineas.reduce((s, l) => s + l.cantidad, 0);
    p.unidades_recibidas = p.lineas.reduce((s, l) => s + l.cantidad_recibida, 0);
  }

  private estado(p: PedidoMock, e: EstadoCompra): void {
    p.estado = e;
  }

  private visible(p: PedidoMock): PedidoCompraFicha {
    const { automatico: _, ...ficha } = p;
    return ficha;
  }

  private listar(q: URLSearchParams) {
    const buscar = (q.get('buscar') ?? '').toLowerCase();
    const articulo = (q.get('articulo') ?? '').toLowerCase();
    const lista = this.pedidos.filter((p) =>
      (!q.get('estado') || p.estado === q.get('estado'))
      && (!q.get('proveedor_id') || p.proveedor_id === q.get('proveedor_id'))
      && (!q.get('pedido_venta_id') || p.pedido_venta_id === q.get('pedido_venta_id'))
      && (!q.get('desde') || p.fecha >= q.get('desde')!)
      && (!q.get('hasta') || p.fecha <= q.get('hasta')!)
      && (!buscar || p.codigo.toLowerCase().includes(buscar))
      && (!articulo || p.lineas.some((l) => `${l.articulo_nombre} ${l.articulo_codigo}`.toLowerCase().includes(articulo))));
    return pagina(lista.map(({ lineas: _l, recepciones: _r, automatico: _a, ...r }) => r), q);
  }

  private crear(b: Record<string, unknown>): MockResult {
    const prov = this.terceros.listaProveedores().find((p) => p.id === b['proveedor_id']);
    if (!prov) return problem(422, 'No existe ese proveedor', 'validacion', undefined, 'proveedor_id');
    if (prov.estado !== 'alta') return problem(422, `El proveedor ${prov.codigo} está dado de baja`, 'validacion', undefined, 'proveedor_id');
    if (!ALMACENES.some((a) => a.id === b['almacen_destino_id'])) return problem(422, 'No existe ese almacén', 'validacion', undefined, 'almacen_destino_id');
    const venta = b['pedido_venta_id'] ? this.ventas.lista().find((v) => v.id === b['pedido_venta_id']) : null;
    if (b['pedido_venta_id'] && !venta) return problem(422, 'No existe ese pedido', 'validacion', undefined, 'pedido_venta_id');
    const lineas = (b['lineas'] as { articulo_id: string; cantidad: number; precio_unitario?: Importe | null }[] | undefined) ?? [];
    if (!lineas.length) return problem(422, 'Un pedido de compra lleva al menos una línea', 'validacion', undefined, 'lineas');
    for (const [i, l] of lineas.entries()) {
      if (this.ventas.origenStock(l.articulo_id) === 'vendedor') {
        return problem(422, `Línea ${i + 1}: su mercancía la guarda el vendedor y no se compra (PI-120)`, 'validacion', undefined, 'lineas');
      }
      if (!l.precio_unitario && this.precio(l.articulo_id, prov.id) === null) {
        return problem(422, `Línea ${i + 1}: el proveedor no sirve ese artículo; añádelo en el catálogo`, 'validacion', undefined, 'lineas');
      }
    }
    const id = String(++this.seq);
    const p = this.alta(id, prov.id, venta?.id ?? null,
      lineas.map((l) => ({ articulo_id: l.articulo_id, cantidad: l.cantidad, precio: l.precio_unitario?.centimos })), hoy());
    return { status: 201, body: { id: p.id, codigo: p.codigo } };
  }

  private recibir(p: PedidoMock, b: Record<string, unknown>, userId: string): MockResult {
    if (!['enviado', 'confirmado', 'recibido_parcial'].includes(p.estado)) {
      return problem(409, `Un pedido de compra «${p.estado}» no admite recepciones`, 'conflicto');
    }
    const albaran = String(b['albaran_proveedor'] ?? '').trim();
    if (!albaran) return problem(422, 'Indica el número del albarán del proveedor', 'validacion', undefined, 'albaran_proveedor');
    const lineas = (b['lineas'] as { linea: number; cantidad: number }[] | undefined) ?? [];
    if (!lineas.length) return problem(422, 'Indica al menos una línea que llega', 'validacion', undefined, 'lineas');
    for (const r of lineas) {
      const l = p.lineas.find((x) => x.linea === r.linea);
      if (!l) return problem(422, `El pedido no tiene la línea ${r.linea}`, 'validacion', undefined, 'lineas');
      if (r.cantidad > l.cantidad - l.cantidad_recibida) {
        return problem(409, `Línea ${r.linea}: llegan ${r.cantidad} y solo faltan ${l.cantidad - l.cantidad_recibida}`, 'conflicto');
      }
    }
    const momento = new Date().toISOString();
    const movimientos: string[] = [];
    for (const r of lineas) {
      const l = p.lineas.find((x) => x.linea === r.linea)!;
      l.cantidad_recibida += r.cantidad;
      this.existencias[l.articulo_id] = (this.existencias[l.articulo_id] ?? 0) + r.cantidad;
      const id = String(++this.seq + 1000);
      movimientos.push(id);
      p.recepciones.push({ movimiento_id: id, linea: l.linea, articulo_id: l.articulo_id, cantidad: r.cantidad, momento, usuario_id: userId,
        observaciones: `Albarán del proveedor ${albaran} · ${p.codigo}` });
    }
    this.totales(p);
    this.estado(p, p.lineas.every((l) => l.cantidad_recibida >= l.cantidad) ? 'recibido' : 'recibido_parcial');
    return { status: 201, body: { estado: p.estado, movimientos } };
  }

  /** Pedido automático (PI-99): un borrador por pedido de venta en preparación y proveedor preferente. */
  private reponer(): MockResult {
    const libre = { ...this.existencias };
    const cubiertos = new Set(this.pedidos
      .filter((p) => p.pedido_venta_id && ['borrador', 'enviado', 'confirmado', 'recibido_parcial'].includes(p.estado))
      .flatMap((p) => p.lineas.map((l) => `${p.pedido_venta_id}:${l.articulo_id}`)));
    const grupos = new Map<string, { venta: string; proveedor: string; lineas: { articulo_id: string; cantidad: number }[] }>();
    const sinProveedor: string[] = [];
    const ventas = [...this.ventas.lista()].filter((v) => v.estado === 'en_preparacion').sort((a, b) => a.momento.localeCompare(b.momento));
    for (const v of ventas) {
      for (const l of v.lineas) {
        if (this.ventas.origenStock(l.articulo_id) === 'vendedor' || cubiertos.has(`${v.id}:${l.articulo_id}`)) continue;
        const usa = Math.min(libre[l.articulo_id] ?? 0, l.cantidad);
        libre[l.articulo_id] = (libre[l.articulo_id] ?? 0) - usa;
        const falta = l.cantidad - usa;
        if (!falta) continue;
        const prov = CONDICIONES.find((c) => c.articulo === l.articulo_id)?.proveedor;
        if (!prov) {
          if (!sinProveedor.includes(l.articulo_id)) sinProveedor.push(l.articulo_id);
          continue;
        }
        const clave = `${v.id}:${prov}`;
        const g = grupos.get(clave) ?? { venta: v.id, proveedor: prov, lineas: [] };
        g.lineas.push({ articulo_id: l.articulo_id, cantidad: falta });
        grupos.set(clave, g);
      }
    }
    const creados = [...grupos.values()].map((g) => {
      const p = this.alta(String(++this.seq), g.proveedor, g.venta, g.lineas, hoy());
      p.automatico = true;
      return { id: p.id, codigo: p.codigo, pedido_venta_id: g.venta, proveedor_id: g.proveedor, lineas: g.lineas.length };
    });
    sinProveedor.forEach((a) => this.avisadosSinProveedor.add(a));
    return { status: 200, body: { almacen_destino_id: ALMACENES[0].id, creados, sin_proveedor: sinProveedor } };
  }

  private factura(id: string, proveedorId: string, numero: string, pedidoId: string | null, fecha: string, vence: string | null,
    total: number, impuestos: { porcentaje: number; base_cent: number; cuota_cent: number }[]): FacturaMock {
    const prov = this.terceros.listaProveedores().find((p) => p.id === proveedorId)!;
    const pedido = pedidoId ? this.pedidos.find((p) => p.id === pedidoId) : null;
    const f: FacturaMock = {
      id, proveedor_id: prov.id, proveedor_codigo: prov.codigo, proveedor_nombre: prov.razon_social, numero_proveedor: numero,
      pedido_id: pedido?.id ?? null, pedido_codigo: pedido?.codigo ?? null, fecha, vencimiento: vence, total: EUR(total), pagado: EUR(0),
      estado_pago: 'pendiente', documento_id: null, impuestos, diferencia_cent: null, pagos: [],
    };
    this.recalcular(f);
    return f;
  }

  private recalcular(f: FacturaMock): void {
    const pagado = f.pagos.reduce((s, p) => s + p.importe.centimos, 0);
    f.pagado = EUR(pagado);
    f.estado_pago = pagado >= f.total.centimos ? 'pagada'
      : f.vencimiento && f.vencimiento < hoy() ? 'vencida'
      : pagado > 0 ? 'parcial' : 'pendiente';
    const pedido = f.pedido_id ? this.pedidos.find((p) => p.id === f.pedido_id) : null;
    f.diferencia_cent = pedido
      ? f.total.centimos - pedido.lineas.reduce((s, l) => {
        const b = l.cantidad_recibida * l.precio_unitario.centimos;
        return s + b + Math.round((b * l.porcentaje_impuesto) / 100);
      }, 0)
      : null;
  }

  private listarFacturas(q: URLSearchParams) {
    this.facturas.forEach((f) => this.recalcular(f));
    const numero = (q.get('numero') ?? '').toLowerCase();
    const lista = this.facturas.filter((f) =>
      (!q.get('proveedor_id') || f.proveedor_id === q.get('proveedor_id'))
      && (!q.get('pedido_id') || f.pedido_id === q.get('pedido_id'))
      && (!q.get('estado_pago') || f.estado_pago === q.get('estado_pago'))
      && (!numero || f.numero_proveedor.toLowerCase().includes(numero)));
    return pagina(lista.map(({ pagos: _p, impuestos: _i, diferencia_cent: _d, ...r }) => r), q);
  }

  private registrarFactura(b: Record<string, unknown>): MockResult {
    const prov = this.terceros.listaProveedores().find((p) => p.id === b['proveedor_id']);
    if (!prov) return problem(422, 'No existe ese proveedor', 'validacion', undefined, 'proveedor_id');
    const numero = String(b['numero_proveedor'] ?? '').trim();
    if (!numero) return problem(422, 'Indica el número de la factura del proveedor', 'validacion', undefined, 'numero_proveedor');
    if (this.facturas.some((f) => f.proveedor_id === prov.id && f.numero_proveedor === numero)) {
      return problem(409, `Ese proveedor ya tiene registrada la factura «${numero}»`, 'conflicto');
    }
    const pedidoId = (b['pedido_id'] as string | null) || null;
    const pedido = pedidoId ? this.pedidos.find((p) => p.id === pedidoId) : null;
    if (pedidoId && !pedido) return problem(422, 'No existe ese pedido de compra', 'validacion', undefined, 'pedido_id');
    if (pedido && pedido.proveedor_id !== prov.id) return problem(422, `El pedido ${pedido.codigo} es de otro proveedor`, 'validacion', undefined, 'pedido_id');
    const total = (b['total'] as Importe | undefined)?.centimos ?? 0;
    const impuestos = (b['impuestos'] as { porcentaje: number; base_cent: number; cuota_cent: number }[] | undefined) ?? [];
    const suma = impuestos.reduce((s, t) => s + t.base_cent + t.cuota_cent, 0);
    if (total <= 0 || !impuestos.length || Math.abs(suma - total) > 1) {
      return problem(422, `Las bases más las cuotas suman ${suma} céntimos y el total es ${total}`, 'validacion', undefined, 'impuestos');
    }
    const f = this.factura(String(++this.seq), prov.id, numero, pedido?.id ?? null, String(b['fecha'] ?? hoy()),
      (b['vencimiento'] as string | null) ?? null, total, impuestos);
    f.documento_id = (b['documento_id'] as string | null) ?? null;
    this.facturas.unshift(f);
    return { status: 201, body: { id: f.id, diferencia_cent: f.diferencia_cent } };
  }

  private pagar(f: FacturaMock, b: Record<string, unknown>, userId: string): MockResult {
    const importe = (b['importe'] as Importe | undefined)?.centimos ?? 0;
    if (importe <= 0) return problem(422, 'El importe debe ser mayor que cero', 'validacion', undefined, 'importe');
    const pendiente = f.total.centimos - f.pagado.centimos;
    if (importe > pendiente) return problem(409, `El pago es de ${importe} céntimos y a la factura solo le quedan ${pendiente} por pagar`, 'conflicto');
    const id = String(++this.seq);
    f.pagos.push({ id, factura_id: f.id, fecha: String(b['fecha'] ?? hoy()), importe: EUR(importe), metodo: b['metodo'] as PagoCompra['metodo'],
      referencia: (b['referencia'] as string | null) ?? null, registrado_por: userId });
    this.recalcular(f);
    return { status: 201, body: { id } };
  }

  private iva(q: URLSearchParams): MockResult {
    const d = new Date();
    const anio = Number(q.get('anio') ?? d.getFullYear());
    const trimestre = Number(q.get('trimestre') ?? Math.floor(d.getMonth() / 3) + 1);
    if (!(trimestre >= 1 && trimestre <= 4)) return problem(422, 'El trimestre debe estar entre 1 y 4', 'validacion', undefined, 'trimestre');
    const porTipo = new Map<number, { base: number; cuota: number }>();
    for (const f of this.facturas) {
      const [y, m] = f.fecha.split('-').map(Number);
      if (y !== anio || Math.floor((m - 1) / 3) + 1 !== trimestre) continue;
      for (const t of f.impuestos) {
        const x = porTipo.get(t.porcentaje) ?? { base: 0, cuota: 0 };
        x.base += t.base_cent;
        x.cuota += t.cuota_cent;
        porTipo.set(t.porcentaje, x);
      }
    }
    const tipos = [...porTipo.entries()].sort((a, b) => b[0] - a[0]).map(([porcentaje, x]) => ({ porcentaje, base: EUR(x.base), cuota: EUR(x.cuota) }));
    return { status: 200, body: { anio, trimestre, tipos, base_cent: tipos.reduce((s, t) => s + t.base.centimos, 0), cuota_cent: tipos.reduce((s, t) => s + t.cuota.centimos, 0) } };
  }
}

/** Fecha (AAAA-MM-DD) de dentro de `dias` días. */
function dentroDeDias(dias: number): string {
  return new Date(Date.now() + dias * 86_400_000).toISOString().slice(0, 10);
}

function hoy(): string {
  return new Date().toISOString().slice(0, 10);
}

function pagina<T>(lista: T[], q: URLSearchParams) {
  const pag = Number(q.get('pagina') ?? 1), tam = Math.min(200, Number(q.get('tam') ?? 50));
  return { datos: lista.slice((pag - 1) * tam, pag * tam), pagina: pag, tam, total: lista.length };
}
