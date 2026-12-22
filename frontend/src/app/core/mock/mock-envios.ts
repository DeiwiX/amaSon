import type { DestinoOrden, EstadoOrden, OrdenFicha, OrigenMercancia, RecogidaOrden, SeguimientoEnvio, TipoOrden } from '../../features/logistica/envios.api';
import { PASOS_RECORRIDO, recorridoDeOrigen, siguientesDe } from '../../features/logistica/envios.api';
import type { DireccionEnvio, Importe, Medidas, NuevoEnvioDirecto, TipoPaquete } from '../../features/envios-directos/envios-directos.api';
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
  'en_punto', 'entregada', 'en_centro', 'devuelta', 'incidencia', 'cancelada'];
/** Centro logístico al que vuelven las devoluciones (RN-08). Ficticio. */
const CENTRO: DestinoOrden = { destinatario: 'Centro logístico de Sevilla', linea1: 'Polígono Ficticio, nave 3', linea2: null, codigo_postal: '41016', localidad: 'Sevilla', provincia: 'Sevilla', pais: 'ES' };
/** Puntos de espera del mapa de demostración [PROPUESTA · RF-135, RN-26]. */
const ALMACEN_SEGUIMIENTO = { tipo: 'almacen', nombre: 'Centro logístico Málaga', localidad: null, latitud: 36.7213, longitud: -4.4214 } as const;
const ORIGEN_SEGUIMIENTO = { tipo: 'origen', nombre: null, latitud: 37.389, longitud: -5.984 } as const;
/** Peticiones al seguimiento público que se admiten por minuto antes de responder 429. */
export const LIMITE_SEGUIMIENTO = 60;

/** Tipos de paquete y tramos de partida, los mismos que siembra el servidor (RF-23, RF-24). Ficticios. */
export const TIPOS_PAQUETE_MOCK: TipoPaquete[] = [
  { codigo: 'CARTA', nombre: 'Carta o sobre', peso_max_g: 500, largo_max_mm: 353, ancho_max_mm: 250, alto_max_mm: 20, estado: 'alta', motivo_baja: null },
  { codigo: 'PAQ_PEQ', nombre: 'Paquete pequeño', peso_max_g: 2000, largo_max_mm: 400, ancho_max_mm: 300, alto_max_mm: 150, estado: 'alta', motivo_baja: null },
  { codigo: 'PAQ_MED', nombre: 'Paquete mediano', peso_max_g: 10000, largo_max_mm: 600, ancho_max_mm: 400, alto_max_mm: 400, estado: 'alta', motivo_baja: null },
  { codigo: 'PAQ_GRA', nombre: 'Paquete grande', peso_max_g: 30000, largo_max_mm: 1000, ancho_max_mm: 600, alto_max_mm: 600, estado: 'alta', motivo_baja: null },
];
/** [tipo, desde (sin incluir), hasta (incluido), céntimos]; el primer tramo incluye el 0. */
const TRAMOS_MOCK: [string, number, number, number][] = [
  ['CARTA', 0, 500, 350], ['PAQ_PEQ', 0, 2000, 595], ['PAQ_MED', 0, 5000, 895], ['PAQ_MED', 5000, 10000, 1195],
  ['PAQ_GRA', 0, 15000, 1495], ['PAQ_GRA', 15000, 30000, 1995],
];

/** Como envios::directos::dias_de_transporte: 2 en la misma provincia, 3 en España, 5 fuera. [PROVISIONAL · PI-31] */
export function diasDeTransporte(cpOrigen: string, cpDestino: string, pais = 'ES'): number {
  if (pais.toUpperCase() !== 'ES') return 5;
  return cpOrigen.slice(0, 2) === cpDestino.slice(0, 2) ? 2 : 3;
}

/** Datos propios de un envío directo (RF-145), aparte de la orden. */
interface DatosDirecto {
  clienteUsuarioId: string;
  tipo_paquete: string;
  peso_g: number;
  medidas: Medidas;
  precio: Importe;
}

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
  /** Punto de recogida al que va (RF-64): el destino pasa a ser su dirección. */
  punto?: PuntoDeEntregaMock;
}

/** Lo que Envíos necesita de un punto para llevarle paquetes (puntos::interfaz::PuntoDeEntrega). */
export interface PuntoDeEntregaMock {
  codigo: string;
  nombre_comercio: string;
  direccion: { linea1: string; codigo_postal: string; localidad: string; provincia: string; pais?: string | null };
  dias_custodia: number;
  capacidad_maxima: number;
}

/** Datos de la orden en el punto: cuál, cuándo llegó y quién la recogió (PI-45, PI-48). */
interface EnPunto {
  punto: PuntoDeEntregaMock;
  llegada_en: string | null;
  recogida?: { momento: string; nombre: string; documento: string };
}

/** Letra de control del DNI (también NIE con X, Y, Z delante). */
export function documentoValido(doc: string): boolean {
  const d = doc.replace(/[\s-]/g, '').toUpperCase();
  if (!/^[XYZ0-9]\d{7}[A-Z]$/.test(d)) return false;
  const n = Number(d.slice(0, 8).replace('X', '0').replace('Y', '1').replace('Z', '2'));
  return 'TRWAGMYFPDXBNJZSQVHLCKE'[n % 23] === d[8];
}

const DIA_MS = 86_400_000;
/** Las órdenes ficticias de «Mi punto» van aparte (901…) para no mover la numeración del resto. */
const ID_PUNTO = 901;

/** Campos que dependen del tipo y del origen; `siguientes` se calcula al responder. */
function base(tipo: TipoOrden, origen: OrigenMercancia) {
  const recorrido = tipo === 'directo' ? 'desde_vendedor' : recorridoDeOrigen(origen);
  return { tipo, orden_origen_id: null, motivo: null, pago_vuelta: 'no_aplica' as const, recorrido, pasos: [...PASOS_RECORRIDO[recorrido]], recogidas: [], siguientes: [] };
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
  /** Órdenes que van a un punto de recogida, por id de orden (RF-64). */
  private enPunto = new Map<string, EnPunto>();
  /** Envíos directos por id de orden (RF-145). */
  private directos = new Map<string, DatosDirecto>();
  /** Claves de la API para empresas (RF-147); la clave en claro no se guarda. */
  private credenciales: { id: string; cliente_id: string; nombre: string; prefijo: string; estado: 'activa' | 'revocada'; ultimo_uso_en: string | null; creado_en: string; revocada_en: string | null }[] = [];

  reset(): void {
    this.ordenes = seed();
    this.consultas = [];
    this.enPunto = new Map();
    this.directos = new Map();
    this.credenciales = [];
  }

  /**
   * Paquetes ficticios del punto `punto` (RF-06): uno en reparto, dos esperando (uno con el plazo
   * vencido) y uno recogido ayer. Los llama el simulado de puntos al arrancar.
   */
  sembrarPunto(punto: PuntoDeEntregaMock, ahora = new Date()): void {
    const hace = (dias: number) => new Date(ahora.getTime() - dias * DIA_MS).toISOString();
    const datos: [string, string, EstadoOrden, number][] = [
      ['PED-2051', 'Marta Ficticia Ruiz', 'en_reparto', 0],
      ['PED-2052', 'Jorge Muestra Pérez', 'en_punto', 1],
      ['PED-2053', 'Elena Prueba Soto', 'en_punto', 4],
      ['PED-2054', 'Raúl Ejemplo Díaz', 'entregada', 2],
    ];
    for (const [i, [pedido, nombre, estado, dias]] of datos.entries()) {
      const o = this.crearOrden({
        pedido_id: `P${pedido}`, pedido_codigo: pedido, unidades: 1, punto,
        destino: { destinatario: nombre, linea1: '', linea2: null, codigo_postal: '', localidad: '', provincia: '', pais: 'ES' },
      }, new Date(hace(dias + 2)), ID_PUNTO + i);
      const guardada = this.ordenes.find((x) => x.id === o.id)!;
      for (const e of ['en_preparacion', 'en_transito', 'en_reparto'] as EstadoOrden[]) this.mover(guardada, e, null, 'Nerea Castro Gil', hace(dias + 1));
      if (estado !== 'en_reparto') this.mover(guardada, 'en_punto', null, 'Sergio Pardo Lozano', hace(dias));
      if (estado === 'entregada') {
        this.enPunto.get(o.id)!.recogida = { momento: hace(1), nombre, documento: '12345678Z' };
        this.mover(guardada, 'entregada', null, punto.nombre_comercio, hace(1));
      }
    }
  }

  /** Como envios::interfaz::crear_orden: la orden entra «recibida» (admisión). */
  crearOrden(n: NuevaOrden, ahora = new Date(), idFijo?: number): OrdenFicha {
    const id = idFijo ?? this.siguienteId();
    const momento = ahora.toISOString();
    const origen = n.origen ?? 'almacen_propio';
    const recorrido = recorridoDeOrigen(origen, !!n.punto);
    const destino: DestinoOrden = n.punto
      ? { destinatario: n.destino.destinatario, linea1: n.punto.direccion.linea1, linea2: n.punto.nombre_comercio,
          codigo_postal: n.punto.direccion.codigo_postal, localidad: n.punto.direccion.localidad,
          provincia: n.punto.direccion.provincia, pais: n.punto.direccion.pais ?? 'ES' }
      : n.destino;
    const o: OrdenFicha = {
      ...base('entrega', origen), recorrido, pasos: [...PASOS_RECORRIDO[recorrido]],
      id: String(id), codigo: `ENV-${ahora.getUTCFullYear()}-${String(id).padStart(6, '0')}`,
      pedido_id: n.pedido_id, pedido_codigo: n.pedido_codigo, origen,
      almacen_id: origen === 'vendedor' ? null : n.almacen_id ?? 'ALM-SEV', destino,
      plazo_entrega: plazoHabil(ahora, origen === 'vendedor' ? 4 : 3), estado: 'recibida', unidades: n.unidades,
      recogidas: origen === 'vendedor' ? n.recogidas ?? [] : [],
      creada_en: momento, actualizada_en: momento, eventos: [{ estado: 'recibida', momento, nota: null, usuario_nombre: null }],
    };
    this.ordenes.push(o);
    if (n.punto) this.enPunto.set(o.id, { punto: n.punto, llegada_en: null });
    return structuredClone(o);
  }

  private siguienteId(): number {
    return this.ordenes.reduce((m, o) => (Number(o.id) < ID_PUNTO ? Math.max(m, Number(o.id)) : m), 0) + 1;
  }

  /** Órdenes que ocupan el punto: van hacia él o esperan en él (capacidad máxima). */
  ocupacion(codigoPunto: string): number {
    return this.ordenes.filter((o) => this.enPunto.get(o.id)?.punto.codigo === codigoPunto && !['entregada', 'devuelta', 'cancelada'].includes(o.estado)).length;
  }

  /**
   * Contadores de la ficha del punto (como envios::interfaz::contadores_punto, RF-64): servicios hacia
   * el punto sin los cancelados, los que ya han llegado al punto y los que el cliente ha recogido.
   */
  contadoresDePunto(codigoPunto: string): { servicios: number; entregados: number; recogidos: number } {
    const del = this.ordenes.filter((o) => this.enPunto.get(o.id)?.punto.codigo === codigoPunto && o.estado !== 'cancelada');
    return {
      servicios: del.length,
      entregados: del.filter((o) => !!this.enPunto.get(o.id)?.llegada_en || ['en_punto', 'entregada'].includes(o.estado)).length,
      recogidos: del.filter((o) => !!this.enPunto.get(o.id)?.recogida).length,
    };
  }

  /** GET /envios/mi-punto/paquetes del comercio del punto (P-14: sin teléfono, dirección ni contenido). */
  paquetesDePunto(punto: PuntoDeEntregaMock, ahora = new Date()): MockResult {
    const desde = ahora.getTime() - 7 * DIA_MS;
    const orden: EstadoOrden[] = ['en_punto', 'incidencia', 'en_reparto', 'en_transito', 'entregada'];
    const paquetes = this.ordenes
      .filter((o) => this.enPunto.get(o.id)?.punto.codigo === punto.codigo)
      .filter((o) => ['en_transito', 'en_reparto', 'en_punto', 'incidencia'].includes(o.estado)
        || (o.estado === 'entregada' && Date.parse(this.enPunto.get(o.id)?.recogida?.momento ?? '') >= desde))
      .sort((a, b) => orden.indexOf(a.estado) - orden.indexOf(b.estado) || Number(a.id) - Number(b.id))
      .map((o) => this.paqueteDePunto(o, ahora));
    return { status: 200, body: {
      punto_codigo: punto.codigo, nombre_comercio: punto.nombre_comercio, dias_custodia: punto.dias_custodia,
      capacidad_maxima: punto.capacidad_maxima, ocupacion: this.ocupacion(punto.codigo), paquetes,
    } };
  }

  private paqueteDePunto(o: OrdenFicha, ahora = new Date()) {
    const ep = this.enPunto.get(o.id)!;
    const llegada = ['en_punto', 'entregada', 'incidencia'].includes(o.estado) ? ep.llegada_en : null;
    const vence = llegada ? new Date(Date.parse(llegada) + ep.punto.dias_custodia * DIA_MS).toISOString() : null;
    return {
      codigo: o.codigo, destinatario: o.destino.destinatario ?? '', estado: o.estado, bultos: 1, llegada_en: llegada, vence_en: vence,
      plazo_vencido: o.estado === 'en_punto' && !!vence && Date.parse(vence) <= ahora.getTime(), recogido_en: ep.recogida?.momento ?? null,
    };
  }

  private ordenDePunto(punto: PuntoDeEntregaMock, codigo: string): OrdenFicha | undefined {
    const c = decodeURIComponent(codigo).trim().toUpperCase();
    return this.ordenes.find((o) => o.codigo === c && this.enPunto.get(o.id)?.punto.codigo === punto.codigo);
  }

  /** POST /envios/mi-punto/paquetes/{codigo}/llegada. */
  llegadaAPunto(punto: PuntoDeEntregaMock, codigo: string, usuario: string): MockResult {
    const o = this.ordenDePunto(punto, codigo);
    if (!o) return problem(404, 'No se ha encontrado', 'no_encontrado', undefined, undefined, 'no encontrado: paquete de tu punto');
    if (o.estado === 'en_punto') return problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, 'ese paquete ya está en tu punto');
    if (o.estado !== 'en_reparto' && o.estado !== 'incidencia') {
      return problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, 'ese paquete todavía no ha salido a reparto hacia tu punto');
    }
    this.mover(o, 'en_punto', null, usuario);
    return { status: 200, body: this.paqueteDePunto(o) };
  }

  /** POST /envios/mi-punto/paquetes/{codigo}/entrega con nombre, DNI o NIE y firma (PI-48). */
  entregaEnPunto(punto: PuntoDeEntregaMock, codigo: string, b: { nombre?: string; documento?: string; firma?: string }, usuario: string): MockResult {
    const campo = (c: string, d: string) => problem(422, 'Revisa los datos del formulario', 'validacion', { [c]: [`dato no válido en «${c}»: ${d}`] }, c, `dato no válido en «${c}»: ${d}`);
    const nombre = (b.nombre ?? '').trim();
    if (!nombre) return campo('nombre', 'es obligatorio');
    if (!documentoValido(b.documento ?? '')) return campo('documento', 'no es un DNI ni un NIE válido');
    if (!(b.firma ?? '').startsWith('data:image/png;base64,')) return campo('firma', 'falta la firma de quien recoge');
    const o = this.ordenDePunto(punto, codigo);
    if (!o) return problem(404, 'No se ha encontrado', 'no_encontrado', undefined, undefined, 'no encontrado: paquete de tu punto');
    if (o.estado !== 'en_punto') return problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, 'solo se entrega un paquete que está en tu punto');
    const momento = new Date().toISOString();
    this.enPunto.get(o.id)!.recogida = { momento, nombre, documento: (b.documento ?? '').replace(/[\s-]/g, '').toUpperCase() };
    this.mover(o, 'entregada', null, usuario, momento);
    return { status: 200, body: this.paqueteDePunto(o) };
  }

  /** Como envios::interfaz::crear_devolucion: solo de una entrega terminada y sin otra devolución viva. */
  crearDevolucion(pedidoId: string, motivo: string | null, ahora = new Date()): OrdenFicha | string {
    const entrega = this.ultima(pedidoId, 'entrega');
    if (!entrega || entrega.estado !== 'entregada') return 'Solo se puede devolver un pedido ya entregado';
    const previa = this.ultima(pedidoId, 'devolucion');
    if (previa && previa.estado !== 'cancelada') return `Ese pedido ya tiene la devolución ${previa.codigo}`;
    const id = this.siguienteId();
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
    // A un punto de recogida, lo que el repartidor entrega queda en el punto (RF-64).
    const estado: EstadoOrden = entregado ? (this.enPunto.has(o?.id ?? '') ? 'en_punto' : 'entregada') : 'incidencia';
    if (!o || o.estado === estado || o.estado === 'entregada' || o.estado === 'cancelada') return;
    this.mover(o, estado, nota, 'Sergio Pardo Lozano', momento);
  }

  /** /envios/ordenes* con sesión. */
  handle(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], usuario: string, usuarioId = usuario): MockResult | null {
    if (route.startsWith('/envios/credenciales-api')) {
      const r = this.claves(method, route, query, body, perms);
      return r.body !== undefined ? { ...r, body: structuredClone(r.body) } : r;
    }
    if (route.startsWith('/envios/directos')) {
      const r = this.misEnvios(method, route, query, body, perms, usuarioId, usuario);
      return r.body !== undefined ? { ...r, body: structuredClone(r.body) } : r;
    }
    const mio = route.match(/^\/envios\/mis-envios\/([^/]+)\/cancelacion$/);
    if (mio && method === 'POST') return this.cancelarMio(decodeURIComponent(mio[1]), body, perms);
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
    const m = route.match(/^\/envios\/ordenes\/([^/]+)(\/estado|\/preparada)?$/);
    if (!m) return problem(404, 'No se ha encontrado', 'no_encontrado');
    const o = this.ordenes.find((x) => x.id === decodeURIComponent(m[1]));
    if (!o) return problem(404, 'No encontramos esa orden de envío', 'no_encontrado');
    if (m[2] === '/preparada' && method === 'POST') {
      if (!perms.includes('envios.ordenes_gestionar')) return deny();
      if (o.estado !== 'en_preparacion') return problem(409, 'Solo se preparan los paquetes de una orden en preparación', 'conflicto');
      if (o.preparada_en) return problem(409, 'Los paquetes de esta orden ya estaban preparados', 'conflicto');
      o.preparada_en = new Date().toISOString();
      return { status: 200, body: vista(o) };
    }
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

  /** /envios/credenciales-api* (envios.credenciales_api_gestionar). Clave ficticia. */
  private claves(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[]): MockResult {
    if (!perms.includes('envios.credenciales_api_gestionar')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
    if (route === '/envios/credenciales-api' && method === 'GET') {
      const c = query.get('cliente_id');
      return { status: 200, body: this.credenciales.filter((k) => !c || k.cliente_id === c).slice().reverse() };
    }
    if (route === '/envios/credenciales-api' && method === 'POST') {
      const b = (body ?? {}) as { cliente_id?: string; nombre?: string };
      const nombre = (b.nombre ?? '').trim();
      if (!nombre) return problem(422, 'Revisa los datos del formulario', 'validacion', { nombre: ['es obligatorio'] }, 'nombre');
      if (!b.cliente_id) return problem(422, 'Revisa los datos del formulario', 'validacion', { cliente_id: ['no es un cliente de alta'] }, 'cliente_id');
      if (this.credenciales.filter((k) => k.cliente_id === b.cliente_id && k.estado === 'activa').length >= 5) {
        return problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, 'el cliente ya tiene 5 claves activas: revoca alguna');
      }
      const clave = Array.from({ length: 64 }, () => '0123456789abcdef'[Math.floor(Math.random() * 16)]).join('');
      const k = { id: String(this.credenciales.length + 1), cliente_id: b.cliente_id, nombre, prefijo: clave.slice(0, 8), estado: 'activa' as const,
        ultimo_uso_en: null, creado_en: new Date().toISOString(), revocada_en: null };
      this.credenciales.push(k);
      return { status: 201, body: { ...k, clave } };
    }
    const m = route.match(/^\/envios\/credenciales-api\/([^/]+)\/revocacion$/);
    const k = m ? this.credenciales.find((x) => x.id === decodeURIComponent(m[1])) : undefined;
    if (!m || method !== 'POST') return problem(404, 'No se ha encontrado', 'no_encontrado');
    if (!k) return problem(404, 'No encontramos esa credencial', 'no_encontrado');
    if (k.estado !== 'activa') return problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, 'esa credencial ya está revocada');
    k.estado = 'revocada';
    k.revocada_en = new Date().toISOString();
    return { status: 200, body: k };
  }

  /** Rutas públicas de los envíos directos: tipos de paquete y cotización (RF-145). */
  handlePublicDirectos(method: string, route: string, body: unknown, ahora = new Date()): MockResult | null {
    if (route === '/envios/tipos-paquete' && method === 'GET') return { status: 200, body: structuredClone(TIPOS_PAQUETE_MOCK) };
    if (route === '/envios/cotizacion' && method === 'POST') {
      const b = (body ?? {}) as Medidas & { tipo_paquete?: string; peso_g?: number; codigo_postal_origen?: string; codigo_postal_destino?: string; pais_destino?: string | null };
      const c = this.cotizar(b.tipo_paquete ?? '', Number(b.peso_g), b.codigo_postal_origen ?? '', b.codigo_postal_destino ?? '', b.pais_destino ?? 'ES', ahora, b);
      return 'status' in c ? c : { status: 200, body: c };
    }
    return null;
  }

  private cotizar(tipo: string, peso: number, cpOrigen: string, cpDestino: string, pais: string, ahora: Date, m: Medidas) {
    const campo = (c: string, d: string) => problem(422, 'Revisa los datos del formulario', 'validacion', { [c]: [`dato no válido en «${c}»: ${d}`] }, c, `dato no válido en «${c}»: ${d}`);
    const t = TIPOS_PAQUETE_MOCK.find((x) => x.codigo === tipo && x.estado === 'alta');
    if (!t) return campo('tipo_paquete', 'no es un tipo de paquete de alta');
    if (!Number.isInteger(peso) || peso <= 0) return campo('peso_g', 'debe ser mayor que 0');
    if (t.peso_max_g !== null && peso > t.peso_max_g) return campo('peso_g', `este tipo admite hasta ${t.peso_max_g} g`);
    const lados = [m.largo_mm, m.ancho_mm, m.alto_mm];
    if (lados.some((x) => x != null)) {
      if (!lados.every((x) => Number(x) > 0)) return campo('medidas', 'indica el largo, el ancho y el alto, los tres mayores que 0');
      // Se puede girar: el lado mayor contra el máximo mayor, como el servidor.
      const orden = (l: (number | null | undefined)[]) => l.map((x) => x ?? Infinity).sort((a, b) => a - b);
      const maximos = [t.largo_max_mm, t.ancho_max_mm, t.alto_max_mm];
      if (orden(lados).some((x, i) => x > orden(maximos)[i])) {
        return campo('medidas', `este tipo admite hasta ${maximos.map((x) => (x === null ? 'sin límite' : String(x / 10).replace('.', ','))).join(' × ')} cm: elige un tipo de paquete mayor`);
      }
    }
    if (!/^\d{5}$/.test(cpOrigen.trim())) return campo('codigo_postal_origen', 'debe tener 5 cifras');
    if (!cpDestino.trim()) return campo('codigo_postal_destino', 'es obligatorio');
    const tramo = TRAMOS_MOCK.filter(([tp, desde, hasta]) => tp === tipo && (desde < peso || desde === 0) && hasta >= peso).at(-1);
    if (!tramo) return problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, 'no hay tarifa vigente para ese tipo y peso');
    const dias = diasDeTransporte(cpOrigen.trim(), cpDestino.trim(), pais || 'ES');
    return { tipo_paquete: tipo, peso_g: peso, precio: { centimos: tramo[3], moneda: 'EUR' }, dias_laborables: dias, fecha_estimada: plazoHabil(ahora, dias) };
  }

  /** /envios/directos* del cliente (envios.mis_envios_contratar, ámbito propio). */
  private misEnvios(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], usuarioId: string, usuario: string): MockResult {
    if (!perms.includes('envios.mis_envios_contratar')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
    if (route === '/envios/directos' && method === 'GET') {
      const list = this.ordenes
        .filter((o) => this.directos.get(o.id)?.clienteUsuarioId === usuarioId)
        .sort((a, b) => b.creada_en.localeCompare(a.creada_en))
        .map((o) => { const { eventos: _e, recogidas: _r, siguientes: _s, ...r } = this.fichaDirecto(o); return r; });
      return { status: 200, body: page(list, query) };
    }
    if (route === '/envios/directos' && method === 'POST') return this.contratar((body ?? {}) as NuevoEnvioDirecto, usuarioId, usuario);
    const m = route.match(/^\/envios\/directos\/([^/]+)(\/pago|\/cancelacion)?$/);
    const o = m ? this.ordenes.find((x) => x.id === decodeURIComponent(m[1]) && this.directos.get(x.id)?.clienteUsuarioId === usuarioId) : undefined;
    if (!m || !o) return problem(404, 'No encontramos ese envío', 'no_encontrado');
    if (!m[2] && method === 'GET') return { status: 200, body: this.fichaDirecto(o) };
    const conflicto = (d: string) => problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, d);
    if (m[2] === '/pago' && method === 'POST') {
      if (o.estado === 'cancelada') return conflicto('el envío está cancelado');
      if (o.pago_vuelta !== 'pendiente') return conflicto('el envío ya está pagado');
      o.pago_vuelta = 'simulado';
      o.actualizada_en = new Date().toISOString();
      return { status: 200, body: this.fichaDirecto(o) };
    }
    if (m[2] === '/cancelacion' && method === 'POST') {
      if (!['recibida', 'recogida_pendiente'].includes(o.estado)) return conflicto('solo se cancela antes de la recogida');
      const motivo = ((body ?? {}) as { motivo?: string | null }).motivo?.trim() || null;
      this.mover(o, 'cancelada', motivo, usuario);
      return { status: 200, body: this.fichaDirecto(o) };
    }
    return problem(405, 'Método no permitido', 'no_permitido');
  }

  private contratar(b: NuevoEnvioDirecto, usuarioId: string, usuario: string, ahora = new Date()): MockResult {
    const campo = (c: string, d: string) => problem(422, 'Revisa los datos del formulario', 'validacion', { [c]: [`dato no válido en «${c}»: ${d}`] }, c, `dato no válido en «${c}»: ${d}`);
    const dir = (d: DireccionEnvio | null | undefined, c: string): DestinoOrden | MockResult => {
      if (!d) return campo(c, 'es obligatoria');
      for (const k of ['destinatario', 'linea1', 'codigo_postal', 'localidad', 'provincia'] as const) {
        if (!(d[k] ?? '').trim()) return campo(`${c}.${k}`, 'es obligatorio');
      }
      return { destinatario: d.destinatario.trim(), linea1: d.linea1.trim(), linea2: d.linea2?.trim() || null, codigo_postal: d.codigo_postal.trim(),
        localidad: d.localidad.trim(), provincia: d.provincia.trim(), pais: (d.pais || 'ES').toUpperCase() };
    };
    const destino = dir(b.destino, 'destino');
    if ('status' in destino) return destino;
    // Sin recogida, la dirección de la ficha del cliente (aquí, una ficticia).
    const recogida = b.recogida ? dir(b.recogida, 'recogida')
      : { destinatario: usuario, linea1: 'Calle Ejemplo 12, 3º B', linea2: null, codigo_postal: '41010', localidad: 'Sevilla', provincia: 'Sevilla', pais: 'ES' };
    if ('status' in recogida) return recogida;
    const c = this.cotizar(b.tipo_paquete ?? '', Number(b.peso_g), recogida.codigo_postal, destino.codigo_postal, destino.pais ?? 'ES', ahora, b);
    if ('status' in c) return c;
    const id = this.siguienteId();
    const momento = ahora.toISOString();
    const codigo = `ENV-${ahora.getUTCFullYear()}-${String(id).padStart(6, '0')}`;
    const o: OrdenFicha = {
      ...base('directo', 'cliente'), recorrido: 'desde_vendedor', pasos: [...PASOS_RECORRIDO.desde_vendedor], pago_vuelta: 'pendiente',
      id: String(id), codigo, pedido_id: null, pedido_codigo: codigo, origen: 'cliente', almacen_id: null, destino,
      plazo_entrega: c.fecha_estimada, estado: 'recibida', unidades: 1,
      recogidas: [{ proveedor_id: null, direccion: recogida, telefono: b.recogida_telefono?.trim() || null, unidades: 1 }],
      creada_en: momento, actualizada_en: momento, eventos: [{ estado: 'recibida', momento, nota: null, usuario_nombre: usuario }],
    };
    this.ordenes.push(o);
    this.directos.set(o.id, { clienteUsuarioId: usuarioId, tipo_paquete: c.tipo_paquete, peso_g: c.peso_g, medidas: { largo_mm: b.largo_mm ?? null, ancho_mm: b.ancho_mm ?? null, alto_mm: b.alto_mm ?? null }, precio: c.precio });
    return { status: 201, body: this.fichaDirecto(o) };
  }

  private fichaDirecto(o: OrdenFicha) {
    const d = this.directos.get(o.id);
    return { ...vista(o), tipo_paquete: d?.tipo_paquete ?? null, peso_g: d?.peso_g ?? null, ...d?.medidas, precio: d?.precio ?? null, pagado: o.pago_vuelta === 'simulado' };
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
    if (!/^[A-Z]{2,4}-?\d{4,10}(-\d{1,10})?$/.test(n)) return problem(404, 'No encontramos ningún pedido con ese número', 'no_encontrado');
    // Un envío directo se sigue con el número de la orden, que hace de número de pedido (RF-145).
    const o = this.ordenes.filter((x) => x.pedido_codigo === n && (x.tipo === 'entrega' || x.tipo === 'directo')).at(-1);
    if (!o) return problem(404, 'No encontramos ningún pedido con ese número', 'no_encontrado');
    const body: SeguimientoEnvio = {
      numero_pedido: o.pedido_codigo, orden_codigo: o.codigo, estado: o.estado, pasos: o.pasos,
      destino: { codigo_postal: o.destino.codigo_postal, localidad: o.destino.localidad }, plazo_entrega: o.plazo_entrega,
      ...this.puntoDelSeguimiento(o),
      ubicacion: this.ubicacionDeEspera(o),
      // Sin notas: son internas de Logística.
      eventos: o.eventos.map(({ estado, momento }) => ({ estado, momento })),
    };
    return { status: 200, body };
  }

  private ubicacionDeEspera(o: OrdenFicha): SeguimientoEnvio['ubicacion'] {
    const recogida = o.recogidas[0];
    if (recogida) {
      return o.estado === 'recibida' || o.estado === 'recogida_pendiente'
        ? { ...ORIGEN_SEGUIMIENTO, localidad: recogida.direccion.localidad }
        : null;
    }
    return o.estado === 'recibida' || o.estado === 'en_preparacion' ? ALMACEN_SEGUIMIENTO : null;
  }

  private puntoDelSeguimiento(o: OrdenFicha): Pick<SeguimientoEnvio, 'punto_recogida' | 'recoger_antes_de'> {
    const ep = this.enPunto.get(o.id);
    if (!ep) return {};
    const { codigo, nombre_comercio, direccion } = ep.punto;
    const vence = o.estado === 'en_punto' && ep.llegada_en ? new Date(Date.parse(ep.llegada_en) + ep.punto.dias_custodia * DIA_MS).toISOString() : null;
    return { punto_recogida: { codigo, nombre_comercio, linea1: direccion.linea1, codigo_postal: direccion.codigo_postal, localidad: direccion.localidad }, recoger_antes_de: vence };
  }

  /** Como ServicioEnvios::cancelar_mi_envio: la orden de entrega más reciente del pedido (RF-74). */
  private cancelarMio(pedidoId: string, body: unknown, perms: string[]): MockResult {
    if (!perms.includes('envios.mis_envios_cancelar_devolver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
    const motivo = ((body ?? {}) as { motivo?: string | null }).motivo?.trim() || null;
    if ((motivo ?? '').length > 255) return problem(422, 'admite hasta 255 caracteres', 'validacion', { motivo: ['Como mucho 255 caracteres'] });
    const o = this.ordenes.filter((x) => x.pedido_id === pedidoId && x.tipo === 'entrega').at(-1);
    if (!o) return problem(404, 'No encontramos ese pedido', 'no_encontrado');
    if (!siguientesDe(o.recorrido, o.estado).includes('cancelada')) {
      return problem(409, `Este pedido ya no se puede cancelar: su envío está ${o.estado.replace('_', ' ')}`, 'conflicto');
    }
    const anterior = o.estado;
    this.mover(o, 'cancelada', motivo, '');
    return {
      status: 200,
      body: {
        pedido_id: o.pedido_id, pedido_codigo: o.pedido_codigo, orden_codigo: o.codigo, anterior,
        durante_reparto: anterior === 'en_transito' || anterior === 'en_reparto',
      },
    };
  }

  private mover(o: OrdenFicha, estado: EstadoOrden, nota: string | null, usuario: string, momento = new Date().toISOString()): void {
    if (estado === 'en_punto') {
      const ep = this.enPunto.get(o.id);
      if (ep) ep.llegada_en = momento;
    }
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
