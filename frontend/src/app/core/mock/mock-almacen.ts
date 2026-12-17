import { Alerta, Almacen, Existencia, Movimiento, TipoMovimiento } from '../../features/almacen/almacen.api';
import { MockResult, problem } from './mock-backend';
import { ARTICULOS } from './mock-pedidos';

/** Parámetro `stock.minimo_defecto` (PI-100: menos de 50 es bajo). */
export const UMBRAL_GENERAL = 50;
const TIPOS: TipoMovimiento[] = ['entrada', 'salida', 'ajuste', 'devolucion', 'inventario', 'merma'];

/** Hoy hay un solo almacén, el centro logístico (§1 de requisitos). */
const ALMACENES: Almacen[] = [{ id: '1', codigo: 'ALM-01', nombre: 'Centro logístico', estado: 'alta' }];

interface Stock {
  almacen_id: string;
  articulo_id: string;
  cantidad: number;
  reservada: number;
}

interface Datos {
  stock: Stock[];
  movimientos: Movimiento[];
  alertas: Alerta[];
  /** Umbral propio de cada artículo (en el servidor lo guarda el catálogo). */
  umbrales: Map<string, number>;
}

function semilla(): Datos {
  const s = (articulo_id: string, cantidad: number): Stock => ({ almacen_id: '1', articulo_id, cantidad, reservada: 0 });
  // Los artículos 4 y 5 están por debajo del mínimo general; el 6 tiene un mínimo propio de 10.
  const stock = [s('1', 142), s('2', 118), s('3', 95), s('4', 30), s('5', 40), s('6', 12)];
  const hace = (h: number) => new Date(Date.now() - h * 3_600_000).toISOString();
  let n = 0;
  const mov = (articulo_id: string, tipo: TipoMovimiento, cantidad: number, horas: number, observaciones: string | null = null): Movimiento => {
    const art = ARTICULOS.find((x) => x.id === articulo_id)!;
    return { id: String(++n), almacen_id: '1', almacen_codigo: 'ALM-01', articulo_id, articulo_codigo: art.codigo, articulo_nombre: art.nombre,
      tipo, cantidad, momento: hace(horas), observaciones, origen_tipo: 'manual', origen_id: null, ubicacion_id: null, usuario_id: '2' };
  };
  const movimientos = [
    mov('1', 'entrada', 150, 72, 'Albarán del proveedor PRV-000001'),
    mov('4', 'entrada', 60, 70),
    mov('1', 'salida', -8, 30, 'Pedido PED-2026-000038'),
    mov('4', 'salida', -29, 20, 'Pedidos del Marketplace'),
    mov('4', 'merma', -1, 5, 'Llegó rota'),
  ].reverse();
  const alerta = (id: string, articulo_id: string, cantidad: number, horas: number): Alerta => {
    const art = ARTICULOS.find((x) => x.id === articulo_id)!;
    return { id, almacen_id: '1', almacen_codigo: 'ALM-01', articulo_id, articulo_codigo: art.codigo, articulo_nombre: art.nombre,
      cantidad, estado: 'abierta', momento: hace(horas), atendida_en: null, atendida_por: null };
  };
  return { stock, movimientos, alertas: [alerta('1', '4', 30, 5), alerta('2', '5', 40, 30)], umbrales: new Map([['6', 10]]) };
}

/**
 * Almacén simulado (módulo `almacen`), con las reglas de `backend/modulos/almacen/src/dominio.rs`:
 * entradas y devoluciones suman, salidas y mermas restan, el ajuste lleva signo, el inventario es lo
 * contado (se guarda la diferencia, y 200 sin movimiento si coincide) y nunca se queda en negativo (409).
 * Basado en el simulado de juanjito05 (PR 101).
 */
export class MockAlmacen {
  private datos = semilla();

  reset(): void {
    this.datos = semilla();
  }

  handle(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], usuarioId: string): MockResult | null {
    if (!route.startsWith('/almacen/')) return null;
    const has = (p: string) => perms.includes(p);
    const deny = () => problem(403, 'No tienes permiso para esta acción', 'prohibido');

    if (route === '/almacen/almacenes' && method === 'GET') {
      if (!has('almacen.existencias_ver')) return deny();
      const estado = query.get('estado');
      return { status: 200, body: pagina(ALMACENES.filter((a) => !estado || a.estado === estado), query) };
    }
    if (route === '/almacen/existencias' && method === 'GET') {
      if (!has('almacen.existencias_ver')) return deny();
      return { status: 200, body: pagina(this.existencias(query), query) };
    }
    if (route === '/almacen/movimientos' && method === 'GET') {
      if (!has('almacen.existencias_ver')) return deny();
      const [alm, art, tipo, desde, hasta] = ['almacen_id', 'articulo_id', 'tipo', 'desde', 'hasta'].map((k) => query.get(k));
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
      const [estado, alm, art] = ['estado', 'almacen_id', 'articulo_id'].map((k) => query.get(k));
      const lista = this.datos.alertas
        .filter((a) => (!estado || a.estado === estado) && (!alm || a.almacen_id === alm) && (!art || a.articulo_id === art))
        .sort((a, b) => b.momento.localeCompare(a.momento));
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
      if (v !== null && (!Number.isInteger(v) || v < 0)) {
        return problem(422, 'Umbral no válido', 'validacion', { stock_minimo: ['Un número entero de cero o más'] });
      }
      if (v === null) this.datos.umbrales.delete(id);
      else this.datos.umbrales.set(id, v);
      const abiertas = this.datos.stock.filter((s) => s.articulo_id === id).map((s) => this.revisarAlerta(s)).filter((x): x is string => !!x);
      return { status: 200, body: { alertas_abiertas: abiertas } };
    }
    return problem(404, 'No se ha encontrado', 'no_encontrado');
  }

  private umbral(articuloId: string): number {
    return this.datos.umbrales.get(articuloId) ?? UMBRAL_GENERAL;
  }

  private existencias(q: URLSearchParams): Existencia[] {
    const [alm, art] = [q.get('almacen_id'), q.get('articulo_id')];
    const buscar = (q.get('buscar') ?? '').trim().toLowerCase();
    const conAlerta = q.get('con_alerta') === 'true';
    return this.datos.stock
      .map((s) => {
        const a = ARTICULOS.find((x) => x.id === s.articulo_id)!;
        const almacen = ALMACENES.find((x) => x.id === s.almacen_id)!;
        const alerta = this.datos.alertas.find((x) => x.almacen_id === s.almacen_id && x.articulo_id === s.articulo_id && x.estado === 'abierta');
        const umbral = this.umbral(s.articulo_id);
        const e: Existencia & { _texto: string } = {
          almacen_id: s.almacen_id, almacen_codigo: almacen.codigo, articulo_id: a.id, articulo_codigo: a.codigo, articulo_nombre: a.nombre,
          cantidad: s.cantidad, cantidad_reservada: s.reservada, disponible: Math.max(0, s.cantidad - s.reservada), umbral,
          bajo_minimo: s.cantidad < umbral, alerta_id: alerta?.id ?? null, _texto: `${a.codigo} ${a.nombre}`.toLowerCase(),
        };
        return e;
      })
      .filter((e) => (!alm || e.almacen_id === alm) && (!art || e.articulo_id === art) && (!buscar || e._texto.includes(buscar)) && (!conAlerta || !!e.alerta_id))
      .sort((a, b) => a.articulo_codigo.localeCompare(b.articulo_codigo) || a.almacen_codigo.localeCompare(b.almacen_codigo))
      .map(({ _texto: _t, ...e }) => e);
  }

  private registrar(b: Record<string, unknown>, usuarioId: string): MockResult {
    const errores: Record<string, string[]> = {};
    const almacen = ALMACENES.find((x) => x.id === String(b['almacen_id'] ?? '') && x.estado === 'alta');
    const art = ARTICULOS.find((x) => x.id === String(b['articulo_id'] ?? ''));
    const tipo = b['tipo'] as TipoMovimiento;
    const cantidad = Number(b['cantidad']);
    const obs = typeof b['observaciones'] === 'string' ? (b['observaciones'] as string).trim() : '';
    if (!almacen) errores['almacen_id'] = ['Elige un almacén de alta'];
    if (!art) errores['articulo_id'] = ['Elige un artículo'];
    if (!TIPOS.includes(tipo)) errores['tipo'] = ['Tipo de movimiento no válido'];
    if (!Number.isInteger(cantidad)) errores['cantidad'] = ['Indica una cantidad entera'];
    if (obs.length > 255) errores['observaciones'] = ['Como mucho 255 caracteres'];
    if (Object.keys(errores).length) return problem(422, 'Revisa el movimiento', 'validacion', errores);

    let s = this.datos.stock.find((x) => x.almacen_id === almacen!.id && x.articulo_id === art!.id);
    const hay = s?.cantidad ?? 0;
    let variacion: number;
    if (tipo === 'entrada' || tipo === 'devolucion' || tipo === 'salida' || tipo === 'merma') {
      if (cantidad < 1) return problem(422, 'Revisa el movimiento', 'validacion', { cantidad: ['Debe ser mayor que cero'] });
      variacion = tipo === 'salida' || tipo === 'merma' ? -cantidad : cantidad;
    } else if (tipo === 'ajuste') {
      if (cantidad === 0) return problem(422, 'Revisa el movimiento', 'validacion', { cantidad: ['Un ajuste suma o resta: no puede ser cero'] });
      variacion = cantidad;
    } else {
      if (cantidad < 0) return problem(422, 'Revisa el movimiento', 'validacion', { cantidad: ['Lo contado no puede ser negativo'] });
      variacion = cantidad - hay;
    }
    if (hay + variacion < 0) return problem(409, `No hay tantas unidades: hay ${hay}`, 'conflicto');
    if (variacion === 0) return { status: 200, body: { id: null, variacion: 0, existencias: hay, alerta_id: null } };

    if (!s) {
      s = { almacen_id: almacen!.id, articulo_id: art!.id, cantidad: 0, reservada: 0 };
      this.datos.stock.push(s);
    }
    s.cantidad = hay + variacion;
    const id = String(Math.max(0, ...this.datos.movimientos.map((m) => Number(m.id))) + 1);
    // Como el servidor: se guarda la variación con signo (la salida de 5 es −5; el recuento, la diferencia).
    this.datos.movimientos.unshift({
      id, almacen_id: almacen!.id, almacen_codigo: almacen!.codigo, articulo_id: art!.id, articulo_codigo: art!.codigo, articulo_nombre: art!.nombre,
      tipo, cantidad: variacion, momento: new Date().toISOString(), observaciones: obs || null,
      origen_tipo: tipo === 'inventario' ? 'inventario' : 'manual', origen_id: null, ubicacion_id: null, usuario_id: usuarioId,
    });
    const alerta = this.revisarAlerta(s);
    return { status: 201, body: { id, variacion, existencias: s.cantidad, alerta_id: alerta } };
  }

  /** Abre la alerta si queda por debajo del umbral y no hay otra abierta; devuelve la nueva o null. */
  private revisarAlerta(s: Stock): string | null {
    if (s.cantidad >= this.umbral(s.articulo_id)) return null;
    if (this.datos.alertas.some((a) => a.almacen_id === s.almacen_id && a.articulo_id === s.articulo_id && a.estado === 'abierta')) return null;
    const a = ARTICULOS.find((x) => x.id === s.articulo_id)!;
    const id = String(Math.max(0, ...this.datos.alertas.map((x) => Number(x.id))) + 1);
    this.datos.alertas.unshift({
      id, almacen_id: s.almacen_id, almacen_codigo: ALMACENES.find((x) => x.id === s.almacen_id)!.codigo, articulo_id: a.id,
      articulo_codigo: a.codigo, articulo_nombre: a.nombre, cantidad: s.cantidad, estado: 'abierta', momento: new Date().toISOString(),
      atendida_en: null, atendida_por: null,
    });
    return id;
  }
}

function pagina<T>(all: T[], q: URLSearchParams) {
  const tam = Math.min(200, Math.max(1, Number(q.get('tam')) || 50));
  const p = Math.max(1, Number(q.get('pagina')) || 1);
  return { datos: all.slice((p - 1) * tam, p * tam), pagina: p, tam, total: all.length };
}
