import { Alerta, Almacen, Existencia, Movimiento, TipoMovimiento } from '../../features/almacen/almacen.api';
import { MockResult, problem } from './mock-backend';
import { ARTICULOS } from './mock-pedidos';

/** Parámetro `stock.minimo_defecto` (PI-100); en el simulado, más bajo para que se vea la alerta. */
const UMBRAL_GENERAL = 5;
const TIPOS: TipoMovimiento[] = ['entrada', 'salida', 'ajuste', 'devolucion', 'inventario', 'merma'];

const ALMACENES: Almacen[] = [
  { id: '1', codigo: 'ALM-01', nombre: 'Sevilla · nave central', estado: 'alta' },
  { id: '2', codigo: 'ALM-02', nombre: 'Dos Hermanas · muelle 2', estado: 'alta' },
];

interface Stock {
  almacen_id: string;
  articulo_id: string;
  cantidad: number;
  reservada: number;
}

function semilla(): { stock: Stock[]; movimientos: Movimiento[]; alertas: Alerta[] } {
  const s = (almacen_id: string, articulo_id: string, cantidad: number, reservada = 0): Stock => ({ almacen_id, articulo_id, cantidad, reservada });
  const stock = [s('1', '1', 42, 2), s('1', '2', 18), s('1', '3', 25, 1), s('1', '4', 3), s('1', '5', 60, 4), s('1', '6', 12), s('2', '1', 8), s('2', '4', 14), s('2', '5', 4)];
  const hace = (h: number) => new Date(Date.now() - h * 3_600_000).toISOString();
  let n = 0;
  const mov = (almacen_id: string, articulo_id: string, tipo: TipoMovimiento, cantidad: number, horas: number, observaciones: string | null = null): Movimiento => {
    const alm = ALMACENES.find((x) => x.id === almacen_id)!;
    const art = ARTICULOS.find((x) => x.id === articulo_id)!;
    return { id: String(++n), almacen_id, almacen_codigo: alm.codigo, articulo_id, articulo_codigo: art.codigo, articulo_nombre: art.nombre,
      tipo, cantidad, momento: hace(horas), observaciones, origen_tipo: 'manual', origen_id: null, ubicacion_id: null, usuario_id: '2' };
  };
  const movimientos = [
    mov('1', '1', 'entrada', 50, 72, 'Albarán de proveedor PRV-000001'),
    mov('1', '4', 'entrada', 10, 70),
    mov('1', '1', 'salida', 8, 30, 'Pedido PED-2038'),
    mov('1', '4', 'salida', 6, 20, 'Pedidos del Marketplace'),
    mov('1', '4', 'merma', 1, 5, 'Llegó rota'),
  ].reverse();
  const alertas: Alerta[] = [
    { id: '1', almacen_id: '1', almacen_codigo: 'ALM-01', articulo_id: '4', articulo_codigo: 'ART-000104', articulo_nombre: 'Mochila impermeable',
      cantidad: 3, estado: 'abierta', momento: hace(5), atendida_en: null, atendida_por: null },
    { id: '2', almacen_id: '2', almacen_codigo: 'ALM-02', articulo_id: '5', articulo_codigo: 'ART-000105', articulo_nombre: 'Cargador USB-C 65 W',
      cantidad: 4, estado: 'abierta', momento: hace(30), atendida_en: null, atendida_por: null },
  ];
  return { stock, movimientos, alertas };
}

/**
 * Almacén simulado (módulo almacen): existencias, movimientos y alertas de existencias bajas, con las
 * reglas de `backend/modulos/almacen/src/dominio.rs`: entradas y devoluciones suman, salidas y mermas
 * restan, el ajuste lleva signo, el inventario es lo contado, y nunca se queda en negativo (409).
 */
export class MockAlmacen {
  private datos = semilla();

  /** `stockMinimo` / `fijarStockMinimo`: el umbral propio del artículo lo guarda el catálogo. */
  constructor(private readonly umbrales: { stockMinimo(id: string): number | null; fijarStockMinimo(id: string, v: number | null): void }) {}

  reset(): void {
    this.datos = semilla();
  }

  handle(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], usuarioId: string): MockResult | null {
    if (!route.startsWith('/almacen/')) return null;
    const has = (p: string) => perms.includes(p);
    const deny = () => problem(403, 'No tienes permiso para esta acción', 'prohibido');

    if (route === '/almacen/almacenes' && method === 'GET') {
      if (!has('almacen.existencias_ver')) return deny();
      return { status: 200, body: pagina(ALMACENES, query) };
    }
    if (route === '/almacen/existencias' && method === 'GET') {
      if (!has('almacen.existencias_ver')) return deny();
      return { status: 200, body: pagina(this.existencias(query), query) };
    }
    if (route === '/almacen/movimientos' && method === 'GET') {
      if (!has('almacen.existencias_ver')) return deny();
      const alm = query.get('almacen_id');
      const art = query.get('articulo_id');
      const tipo = query.get('tipo');
      const desde = query.get('desde');
      const hasta = query.get('hasta');
      const lista = this.datos.movimientos.filter((m) => (!alm || m.almacen_id === alm) && (!art || m.articulo_id === art) && (!tipo || m.tipo === tipo)
        && (!desde || m.momento.slice(0, 10) >= desde) && (!hasta || m.momento.slice(0, 10) <= hasta));
      return { status: 200, body: pagina(lista, query) };
    }
    if (route === '/almacen/movimientos' && method === 'POST') {
      if (!has('almacen.movimientos_crear')) return deny();
      return this.registrar((body ?? {}) as Record<string, unknown>, usuarioId);
    }
    if (route === '/almacen/alertas' && method === 'GET') {
      if (!has('almacen.existencias_ver')) return deny();
      const estado = query.get('estado');
      const lista = this.datos.alertas.filter((a) => !estado || a.estado === estado).sort((a, b) => b.momento.localeCompare(a.momento));
      return { status: 200, body: pagina(lista, query) };
    }
    const at = route.match(/^\/almacen\/alertas\/([^/]+)\/atender$/);
    if (at && method === 'POST') {
      if (!has('almacen.alertas_gestionar')) return deny();
      const a = this.datos.alertas.find((x) => x.id === decodeURIComponent(at[1]));
      if (!a) return problem(404, 'No encontramos esa alerta', 'no_encontrado');
      if (a.estado === 'atendida') return problem(409, 'La alerta ya está atendida', 'conflicto');
      Object.assign(a, { estado: 'atendida', atendida_en: new Date().toISOString(), atendida_por: usuarioId });
      return { status: 204 };
    }
    const um = route.match(/^\/almacen\/umbrales\/([^/]+)$/);
    if (um && method === 'PUT') {
      if (!has('almacen.alertas_gestionar')) return deny();
      const id = decodeURIComponent(um[1]);
      if (!ARTICULOS.some((a) => a.id === id)) return problem(404, 'No encontramos ese artículo', 'no_encontrado');
      const v = (body as { stock_minimo?: number | null } | null)?.stock_minimo ?? null;
      if (v !== null && (!Number.isInteger(v) || v < 0)) return problem(422, 'Umbral no válido', 'validacion', { stock_minimo: ['Un número entero de cero o más'] });
      this.umbrales.fijarStockMinimo(id, v);
      const abiertas = this.datos.stock.filter((s) => s.articulo_id === id).map((s) => this.revisarAlerta(s)).filter((x): x is string => !!x);
      return { status: 200, body: { alertas_abiertas: abiertas } };
    }
    return problem(404, 'No se ha encontrado', 'no_encontrado');
  }

  private umbral(articuloId: string): number {
    return this.umbrales.stockMinimo(articuloId) ?? UMBRAL_GENERAL;
  }

  private existencias(q: URLSearchParams): Existencia[] {
    const alm = q.get('almacen_id');
    const art = q.get('articulo_id');
    const buscar = (q.get('buscar') ?? '').trim().toLowerCase();
    const conAlerta = q.get('con_alerta') === 'true';
    return this.datos.stock
      .map((s) => {
        const a = ARTICULOS.find((x) => x.id === s.articulo_id)!;
        const almacen = ALMACENES.find((x) => x.id === s.almacen_id)!;
        const alerta = this.datos.alertas.find((x) => x.almacen_id === s.almacen_id && x.articulo_id === s.articulo_id && x.estado === 'abierta');
        const umbral = this.umbral(s.articulo_id);
        return { almacen_id: s.almacen_id, almacen_codigo: almacen.codigo, articulo_id: a.id, articulo_codigo: a.codigo, articulo_nombre: a.nombre,
          cantidad: s.cantidad, cantidad_reservada: s.reservada, disponible: Math.max(0, s.cantidad - s.reservada), umbral,
          bajo_minimo: s.cantidad < umbral, alerta_id: alerta?.id ?? null, _texto: `${a.codigo} ${a.nombre} ${a.ean ?? ''} ${a.fabricante ?? ''}` };
      })
      .filter((e) => (!alm || e.almacen_id === alm) && (!art || e.articulo_id === art) && (!buscar || e._texto.toLowerCase().includes(buscar)) && (!conAlerta || !!e.alerta_id))
      .sort((a, b) => a.articulo_codigo.localeCompare(b.articulo_codigo) || a.almacen_codigo.localeCompare(b.almacen_codigo))
      .map(({ _texto: _t, ...e }) => e);
  }

  private registrar(b: Record<string, unknown>, usuarioId: string): MockResult {
    const errores: Record<string, string[]> = {};
    const almacen = ALMACENES.find((x) => x.id === String(b['almacen_id'] ?? ''));
    const art = ARTICULOS.find((x) => x.id === String(b['articulo_id'] ?? ''));
    const tipo = b['tipo'] as TipoMovimiento;
    const cantidad = Number(b['cantidad']);
    const obs = typeof b['observaciones'] === 'string' ? (b['observaciones'] as string).trim() : '';
    if (!almacen) errores['almacen_id'] = ['Elige un almacén'];
    if (!art) errores['articulo_id'] = ['Elige un artículo'];
    if (!TIPOS.includes(tipo)) errores['tipo'] = ['Tipo de movimiento no válido'];
    if (!Number.isInteger(cantidad)) errores['cantidad'] = ['Indica una cantidad entera'];
    if (obs.length > 255) errores['observaciones'] = ['Como mucho 255 caracteres'];
    if (Object.keys(errores).length) return problem(422, 'Revisa el movimiento', 'validacion', errores);

    let s = this.datos.stock.find((x) => x.almacen_id === almacen!.id && x.articulo_id === art!.id);
    const hay = s?.cantidad ?? 0;
    let variacion: number;
    if (tipo === 'entrada' || tipo === 'devolucion') {
      if (cantidad < 1) return problem(422, 'Revisa el movimiento', 'validacion', { cantidad: ['Debe ser mayor que cero'] });
      variacion = cantidad;
    } else if (tipo === 'salida' || tipo === 'merma') {
      if (cantidad < 1) return problem(422, 'Revisa el movimiento', 'validacion', { cantidad: ['Debe ser mayor que cero'] });
      variacion = -cantidad;
    } else if (tipo === 'ajuste') {
      if (cantidad === 0) return problem(422, 'Revisa el movimiento', 'validacion', { cantidad: ['Un ajuste suma o resta: no puede ser cero'] });
      variacion = cantidad;
    } else {
      if (cantidad < 0) return problem(422, 'Revisa el movimiento', 'validacion', { cantidad: ['Lo contado no puede ser negativo'] });
      variacion = cantidad - hay;
    }
    if (hay + variacion < 0) return problem(409, `No hay existencias suficientes: hay ${hay}`, 'conflicto');
    if (variacion === 0) return { status: 200, body: { id: null, variacion: 0, existencias: hay, alerta_id: null } };

    if (!s) {
      s = { almacen_id: almacen!.id, articulo_id: art!.id, cantidad: 0, reservada: 0 };
      this.datos.stock.push(s);
    }
    s.cantidad = hay + variacion;
    const id = String(Math.max(0, ...this.datos.movimientos.map((m) => Number(m.id))) + 1);
    this.datos.movimientos.unshift({ id, almacen_id: almacen!.id, almacen_codigo: almacen!.codigo, articulo_id: art!.id, articulo_codigo: art!.codigo,
      articulo_nombre: art!.nombre, tipo, cantidad, momento: new Date().toISOString(), observaciones: obs || null, origen_tipo: 'manual', origen_id: null,
      ubicacion_id: null, usuario_id: usuarioId });
    const alerta = this.revisarAlerta(s);
    return { status: 201, body: { id, variacion, existencias: s.cantidad, alerta_id: alerta } };
  }

  /** Abre la alerta si queda por debajo del umbral y no hay otra abierta; devuelve la nueva o null. */
  private revisarAlerta(s: Stock): string | null {
    if (s.cantidad >= this.umbral(s.articulo_id)) return null;
    if (this.datos.alertas.some((a) => a.almacen_id === s.almacen_id && a.articulo_id === s.articulo_id && a.estado === 'abierta')) return null;
    const a = ARTICULOS.find((x) => x.id === s.articulo_id)!;
    const id = String(Math.max(0, ...this.datos.alertas.map((x) => Number(x.id))) + 1);
    this.datos.alertas.unshift({ id, almacen_id: s.almacen_id, almacen_codigo: ALMACENES.find((x) => x.id === s.almacen_id)!.codigo, articulo_id: a.id,
      articulo_codigo: a.codigo, articulo_nombre: a.nombre, cantidad: s.cantidad, estado: 'abierta', momento: new Date().toISOString(), atendida_en: null, atendida_por: null });
    return id;
  }
}

function pagina<T>(all: T[], q: URLSearchParams) {
  const tam = Math.min(200, Math.max(1, Number(q.get('tam')) || 50));
  const p = Math.max(1, Number(q.get('pagina')) || 1);
  return { datos: all.slice((p - 1) * tam, p * tam), pagina: p, tam, total: all.length };
}
