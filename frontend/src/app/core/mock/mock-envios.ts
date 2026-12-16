import type { DestinoOrden, EstadoOrden, OrdenFicha, OrigenMercancia, RecogidaOrden, SeguimientoEnvio, TipoOrden } from '../../features/logistica/envios.api';
import { PASOS_RECORRIDO, recorridoDeOrigen, siguientesDe } from '../../features/logistica/envios.api';
import { MockResult, problem } from './mock-backend';

/**
 * Órdenes de envío simuladas con el contrato del módulo `envios` del backend (feature/HU-17-envios):
 * /envios/ordenes para Logística y /envios/seguimiento/{numero_pedido}, público y con límite de
 * peticiones (429). Las crea el Marketplace simulado al confirmar una compra (envios::interfaz::crear_orden).
 * Datos FICTICIOS (RF-06), en memoria. Los números de pedido son los de MockPedidos (PED-2038, PED-2017,
 * PED-2041 y los que se creen), así el recorrido escaparate → bandeja → seguimiento usa siempre el mismo.
 * [PROPUESTA · RL2]
 */

const ESTADOS: EstadoOrden[] = ['recibida', 'en_preparacion', 'recogida_pendiente', 'recogida', 'en_transito', 'en_reparto',
  'entregada', 'en_centro', 'devuelta', 'incidencia', 'cancelada'];
/** Centro logístico al que vuelven las devoluciones (RN-08). Ficticio. */
const CENTRO: DestinoOrden = { destinatario: 'Centro logístico de Sevilla', linea1: 'Polígono Ficticio, nave 3', linea2: null, codigo_postal: '41016', localidad: 'Sevilla', provincia: 'Sevilla', pais: 'ES' };
/** Peticiones al seguimiento público que se admiten por minuto antes de responder 429. */
export const LIMITE_SEGUIMIENTO = 60;

const sevilla = (destinatario: string, linea1: string, codigo_postal: string): DestinoOrden => ({ destinatario, linea1, linea2: null, codigo_postal, localidad: 'Sevilla', provincia: 'Sevilla', pais: 'ES' });

export interface NuevaOrden {
  pedido_id: string;
  pedido_codigo: string;
  unidades: number;
  destino: DestinoOrden;
  origen?: OrigenMercancia;
  almacen_id?: string | null;
  /** Dónde recoger lo que custodia el vendedor. [PROVISIONAL · PI-119, PI-120] */
  recogidas?: RecogidaOrden[];
}

/** Campos que dependen del tipo y del origen; `siguientes` se calcula al responder. */
function base(tipo: TipoOrden, origen: OrigenMercancia) {
  const recorrido = recorridoDeOrigen(origen);
  return { tipo, orden_origen_id: null, motivo: null, pago_vuelta: 'no_aplica' as const, recorrido, pasos: PASOS_RECORRIDO[recorrido], recogidas: [], siguientes: [] };
}

/** La orden tal como la devuelve el servidor, con los estados a los que puede pasar. */
function vista(o: OrdenFicha): OrdenFicha {
  return { ...o, siguientes: siguientesDe(o.recorrido, o.estado) };
}

function orden(id: number, pedido_id: string, pedido_codigo: string, unidades: number, destino: DestinoOrden, plazo: string,
  eventos: [EstadoOrden, string, string | null][]): OrdenFicha {
  const ultimo = eventos[eventos.length - 1];
  return {
    ...base('entrega', 'almacen_propio'),
    id: String(id), codigo: `ENV-2026-${String(id).padStart(6, '0')}`, pedido_id, pedido_codigo,
    origen: 'almacen_propio', almacen_id: 'ALM-SEV', destino, plazo_entrega: plazo, estado: ultimo[0], unidades,
    creada_en: eventos[0][1], actualizada_en: ultimo[1],
    eventos: eventos.map(([estado, momento, nota]) => ({ estado, momento, nota, usuario_nombre: estado === 'recibida' ? null : 'Nerea Castro Gil' })),
  };
}

function seed(): OrdenFicha[] {
  return [
    orden(1, '2', 'PED-2017', 1, sevilla('Andrés Muestra Lara', 'Avenida Demo 45', '41005'), '2026-12-11', [
      ['recibida', '2026-12-09T17:41:00Z', null], ['en_preparacion', '2026-12-10T08:00:00Z', null],
      ['en_transito', '2026-12-10T15:00:00Z', 'Sale hacia la plataforma de Sevilla'], ['en_reparto', '2026-12-11T08:05:00Z', null]]),
    orden(2, '1', 'PED-2038', 2, sevilla('Laura Prueba Gómez', 'Calle Ejemplo 12, 3º B', '41010'), '2026-12-11', [
      ['recibida', '2026-12-10T09:13:00Z', null], ['en_preparacion', '2026-12-10T10:00:00Z', null],
      ['en_transito', '2026-12-10T16:20:00Z', null], ['en_reparto', '2026-12-11T08:05:00Z', 'Ruta de la mañana']]),
    orden(3, '3', 'PED-2041', 3, sevilla('Laura Prueba Gómez', 'Calle Ejemplo 12, 3º B', '41010'), '2026-12-14', [
      ['recibida', '2026-12-11T11:06:00Z', null], ['en_preparacion', '2026-12-11T12:30:00Z', null]]),
  ];
}

/** Fecha AAAA-MM-DD a `dias` días de `desde`, saltando sábados y domingos. [PROVISIONAL: plazo fijo de 3 días hábiles] */
export function plazoHabil(desde: Date, dias = 3): string {
  const d = new Date(desde);
  let n = 0;
  while (n < dias) {
    d.setUTCDate(d.getUTCDate() + 1);
    if (d.getUTCDay() !== 0 && d.getUTCDay() !== 6) n++;
  }
  return d.toISOString().slice(0, 10);
}

export class MockEnvios {
  private ordenes: OrdenFicha[] = seed();
  private consultas: number[] = [];

  reset(): void {
    this.ordenes = seed();
    this.consultas = [];
  }

  /** Como envios::interfaz::crear_orden: la orden entra «recibida» (admisión). */
  crearOrden(n: NuevaOrden, ahora = new Date()): OrdenFicha {
    const id = this.ordenes.reduce((m, o) => Math.max(m, Number(o.id)), 0) + 1;
    const momento = ahora.toISOString();
    const origen = n.origen ?? 'almacen_propio';
    const o: OrdenFicha = {
      ...base('entrega', origen),
      id: String(id), codigo: `ENV-${ahora.getUTCFullYear()}-${String(id).padStart(6, '0')}`,
      pedido_id: n.pedido_id, pedido_codigo: n.pedido_codigo, origen,
      almacen_id: origen === 'vendedor' ? null : n.almacen_id ?? 'ALM-SEV', destino: n.destino,
      plazo_entrega: plazoHabil(ahora, origen === 'vendedor' ? 4 : 3), estado: 'recibida', unidades: n.unidades,
      recogidas: origen === 'vendedor' ? n.recogidas ?? [] : [],
      creada_en: momento, actualizada_en: momento, eventos: [{ estado: 'recibida', momento, nota: null, usuario_nombre: null }],
    };
    this.ordenes.push(o);
    return structuredClone(o);
  }

  /** Como envios::interfaz::crear_devolucion: solo de una entrega terminada y sin otra devolución viva. */
  crearDevolucion(pedidoId: string, motivo: string | null, ahora = new Date()): OrdenFicha | string {
    const entrega = this.ultima(pedidoId, 'entrega');
    if (!entrega || entrega.estado !== 'entregada') return 'Solo se puede devolver un pedido ya entregado';
    const previa = this.ultima(pedidoId, 'devolucion');
    if (previa && previa.estado !== 'cancelada') return `Ese pedido ya tiene la devolución ${previa.codigo}`;
    const id = this.ordenes.reduce((m, o) => Math.max(m, Number(o.id)), 0) + 1;
    const momento = ahora.toISOString();
    const o: OrdenFicha = {
      ...base('devolucion', 'cliente'),
      orden_origen_id: entrega.id, motivo, pago_vuelta: 'simulado',
      id: String(id), codigo: `DEV-${ahora.getUTCFullYear()}-${String(id).padStart(6, '0')}`,
      pedido_id: entrega.pedido_id, pedido_codigo: entrega.pedido_codigo, origen: 'cliente', almacen_id: 'ALM-SEV',
      destino: { ...CENTRO }, plazo_entrega: plazoHabil(ahora, 5), estado: 'recibida', unidades: entrega.unidades,
      recogidas: [{ proveedor_id: null, direccion: { ...entrega.destino }, telefono: null, unidades: entrega.unidades ?? 1 }],
      creada_en: momento, actualizada_en: momento, eventos: [{ estado: 'recibida', momento, nota: motivo, usuario_nombre: null }],
    };
    this.ordenes.push(o);
    return structuredClone(o);
  }

  private ultima(pedidoId: string, tipo: TipoOrden): OrdenFicha | undefined {
    return this.ordenes.filter((x) => x.pedido_id === pedidoId && x.tipo === tipo).at(-1);
  }

  /** Como envios::interfaz::estado_por_pedido: la entrega, con el momento en que se entregó. */
  estadoPorPedido(pedidoId: string): { orden_codigo: string; estado: EstadoOrden; plazo_entrega: string; entregada_en: string | null } | null {
    const o = this.ultima(pedidoId, 'entrega');
    return o ? { orden_codigo: o.codigo, estado: o.estado, plazo_entrega: o.plazo_entrega, entregada_en: o.estado === 'entregada' ? o.actualizada_en : null } : null;
  }

  /** La devolución más reciente del pedido, si la hay. */
  devolucionDe(pedidoId: string): { codigo: string; estado: EstadoOrden } | null {
    const o = this.ultima(pedidoId, 'devolucion');
    return o ? { codigo: o.codigo, estado: o.estado } : null;
  }

  /** El repartidor cerró la parada en «Mi reparto»: la orden lo refleja una sola vez. */
  aplicarResultadoReparto(pedidoCodigo: string, entregado: boolean, momento: string, nota: string | null): void {
    const o = this.ordenes.find((x) => x.pedido_codigo === pedidoCodigo && x.tipo === 'entrega');
    const estado: EstadoOrden = entregado ? 'entregada' : 'incidencia';
    if (!o || o.estado === estado || o.estado === 'entregada' || o.estado === 'cancelada') return;
    this.mover(o, estado, nota, 'Sergio Pardo Lozano', momento);
  }

  /** /envios/ordenes* con sesión. */
  handle(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], usuario: string): MockResult | null {
    if (!route.startsWith('/envios/ordenes')) return null;
    const r = this.route(method, route, query, body, perms, usuario);
    return r.body !== undefined ? { ...r, body: structuredClone(r.body) } : r;
  }

  private route(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], usuario: string): MockResult {
    const deny = () => problem(403, 'No tienes permiso para esta acción', 'prohibido');
    if (!perms.includes('envios.ordenes_ver')) return deny();
    if (route === '/envios/ordenes' && method === 'GET') {
      const estado = query.get('estado');
      const tipo = query.get('tipo');
      const q = (query.get('q') ?? '').trim().toLowerCase();
      if (estado && !ESTADOS.includes(estado as EstadoOrden)) return problem(422, 'Estado no válido', 'validacion', { estado: ['Estado no válido'] });
      const list = this.ordenes
        .filter((o) => (!estado || o.estado === estado) && (!tipo || o.tipo === tipo) && (!q || `${o.codigo} ${o.pedido_codigo} ${o.destino.destinatario ?? ''} ${o.destino.localidad} ${o.destino.codigo_postal}`.toLowerCase().includes(q)))
        .sort((a, b) => b.actualizada_en.localeCompare(a.actualizada_en))
        .map(({ eventos: _e, recogidas: _r, siguientes: _s, ...r }) => r);
      return { status: 200, body: page(list, query) };
    }
    const m = route.match(/^\/envios\/ordenes\/([^/]+)(\/estado)?$/);
    if (!m) return problem(404, 'No se ha encontrado', 'no_encontrado');
    const o = this.ordenes.find((x) => x.id === decodeURIComponent(m[1]));
    if (!o) return problem(404, 'No encontramos esa orden de envío', 'no_encontrado');
    if (!m[2] && method === 'GET') return { status: 200, body: vista(o) };
    if (m[2] && method === 'POST') {
      if (!perms.includes('envios.ordenes_gestionar')) return deny();
      const b = (body ?? {}) as { estado?: EstadoOrden; nota?: string | null };
      if (!b.estado || !ESTADOS.includes(b.estado)) return problem(422, 'Estado no válido', 'validacion', { estado: ['Estado no válido'] });
      if (b.estado === 'incidencia' && !b.nota?.trim()) return problem(422, 'Explica la incidencia', 'validacion', { nota: ['La nota es obligatoria al pasar a «incidencia»'] });
      if ((b.nota ?? '').length > 500) return problem(422, 'La nota es demasiado larga', 'validacion', { nota: ['Como mucho 500 caracteres'] });
      if (!siguientesDe(o.recorrido, o.estado).includes(b.estado)) {
        return problem(409, `Una orden ${o.estado.replace('_', ' ')} no puede pasar a ${b.estado.replace('_', ' ')}`, 'conflicto');
      }
      this.mover(o, b.estado, b.nota?.trim() || null, usuario);
      return { status: 200, body: vista(o) };
    }
    return problem(405, 'Método no permitido', 'no_permitido');
  }

  /**
   * GET /envios/seguimiento/{numero_pedido}, sin sesión. Solo código postal y localidad, nunca la
   * dirección exacta. Con más de LIMITE_SEGUIMIENTO consultas en un minuto responde 429.
   */
  seguimiento(numero: string, ahora = Date.now()): MockResult {
    this.consultas = this.consultas.filter((t) => ahora - t < 60_000);
    if (this.consultas.length >= LIMITE_SEGUIMIENTO) return problem(429, 'Demasiadas consultas: espera un minuto', 'demasiadas_peticiones');
    this.consultas.push(ahora);
    const n = numero.toUpperCase().replace(/\s+/g, '');
    if (!/^[A-Z]{2,4}-?\d{4,10}$/.test(n)) return problem(404, 'No encontramos ningún pedido con ese número', 'no_encontrado');
    const o = this.ordenes.filter((x) => x.pedido_codigo === n && x.tipo === 'entrega').at(-1);
    if (!o) return problem(404, 'No encontramos ningún pedido con ese número', 'no_encontrado');
    const body: SeguimientoEnvio = {
      numero_pedido: o.pedido_codigo, orden_codigo: o.codigo, estado: o.estado, pasos: o.pasos,
      destino: { codigo_postal: o.destino.codigo_postal, localidad: o.destino.localidad }, plazo_entrega: o.plazo_entrega,
      // Sin notas: son internas de Logística.
      eventos: o.eventos.map(({ estado, momento }) => ({ estado, momento })),
    };
    return { status: 200, body };
  }

  private mover(o: OrdenFicha, estado: EstadoOrden, nota: string | null, usuario: string, momento = new Date().toISOString()): void {
    o.estado = estado;
    o.actualizada_en = momento;
    o.eventos.push({ estado, momento, nota, usuario_nombre: usuario });
  }
}

function page<T>(all: T[], query: URLSearchParams) {
  const tam = Math.min(200, Math.max(1, Number(query.get('tam')) || 50));
  const pagina = Math.max(1, Number(query.get('pagina')) || 1);
  return { datos: all.slice((pagina - 1) * tam, pagina * tam), pagina, tam, total: all.length };
}
