import type {
  ArticuloListado,
  Canal,
  Direccion,
  EstadoPedido,
  Importe,
  LineaPedido,
  PedidoFicha,
  PedidoNuevo,
} from '../../features/pedidos/pedidos.api';
import { MockResult, problem } from './mock-backend';
import { FOTOS_ARTICULOS } from './mock-fotos';
import { ClienteMock, MockTerceros } from './mock-terceros';

/**
 * Pedidos simulados con el mismo contrato que el módulo `pedidos` del backend Rust
 * (/pedidos/pedidos, /pedidos/mis-pedidos, /catalogo/articulos); los clientes, de MockTerceros.
 * Datos FICTICIOS (RF-06), en memoria: se pierden al recargar.
 */

const EUR = (centimos: number) => ({ centimos, moneda: 'EUR' });

/** Artículos del catálogo simulado; el escaparate del Marketplace usa los mismos (mock-marketplace.ts). */
export const ARTICULOS: ArticuloListado[] = [
  ['1', 'ART-000101', 'Auriculares inalámbricos', 3999],
  ['2', 'ART-000102', 'Funda de portátil 15"', 1890],
  ['3', 'ART-000103', 'Lámpara LED de escritorio', 2450],
  ['4', 'ART-000104', 'Mochila impermeable', 4500],
  ['5', 'ART-000105', 'Cargador USB-C 65 W', 2999],
  ['6', 'ART-000106', 'Libro «Guía de Sevilla»', 1595],
].map(([id, codigo, nombre, precio]) => ({
  id: id as string, codigo: codigo as string, nombre: nombre as string, precio_venta: EUR(precio as number),
  impuesto: (id as string) === '6' ? 'IVA_SUPERREDUCIDO' : 'IVA_GENERAL', porcentaje_impuesto: (id as string) === '6' ? 4 : 21,
  gestiona_stock: true, estado: 'alta',
}));

const CANALES: Canal[] = ['portal', 'telefono', 'correo', 'otro'];
const ESTADOS: EstadoPedido[] = ['en_preparacion', 'preparado', 'enviado', 'en_reparto', 'recibido', 'problema', 'cancelado'];
/** Desde cada estado, a cuáles se puede pasar (provisional hasta PI-12). */
const SIGUIENTES: Record<EstadoPedido, EstadoPedido[]> = {
  en_preparacion: ['preparado', 'problema'],
  preparado: ['enviado', 'problema'],
  enviado: ['en_reparto', 'problema'],
  en_reparto: ['recibido', 'problema'],
  recibido: [],
  problema: ['en_preparacion', 'preparado', 'enviado', 'en_reparto'],
  cancelado: [],
};

function linea(n: number, articuloId: string, cantidad: number, descuento = 0): LineaPedido {
  const a = ARTICULOS.find((x) => x.id === articuloId)!;
  const base = Math.round(a.precio_venta.centimos * cantidad * (1 - descuento / 100));
  const impuesto = Math.round((base * a.porcentaje_impuesto) / 100);
  return {
    linea: n, articulo_id: a.id, articulo_codigo: a.codigo, articulo_nombre: a.nombre, cantidad,
    precio_unitario: { ...a.precio_venta }, descuento_pct: descuento, porcentaje_impuesto: a.porcentaje_impuesto,
    importes: { base: EUR(base), impuesto: EUR(impuesto), total: EUR(base + impuesto) },
  };
}

function ficha(clientes: ClienteMock[], id: string, codigo: string, clienteId: string, momento: string, canal: Canal, estado: EstadoPedido,
  lineas: LineaPedido[], observaciones?: string): PedidoFicha {
  const c = clientes.find((x) => x.id === clienteId)!;
  const suma = (k: 'base' | 'impuesto' | 'total') => EUR(lineas.reduce((s, l) => s + l.importes[k].centimos, 0));
  return {
    id, codigo, cliente_id: c.id, cliente_codigo: c.codigo, cliente_nombre: [c.nombre, c.apellidos].filter(Boolean).join(' '),
    momento, canal, estado, servicio: estado === 'recibido' ? 'completo' : 'pendiente', numero_lineas: lineas.length,
    importes: { base: suma('base'), impuesto: suma('impuesto'), total: suma('total') },
    direccion_entrega_id: `d${c.id}`, direccion_entrega: c.direccion,
    ...(observaciones ? { observaciones } : {}), lineas,
  };
}

function seed(c: ClienteMock[]): PedidoFicha[] {
  return [
    ficha(c, '1', 'PED-2038', '1', '2026-12-10T09:12:00Z', 'portal', 'en_reparto', [linea(1, '1', 1), linea(2, '5', 1)]),
    ficha(c, '2', 'PED-2017', '3', '2026-12-09T17:40:00Z', 'telefono', 'en_reparto', [linea(1, '4', 1)]),
    ficha(c, '3', 'PED-2041', '1', '2026-12-11T11:05:00Z', 'portal', 'en_preparacion', [linea(1, '6', 2), linea(2, '3', 1)]),
    ficha(c, '4', 'PED-2029', '2', '2026-12-05T08:30:00Z', 'correo', 'recibido', [linea(1, '2', 4, 10), linea(2, '5', 4, 10)], 'Entregar en horario de taller.'),
    ficha(c, '5', 'PED-2033', '1', '2026-11-28T19:02:00Z', 'portal', 'recibido', [linea(1, '3', 1)]),
    ficha(c, '6', 'PED-2035', '3', '2026-12-07T10:15:00Z', 'portal', 'problema', [linea(1, '1', 2)], 'Dirección incompleta: falta el piso.'),
    ficha(c, '7', 'PED-2021', '2', '2026-11-20T12:00:00Z', 'telefono', 'cancelado', [linea(1, '4', 3)]),
  ];
}

export class MockPedidos {
  /** Los clientes son los de `terceros`: un cliente dado de alta allí ya sale en «Nuevo pedido». */
  private pedidos: PedidoFicha[];
  private seq = 2042;
  /** Artículos cuya mercancía la tiene el vendedor (HU-21). La guía se pide al distribuidor. [PROVISIONAL · PI-120] */
  private origenes: Record<string, 'almacen_propio' | 'vendedor'> = { '6': 'vendedor' };
  /** Artículos dados de alta en el simulado y cambios en las fichas (RF-05). */
  private altas: ArticuloListado[] = [];
  private cambiosFicha: Record<string, Partial<ArticuloListado> & { fabricante?: string | null }> = {};
  /** Unidades libres en almacén; lo conecta MockBackend con el almacén simulado (RF-114). */
  disponible: (articuloId: string) => number = () => 0;
  /** Proveedores del artículo; lo conecta MockBackend con las compras simuladas (RF-113). */
  proveedoresDe: (articuloId: string) => { precio_compra?: Importe }[] = () => [];
  /** Foto de cada artículo (URL); null si se quitó. [PROPUESTA · RF-142] */
  private fotos: Record<string, string | null> = { ...FOTOS_ARTICULOS };

  constructor(private readonly terceros: MockTerceros = new MockTerceros()) {
    this.pedidos = seed(terceros.clientes);
  }

  reset(): void {
    this.pedidos = seed(this.terceros.clientes);
    this.seq = 2042;
    this.origenes = { '6': 'vendedor' };
    this.fotos = { ...FOTOS_ARTICULOS };
    this.altas = [];
    this.cambiosFicha = {};
  }

  /** Catálogo con las altas y los cambios del simulado. */
  private catalogo(): (ArticuloListado & { origen_stock: string; fabricante?: string | null })[] {
    return [...ARTICULOS, ...this.altas].map((a) => ({ ...a, ...this.cambiosFicha[a.id], origen_stock: this.origenStock(a.id), imagen: this.foto(a.id) }));
  }

  /** Pedidos guardados, para la facturación simulada (como `pedidos::interfaz`). Solo lectura. */
  lista(): readonly PedidoFicha[] {
    return this.pedidos;
  }

  /** Dónde está la mercancía del artículo (como catalogo::interfaz). */
  origenStock(articuloId: string): 'almacen_propio' | 'vendedor' {
    return this.origenes[articuloId] ?? 'almacen_propio';
  }

  /** Validación de la ficha como el servidor (422 con el campo); `alta` exige los obligatorios. */
  private erroresFicha(b: { nombre?: string; precio_venta?: Importe; impuesto?: string }, alta: boolean): MockResult | null {
    const errores: Record<string, string[]> = {};
    if ((alta || b.nombre !== undefined) && !b.nombre?.trim()) errores['nombre'] = ['Es obligatorio'];
    if (alta || b.precio_venta !== undefined) {
      const c = b.precio_venta?.centimos;
      if (c === undefined || !Number.isInteger(c) || c < 0) errores['precio_venta'] = ['No puede ser negativo'];
    }
    if ((alta || b.impuesto !== undefined) && !b.impuesto?.trim()) errores['impuesto'] = ['Es obligatorio'];
    return Object.keys(errores).length ? problem(422, 'Algún dato no es válido', 'validacion', errores) : null;
  }

  /** Foto del artículo (como catalogo::interfaz), o null. [PROPUESTA · RF-142] */
  foto(articuloId: string): string | null {
    return this.fotos[articuloId] ?? null;
  }

  /** /pedidos/* y /catalogo/articulos. `userId` es la cuenta con sesión. */
  handle(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], userId: string): MockResult | null {
    // Como por HTTP: cada respuesta es una copia, nunca el objeto guardado.
    const r = this.route(method, route, query, body, perms, userId);
    return r && r.body !== undefined ? { ...r, body: structuredClone(r.body) } : r;
  }

  private route(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], userId: string): MockResult | null {
    const has = (p: string) => perms.includes(p);
    const deny = () => problem(403, 'No tienes permiso para esta acción', 'prohibido');

    if (route === '/catalogo/articulos' && method === 'GET') {
      if (!has('catalogo.articulos_ver') && !has('pedidos.pedidos_crear')) return deny();
      const q = (query.get('buscar') ?? '').toLowerCase();
      const desde = query.get('precio_desde');
      const hasta = query.get('precio_hasta');
      const conExistencias = query.get('con_existencias');
      const lista = this.catalogo().filter((a) =>
        `${a.codigo} ${a.nombre}`.toLowerCase().includes(q) &&
        (desde === null || a.precio_venta.centimos >= Number(desde)) &&
        (hasta === null || a.precio_venta.centimos <= Number(hasta)) &&
        (conExistencias === null || (this.disponible(a.id) > 0) === (conExistencias === 'true')));
      return { status: 200, body: page(lista, query) };
    }
    if (route === '/catalogo/articulos' && method === 'POST') {
      if (!has('catalogo.articulos_crear')) return deny();
      const b = (body ?? {}) as { nombre?: string; precio_venta?: Importe; impuesto?: string; fabricante?: string | null };
      const errores = this.erroresFicha(b, true);
      if (errores) return errores;
      const id = String(1000 + this.altas.length);
      const a: ArticuloListado & { fabricante?: string | null } = {
        id, codigo: `ART-${id.padStart(6, '0')}`, nombre: b.nombre!.trim(), precio_venta: EUR(b.precio_venta!.centimos),
        impuesto: b.impuesto!, porcentaje_impuesto: 21, gestiona_stock: true, estado: 'alta', fabricante: b.fabricante ?? null,
      };
      this.altas.push(a);
      return { status: 201, body: { id, codigo: a.codigo } };
    }
    const foto = route.match(/^\/catalogo\/articulos\/([^/]+)\/imagen$/);
    if (foto && (method === 'PUT' || method === 'DELETE')) {
      // Foto del artículo [PROPUESTA · RF-142]: en el simulado se guarda en memoria.
      if (!has('catalogo.articulos_modificar')) return deny();
      const a = [...ARTICULOS, ...this.altas].find((x) => x.id === decodeURIComponent(foto[1]));
      if (!a) return problem(404, 'No encontramos ese artículo', 'no_encontrado');
      if (method === 'DELETE') {
        if (!this.fotos[a.id]) return problem(404, 'Ese artículo no tiene foto', 'no_encontrado');
        this.fotos[a.id] = null;
        return { status: 204 };
      }
      if (!(body instanceof Blob) || !body.size) return problem(422, 'No es una imagen válida', 'validacion', { fichero: ['Está vacío'] });
      const url = typeof URL.createObjectURL === 'function' ? URL.createObjectURL(body) : `blob:simulado-${a.id}`;
      this.fotos[a.id] = url;
      return { status: 200, body: { imagen: url } };
    }
    const art = route.match(/^\/catalogo\/articulos\/([^/]+)$/);
    if (art && method === 'GET') {
      if (!has('catalogo.articulos_ver')) return deny();
      const a = this.catalogo().find((x) => x.id === decodeURIComponent(art[1]));
      if (!a) return problem(404, 'No encontramos ese artículo', 'no_encontrado');
      // El precio de compra solo va a quien mantiene los artículos (QA-21, RNF-05).
      const conPrecio = has('catalogo.articulos_modificar');
      const proveedores = this.proveedoresDe(a.id).map(({ precio_compra, ...p }) => (conPrecio ? { ...p, precio_compra } : p));
      return { status: 200, body: { ...a, proveedores } };
    }
    if (art && method === 'PATCH') {
      if (!has('catalogo.articulos_modificar')) return deny();
      const a = this.catalogo().find((x) => x.id === decodeURIComponent(art[1]));
      if (!a) return problem(404, 'No encontramos ese artículo', 'no_encontrado');
      const b = (body ?? {}) as { origen_stock?: string; nombre?: string; precio_venta?: Importe; impuesto?: string; fabricante?: string | null };
      // Dónde está la mercancía (HU-21). [PROVISIONAL · PI-119, PI-120]
      if (b.origen_stock !== undefined) {
        if (b.origen_stock !== 'almacen_propio' && b.origen_stock !== 'vendedor') {
          return problem(422, 'Origen no válido', 'validacion', { origen_stock: ['Debe ser almacen_propio o vendedor'] });
        }
        this.origenes[a.id] = b.origen_stock;
      }
      const errores = this.erroresFicha(b, false);
      if (errores) return errores;
      const cambio = { ...this.cambiosFicha[a.id] };
      if (b.nombre !== undefined) cambio.nombre = b.nombre.trim();
      if (b.precio_venta !== undefined) cambio.precio_venta = EUR(b.precio_venta.centimos);
      if (b.impuesto !== undefined) cambio.impuesto = b.impuesto;
      if (b.fabricante !== undefined) cambio.fabricante = b.fabricante;
      this.cambiosFicha[a.id] = cambio;
      return { status: 200, body: this.catalogo().find((x) => x.id === a.id) };
    }
    // ---- Cliente: solo sus pedidos (HU-10, HU-11) ----
    if (route.startsWith('/pedidos/mis-pedidos')) {
      if (!has('pedidos.mis_pedidos_ver')) return deny();
      const cliente = this.terceros.clientes.find((c) => c.usuarioId === userId);
      const mios = this.pedidos.filter((p) => p.cliente_id === cliente?.id);
      const m = route.match(/^\/pedidos\/mis-pedidos\/([^/]+)$/);
      if (m && method === 'GET') {
        const p = mios.find((x) => x.id === decodeURIComponent(m[1]));
        return p ? { status: 200, body: p } : problem(404, 'No encontramos ese pedido', 'no_encontrado');
      }
      if (route === '/pedidos/mis-pedidos' && method === 'GET') {
        const estado = query.get('estado');
        return { status: 200, body: page(sorted(mios.filter((p) => !estado || p.estado === estado)).map(resumen), query) };
      }
      return problem(404, 'No se ha encontrado', 'no_encontrado');
    }

    if (!route.startsWith('/pedidos/pedidos')) return null;

    // ---- Gestión (HU-09, HU-12) ----
    if (route === '/pedidos/pedidos' && method === 'GET') {
      if (!has('pedidos.pedidos_ver')) return deny();
      const estado = query.get('estado'), canal = query.get('canal'), q = (query.get('buscar') ?? '').toLowerCase();
      const desde = query.get('desde'), hasta = query.get('hasta');
      const errors: Record<string, string[]> = {};
      if (desde && !/^\d{4}-\d{2}-\d{2}$/.test(desde)) errors['desde'] = ['Fecha no válida'];
      if (hasta && !/^\d{4}-\d{2}-\d{2}$/.test(hasta)) errors['hasta'] = ['Fecha no válida'];
      if (desde && hasta && desde > hasta) errors['hasta'] = ['La fecha final es anterior a la inicial'];
      if (Object.keys(errors).length) return problem(422, 'Revisa los filtros', 'validacion', errors);
      const list = this.pedidos.filter((p) =>
        (!estado || p.estado === estado) && (!canal || p.canal === canal) &&
        (!q || `${p.codigo} ${p.cliente_codigo} ${p.cliente_nombre}`.toLowerCase().includes(q)) &&
        (!desde || p.momento.slice(0, 10) >= desde) && (!hasta || p.momento.slice(0, 10) <= hasta));
      return { status: 200, body: page(sorted(list).map(resumen), query) };
    }
    if (route === '/pedidos/pedidos' && method === 'POST') {
      if (!has('pedidos.pedidos_crear')) return deny();
      return this.create((body ?? {}) as PedidoNuevo);
    }

    const m = route.match(/^\/pedidos\/pedidos\/([^/]+)(?:\/(estado|cancelar))?$/);
    const p = m ? this.pedidos.find((x) => x.id === decodeURIComponent(m[1])) : undefined;
    if (!m) return problem(404, 'No se ha encontrado', 'no_encontrado');
    if (!p) return problem(404, 'No encontramos ese pedido', 'no_encontrado');
    if (!m[2] && method === 'GET') return has('pedidos.pedidos_ver') ? { status: 200, body: p } : deny();
    if (m[2] === 'estado' && method === 'POST') {
      if (!has('pedidos.pedidos_modificar')) return deny();
      const estado = (body as { estado?: EstadoPedido })?.estado;
      if (!estado || !ESTADOS.includes(estado)) return problem(422, 'Estado no válido', 'validacion', { estado: ['Estado no válido'] });
      if (!SIGUIENTES[p.estado].includes(estado)) return problem(409, `Un pedido ${p.estado.replace('_', ' ')} no puede pasar a ${estado.replace('_', ' ')}`, 'conflicto');
      p.estado = estado;
      p.servicio = estado === 'recibido' ? 'completo' : 'pendiente';
      return { status: 204 };
    }
    if (m[2] === 'cancelar' && method === 'POST') {
      if (!has('pedidos.pedidos_dar_baja')) return deny();
      if (p.estado === 'recibido' || p.estado === 'cancelado') return problem(409, 'Este pedido ya no se puede cancelar', 'conflicto');
      if (!(query.get('motivo') ?? '').trim()) return problem(422, 'Indica el motivo', 'validacion', { motivo: ['Indica el motivo de la cancelación'] });
      p.estado = 'cancelado';
      p.observaciones = [p.observaciones, `Cancelado: ${query.get('motivo')}`].filter(Boolean).join(' · ');
      return { status: 204 };
    }
    return problem(405, 'Método no permitido', 'no_permitido');
  }

  /**
   * Como pedidos::interfaz::crear_pedido_marketplace: canal «marketplace», precio e impuesto copiados
   * del catálogo (RN-22). Lo llama solo el Marketplace simulado, que ya ha validado las líneas.
   */
  crearPedidoMarketplace(clienteId: string, lineas: { articulo_id: string; cantidad: number }[]): PedidoFicha {
    const id = String(this.pedidos.length + 1);
    const p = ficha(this.terceros.clientes, id, `PED-${this.seq++}`, clienteId, new Date().toISOString(), 'marketplace', 'en_preparacion',
      lineas.map((l, i) => linea(i + 1, l.articulo_id, l.cantidad)));
    this.pedidos.push(p);
    return structuredClone(p);
  }

  private create(b: PedidoNuevo): MockResult {
    const errors: Record<string, string[]> = {};
    const cliente = this.terceros.clientes.find((c) => c.id === b.cliente_id && c.estado === 'alta');
    if (!cliente) errors['cliente_id'] = ['Elige el cliente'];
    if (!CANALES.includes(b.canal)) errors['canal'] = ['Elige el canal'];
    if (!Array.isArray(b.lineas) || !b.lineas.length) errors['lineas'] = ['Añade al menos un artículo'];
    else b.lineas.forEach((l, i) => {
      if (!ARTICULOS.some((a) => a.id === l.articulo_id)) errors[`lineas[${i}].articulo_id`] = ['El artículo no existe'];
      if (!Number.isInteger(l.cantidad) || l.cantidad < 1 || l.cantidad > 9999) errors[`lineas[${i}].cantidad`] = ['Cantidad entre 1 y 9999'];
      if (l.descuento_pct != null && (l.descuento_pct < 0 || l.descuento_pct > 100)) errors[`lineas[${i}].descuento_pct`] = ['Descuento entre 0 y 100'];
    });
    if (Object.keys(errors).length) return problem(422, 'Revisa los datos del pedido', 'validacion', errors);
    const id = String(this.pedidos.length + 1);
    const codigo = `PED-${this.seq++}`;
    this.pedidos.push(ficha(this.terceros.clientes, id, codigo, cliente!.id, new Date().toISOString(), b.canal, 'en_preparacion',
      b.lineas.map((l, i) => linea(i + 1, l.articulo_id, l.cantidad, l.descuento_pct ?? 0)), b.observaciones?.trim() || undefined));
    return { status: 201, body: { id, codigo } };
  }
}

function resumen(p: PedidoFicha) {
  const { direccion_entrega_id: _i, direccion_entrega: _d, observaciones: _o, lineas: _l, ...r } = p;
  return r;
}

function sorted(list: PedidoFicha[]): PedidoFicha[] {
  return [...list].sort((a, b) => b.momento.localeCompare(a.momento));
}

function page<T>(all: T[], query: URLSearchParams) {
  const tam = Math.min(200, Math.max(1, Number(query.get('tam')) || 50));
  const pagina = Math.max(1, Number(query.get('pagina')) || 1);
  return { datos: all.slice((pagina - 1) * tam, pagina * tam), pagina, tam, total: all.length };
}
