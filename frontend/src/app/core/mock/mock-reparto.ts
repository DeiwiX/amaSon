import { DocType, Relation, docError, normalizeDoc } from '../../shared/documento';
import type { DeliveryAuthorization } from '../../features/tracking/tracking.api';
import type { AuthorizedPerson, DeliveryResult, DeliveryRoute, DeliveryStop } from '../../features/reparto/reparto.api';
import { MockResult, problem } from './mock-backend';

/**
 * Reparto simulado: la ruta del día del repartidor, el registro de entregas con documento y firma
 * (PI-52) y la autorización de otra persona desde el seguimiento público (PI-51, PI-49).
 * [PROPUESTA · VALIDAR con el Product Owner y el backend] El servidor Rust aún no tiene el módulo
 * `reparto`; los datos son ficticios y viven en memoria (se pierden al recargar).
 */

/** Pedido → envío y código de verificación (el que llega en el aviso al destinatario). */
const ENVIOS: Record<string, { pedido: string; codigo: string }> = {
  'AMS-2038': { pedido: 'PED-2038', codigo: 'V2038' },
  'AMS-2017': { pedido: 'PED-2017', codigo: 'V2017' },
};

const RELACIONES: Relation[] = ['vecino', 'familiar', 'companero', 'otro'];
const DOC_TIPOS: DocType[] = ['dni', 'nie', 'pasaporte'];
const RESULTADOS: DeliveryResult[] = ['entregado', 'ausente', 'rechazado', 'direccion_erronea', 'otro'];
/** El aviso «el repartidor está en tu puerta» se considera vigente 15 minutos. */
const PUERTA_MS = 15 * 60_000;
/** Tras 5 códigos erróneos para un pedido, se bloquea 15 minutos. */
const MAX_FALLOS = 5;

interface Autorizacion extends AuthorizedPerson {
  docNumber: string;
  at: string;
}

function seedRoute(): DeliveryRoute {
  const hoy = new Date();
  const hora = (h: number, m: number) => new Date(hoy.getFullYear(), hoy.getMonth(), hoy.getDate(), h, m).toISOString();
  const stop = (n: number, tracking: string, line1: string, cp: string, lat: number, lng: number, name: string, phone: string, eta: string): DeliveryStop => ({
    id: `p${n}`, order: n, type: 'entrega', status: 'pendiente', eta, doneAt: null,
    address: { line1, line2: null, postalCode: cp, city: 'Sevilla', lat, lng },
    recipient: { name, phone },
    authorized: null, absenceNoticeAt: null,
    packages: [{ id: `pq${n}`, qr: `QR-${tracking}`, tracking, type: 'caja', weightKg: 1.2 + n / 10 }],
    attempt: null,
  });
  return {
    id: 'r1', date: hoy.toISOString().slice(0, 10), status: 'en_curso',
    vehicle: { plate: '0000-DEM', model: 'Furgoneta de demostración' },
    position: { lat: 37.399, lng: -5.962, kmh: 0, at: hoy.toISOString() },
    stops: [
      stop(1, 'AMS-2038', 'Calle Ejemplo 12, 3º B', '41010', 37.384, -6.004, 'Rocío Ejemplo Vidal', '600 000 001', hora(10, 15)),
      stop(2, 'AMS-2017', 'Avenida Demo 45', '41005', 37.3842, -5.9705, 'Andrés Muestra Lara', '600 000 002', hora(10, 40)),
      stop(3, 'AMS-3003', 'Plaza Ficticia 3, bajo', '41003', 37.3925, -5.9845, 'Taller Demo Norte', '600 000 003', hora(11, 5)),
      stop(4, 'AMS-3004', 'Calle Prueba 8, 1º A', '41002', 37.396, -5.993, 'Pilar Ficticia Ruiz', '600 000 004', hora(11, 30)),
    ],
  };
}

/** Envíos listos en el centro y sin ruta (GET /reparto/ordenes-sin-ruta). Datos ficticios. */
function libresIniciales() {
  return [
    { orden_id: '901', codigo: 'ENV-2026-000901', destinatario: 'Marta Ficticia Gil', codigo_postal: '41011', localidad: 'Sevilla', paquetes: 2 },
    { orden_id: '902', codigo: 'ENV-2026-000902', destinatario: 'Comercio Demo Sur', codigo_postal: '41007', localidad: 'Sevilla', paquetes: 1 },
  ];
}

export class MockReparto {
  private route = seedRoute();
  private autorizaciones = new Map<string, Autorizacion>();
  private avisos = new Map<string, string>();
  private firmas = new Map<string, string>();
  /** Fotos del justificante de las entregas fallidas, por parada (bloque 6 de la hoja). */
  private fotos = new Map<string, string>();
  private fallos = new Map<string, number[]>();
  private seq = 0;
  /** Simulador del reparto (GET/PUT /reparto/simulador, ADR-0023): arranca apagado. */
  private simulador = simuladorInicial();
  /** Repartidor de la ruta simulada (empleado 3, Sergio) y envíos listos sin ruta. */
  private repartidorId = '3';
  private libres = libresIniciales();

  reset(): void {
    this.repartidorId = '3';
    this.libres = libresIniciales();
    this.route = seedRoute();
    this.simulador = simuladorInicial();
    this.autorizaciones.clear();
    this.avisos.clear();
    this.firmas.clear();
    this.fotos.clear();
    this.fallos.clear();
  }

  /** Rutas privadas del repartidor (/reparto/*). Devuelve null si la ruta no es suya. */
  handle(method: string, route: string, body: unknown, perms: string[], q = new URLSearchParams()): MockResult | null {
    if (!route.startsWith('/reparto')) return null;
    if (route === '/reparto/simulador') return this.handleSimulador(method, body, perms);
    const rutas = this.handleRutas(method, route, body, perms, q);
    if (rutas) return rutas;
    if (!perms.includes('reparto.mis_rutas_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
    if (method === 'GET' && route === '/reparto/ruta') return { status: 200, body: { route: this.view() } };

    const m = route.match(/^\/reparto\/paradas\/([^/]+)\/(autorizacion|aviso-ausencia|entrega|firma)$/);
    if (!m) return problem(404, 'No se ha encontrado', 'no_encontrado');
    const stop = this.route.stops.find((s) => s.id === decodeURIComponent(m[1]));
    if (!stop) return problem(404, 'Parada no encontrada en tu ruta', 'no_encontrado');
    const tracking = stop.packages[0].tracking;

    if (method === 'GET' && m[2] === 'autorizacion') {
      return { status: 200, body: { authorized: this.person(tracking), absenceNoticeAt: this.avisos.get(tracking) ?? null } };
    }
    if (method === 'POST' && m[2] === 'aviso-ausencia') {
      if (stop.status !== 'pendiente') return problem(409, 'Esta parada ya está cerrada', 'conflicto');
      const at = new Date().toISOString();
      this.avisos.set(tracking, at);
      return { status: 201, body: { sent: true, at } };
    }
    if (method === 'GET' && m[2] === 'firma') {
      const png = this.firmas.get(stop.id);
      return png ? { status: 200, body: dataUrlToBlob(png) } : problem(404, 'Esta parada no tiene firma', 'no_encontrado');
    }
    if (method === 'POST' && m[2] === 'entrega') {
      if (!perms.includes('reparto.mis_entregas_registrar')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
      return this.confirm(stop, tracking, (body ?? {}) as Record<string, unknown>);
    }
    return problem(404, 'No se ha encontrado', 'no_encontrado');
  }

  /**
   * «Rutas» (ADR-0023): GET /reparto/rutas, POST /reparto/planificar, iniciar/cerrar y decisiones,
   * con el contrato de openapi.json. La ruta simulada es la de hoy de Sergio (empleado 3, furgoneta 1).
   */
  private handleRutas(method: string, route: string, body: unknown, perms: string[], q: URLSearchParams): MockResult | null {
    // Servicios por punto (bloque 2 de la hoja): en la demo, solo el listado, vacío.
    if (method === 'GET' && route === '/reparto/servicios') {
      if (!perms.includes('reparto.rutas_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
      return { status: 200, body: { datos: [], pagina: 1, tam: Number(q.get('tam') ?? 50), total: 0 } };
    }
    // Foto del justificante: solo quien ve las pruebas de entrega (RN-02); el resto, 403.
    const jm = method === 'GET' ? route.match(/^\/reparto\/paradas\/([^/]+)\/justificante$/) : null;
    if (jm) {
      if (!perms.includes('reparto.pruebas_entrega_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
      const foto = this.fotos.get(decodeURIComponent(jm[1]));
      return foto ? { status: 200, body: dataUrlToBlob(foto) } : problem(404, 'No se ha encontrado la foto del justificante', 'no_encontrado');
    }
    const esRutas = route === '/reparto/rutas' || route === '/reparto/planificar' || route === '/reparto/decisiones'
      || route === '/reparto/ordenes-sin-ruta'
      || /^\/reparto\/(rutas|decisiones)\/[^/]+\/(iniciar|cerrar|aceptar|posponer|paradas)$/.test(route)
      || (method === 'PATCH' && /^\/reparto\/(rutas|paradas)\/[^/]+$/.test(route));
    if (!esRutas) return null;
    const prohibido = () => problem(403, 'No tienes permiso para esta acción', 'prohibido');
    if (!perms.includes('reparto.rutas_ver')) return prohibido();
    if (method === 'GET' && route === '/reparto/rutas') {
      const fecha = q.get('fecha') ?? this.route.date;
      return { status: 200, body: fecha === this.route.date ? [this.rutaApi()] : [] };
    }
    if (method === 'GET' && route === '/reparto/decisiones') return { status: 200, body: [] };
    if (method === 'GET' && route === '/reparto/ordenes-sin-ruta') return { status: 200, body: this.libres };
    if (method === 'POST' && route === '/reparto/planificar') {
      if (!perms.includes('reparto.rutas_crear')) return prohibido();
      const fecha = ((body ?? {}) as { fecha?: string }).fecha ?? this.route.date;
      if (fecha === this.route.date) return problem(409, 'Ese día ya tiene rutas', 'conflicto');
      return { status: 201, body: { fecha, rutas: [], paradas: 0, sin_hueco: [], sin_coordenadas: [] } };
    }
    if (!perms.includes('reparto.rutas_modificar')) return prohibido();
    const b = (body ?? {}) as Record<string, unknown>;
    if (method === 'PATCH' && route === `/reparto/rutas/${this.route.id}`) {
      if (this.route.status !== 'planificada') return problem(409, 'Solo se cambia el repartidor de una ruta que aún no ha empezado', 'conflicto');
      this.repartidorId = String(b['repartidor_id'] ?? this.repartidorId);
      return { status: 200, body: this.rutaApi() };
    }
    const pm = route.match(/^\/reparto\/paradas\/([^/]+)$/);
    if (method === 'PATCH' && pm) {
      const p = this.route.stops.find((x) => x.id === decodeURIComponent(pm[1]));
      const otra = this.route.stops.find((x) => x.order === Number(b['orden']));
      if (!p || p.status !== 'pendiente') return problem(409, 'Solo se mueve una parada pendiente', 'conflicto');
      if (!otra || otra.status !== 'pendiente') return problem(422, 'Dato no válido', 'validacion', undefined, 'orden', 'debe ser la posición de otra parada pendiente');
      [p.order, otra.order] = [otra.order, p.order];
      this.route.stops.sort((x, y) => x.order - y.order);
      return { status: 200, body: this.rutaApi() };
    }
    if (method === 'POST' && route === `/reparto/rutas/${this.route.id}/paradas`) {
      const o = this.libres.find((x) => x.orden_id === b['orden_id']);
      if (!o) return problem(409, 'La orden no está lista', 'conflicto');
      this.libres = this.libres.filter((x) => x !== o);
      const n = this.route.stops.length + 1;
      this.route.stops.push({
        id: `p${n}`, order: n, type: 'entrega', status: 'pendiente', eta: null, doneAt: null,
        address: { line1: 'Calle Ficticia', line2: null, postalCode: o.codigo_postal, city: o.localidad, lat: null, lng: null },
        recipient: { name: o.destinatario, phone: null }, authorized: null, absenceNoticeAt: null,
        packages: [{ id: `pq${n}`, qr: `QR-${o.codigo}`, tracking: o.codigo, type: 'caja', weightKg: 1 }], attempt: null,
      });
      return { status: 201, body: { ruta: this.rutaApi(), fuera_de_ruta: false } };
    }
    const m = route.match(/^\/reparto\/rutas\/([^/]+)\/(iniciar|cerrar)$/);
    if (method === 'POST' && m) {
      if (decodeURIComponent(m[1]) !== this.route.id) return problem(404, 'Ruta no encontrada', 'no_encontrado');
      const de = m[2] === 'iniciar' ? 'planificada' : 'en_curso';
      if (this.route.status !== de) return problem(409, `La ruta no está ${de.replace('_', ' ')}`, 'conflicto');
      this.route.status = m[2] === 'iniciar' ? 'en_curso' : 'finalizada';
      return { status: 200, body: this.rutaApi() };
    }
    return problem(404, 'No se ha encontrado', 'no_encontrado');
  }

  /** La ruta simulada con la forma de RutaApi. */
  private rutaApi() {
    const r = this.route;
    return {
      id: r.id, fecha: r.date, estado: r.status, repartidor_id: this.repartidorId, vehiculo_id: '1', zona_id: null, codigo_servicio: 'MLG-F-000014', version: 1,
      distancia_estimada_m: 18_400, duracion_estimada_s: 9_000, inicio_real: null, fin_real: null,
      paradas: r.stops.map((p) => ({
        id: p.id, orden: p.order, tipo: p.type, estado: p.status, hora_estimada: p.eta, hora_real: p.doneAt,
        direccion: p.address.line1, codigo_postal: p.address.postalCode, destinatario: p.recipient.name,
        orden_codigo: p.packages[0]?.tracking ?? null, orden_id: null, justificante: this.fotos.has(p.id),
      })),
    };
  }

  /** «Tráfico» (PI-34): lo ve quien ve rutas; lo cambia quien gestiona los parámetros (P-07). */
  private handleSimulador(method: string, body: unknown, perms: string[]): MockResult {
    if (!perms.includes('reparto.rutas_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
    if (method === 'GET') return { status: 200, body: { ...this.simulador } };
    if (method !== 'PUT') return problem(404, 'No se ha encontrado', 'no_encontrado');
    if (!perms.includes('ident.parametros_gestionar')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
    const b = (body ?? {}) as { activo?: boolean; velocidad?: number };
    if (b.velocidad !== undefined && !(Number.isInteger(b.velocidad) && b.velocidad >= 1 && b.velocidad <= 1000)) {
      return problem(422, 'Dato no válido', 'validacion', undefined, 'velocidad', 'la velocidad va de 1 a 1000');
    }
    if (b.activo === true && !this.simulador.desde) this.simulador.desde = new Date().toISOString();
    if (b.activo !== undefined) this.simulador.activo = b.activo;
    if (b.velocidad !== undefined) this.simulador.velocidad = b.velocidad;
    return { status: 200, body: { ...this.simulador } };
  }

  /** Bloque `authorization` del seguimiento público del envío. */
  trackingInfo(tracking: string): DeliveryAuthorization {
    const stop = this.stopOf(tracking);
    const a = this.autorizaciones.get(tracking);
    const aviso = this.avisos.get(tracking);
    return {
      canAuthorize: !!stop && stop.status === 'pendiente' && !!ENVIOS[tracking],
      doorNoticeAt: aviso && Date.now() - Date.parse(aviso) < PUERTA_MS ? aviso : null,
      current: a ? { name: initials(a.name), relation: a.relation, docType: a.docType, docMasked: a.docMasked, at: a.at } : null,
    };
  }

  /** Si la parada del envío ya se cerró, cómo acabó (para el estado del seguimiento público). */
  outcome(tracking: string): { delivered: boolean; at: string; note: string | null } | null {
    const s = this.stopOf(tracking);
    if (!s?.attempt) return null;
    return { delivered: s.attempt.result === 'entregado', at: s.attempt.at, note: s.attempt.byAuthorization ? 'Recibido por la persona autorizada' : null };
  }

  /** POST /seguimiento/pedidos/{numero}/autorizacion[/anular] (público, sin sesión). */
  handlePublic(method: string, route: string, body: unknown, trackingOf: (pedido: string) => string | undefined): MockResult | null {
    const m = route.match(/^\/seguimiento\/pedidos\/([^/]+)\/autorizacion(\/anular)?$/);
    if (method !== 'POST' || !m) return null;
    const tracking = trackingOf(decodeURIComponent(m[1]).toUpperCase().replace(/\s+/g, ''));
    if (!tracking) return problem(404, 'No encontramos ningún pedido con ese número', 'no_encontrado');
    if (!this.trackingInfo(tracking).canAuthorize) return problem(409, 'Este pedido ya no admite cambios en la entrega', 'conflicto');
    const b = (body ?? {}) as Record<string, unknown>;

    const bloqueo = this.checkCode(tracking, b['verificationCode']);
    if (bloqueo) return bloqueo;

    if (m[2]) {
      if (!this.autorizaciones.delete(tracking)) return problem(404, 'No hay ninguna persona autorizada', 'no_encontrado');
      return { status: 200, body: this.trackingInfo(tracking) };
    }

    const errors: Record<string, string[]> = {};
    const name = String(b['name'] ?? '').trim().replace(/\s+/g, ' ');
    const relation = b['relation'] as Relation;
    const docType = b['docType'] as DocType;
    const docNumber = normalizeDoc(String(b['docNumber'] ?? ''));
    if (name.length < 5 || !name.includes(' ') || name.length > 150) errors['name'] = ['Escribe su nombre y al menos un apellido'];
    if (!RELACIONES.includes(relation)) errors['relation'] = ['Elige quién es'];
    if (!DOC_TIPOS.includes(docType)) errors['docType'] = ['Elige el tipo de documento'];
    else {
      const e = docError(docType, docNumber);
      if (e) errors['docNumber'] = [e];
    }
    if (b['consent'] !== true) errors['consent'] = ['Confirma que esta persona está de acuerdo'];
    if (Object.keys(errors).length) return problem(422, 'Revisa los datos', 'validacion', errors);

    // Solo una autorización activa por envío: la nueva sustituye a la anterior.
    this.autorizaciones.set(tracking, {
      id: `au-${++this.seq}`, name, relation, docType, docNumber, docMasked: mask(docNumber),
      notes: typeof b['notes'] === 'string' && b['notes'].trim() ? b['notes'].trim().slice(0, 255) : null,
      at: new Date().toISOString(),
    });
    return { status: 201, body: this.trackingInfo(tracking) };
  }

  private confirm(stop: DeliveryStop, tracking: string, b: Record<string, unknown>): MockResult {
    if (stop.status !== 'pendiente') return problem(409, 'Esta parada ya está cerrada', 'conflicto');
    const errors: Record<string, string[]> = {};
    const result = String(b['result'] ?? '') as DeliveryResult;
    const notes = typeof b['notes'] === 'string' ? b['notes'].trim().slice(0, 1000) : '';
    if (!RESULTADOS.includes(result)) errors['result'] = ['Resultado no válido'];

    const entregado = result === 'entregado';
    const docType = String(b['docType'] ?? '') as DocType;
    const docNumber = normalizeDoc(String(b['docNumber'] ?? ''));
    const receiverName = String(b['receiverName'] ?? '').trim();
    const refused = b['refusedToSign'] === true;
    const signature = String(b['signature'] ?? '');
    if (entregado) {
      if (receiverName.length < 2 || receiverName.length > 150) errors['receiverName'] = ['Escribe el nombre de quien recibe'];
      if (!DOC_TIPOS.includes(docType)) errors['docType'] = ['Elige el tipo de documento'];
      else {
        const e = docError(docType, docNumber);
        if (e) errors['docNumber'] = [e];
      }
      if (refused) {
        if (!notes) errors['notes'] = ['Explica por qué no firma'];
      } else if (!/^data:image\/png;base64,[A-Za-z0-9+/=]{200,}$/.test(signature)) {
        errors['signature'] = ['Falta la firma del cliente'];
      }
    } else if (result === 'otro' && !notes) {
      errors['notes'] = ['Explica qué ha pasado'];
    }
    // Otra persona solo puede recibirlo con autorización del destinatario y enseñando ESE documento (PI-51).
    const porTercero = entregado && b['receiverIsRecipient'] === false;
    const autorizada = this.autorizaciones.get(tracking);
    if (porTercero && !errors['docNumber'] && !errors['docType']) {
      if (!autorizada) errors['receiverIsRecipient'] = ['El destinatario no ha autorizado a nadie para recibir este paquete'];
      else if (autorizada.docType !== docType || autorizada.docNumber !== docNumber) {
        errors['docNumber'] = ['El documento no coincide con el de la persona autorizada'];
      }
    }
    if (Object.keys(errors).length) return problem(422, 'Revisa los datos de la entrega', 'validacion', errors);

    const at = new Date().toISOString();
    stop.status = entregado ? 'completada' : 'fallida';
    stop.doneAt = at;
    stop.attempt = {
      result, at, notes: notes || null,
      receiverName: entregado ? receiverName : null,
      byAuthorization: porTercero,
      docType: entregado ? docType : null,
      docMasked: entregado ? mask(docNumber) : null,
      signed: entregado && !refused,
      refusedToSign: entregado && refused,
    };
    if (entregado && !refused) this.firmas.set(stop.id, signature);
    const foto = String(b['photo'] ?? '');
    if (!entregado && /^data:image\/(png|jpeg|webp);base64,/.test(foto)) this.fotos.set(stop.id, foto);
    if (porTercero) this.autorizaciones.delete(tracking);
    // Ausente: se avisa al destinatario para el siguiente intento (PI-49).
    const notified = result === 'ausente';
    if (notified) this.avisos.set(tracking, at);
    return { status: 201, body: { id: stop.id, status: stop.status, at, notified } };
  }

  /** Comprueba el código de verificación; tras 5 fallos en 15 min, bloquea (429). */
  private checkCode(tracking: string, code: unknown): MockResult | null {
    const now = Date.now();
    const list = (this.fallos.get(tracking) ?? []).filter((t) => now - t < PUERTA_MS);
    if (list.length >= MAX_FALLOS) return problem(429, 'Demasiados intentos con un código erróneo. Espera unos minutos.', 'demasiadas_peticiones');
    if (normalizeDoc(String(code ?? '')) !== ENVIOS[tracking].codigo) {
      this.fallos.set(tracking, [...list, now]);
      return problem(422, 'Revisa los datos', 'validacion',
        { verificationCode: ['El código de verificación no es correcto. Lo tienes en el aviso que te enviamos.'] });
    }
    this.fallos.delete(tracking);
    return null;
  }

  /** Lo que ve el repartidor: la persona autorizada con su nombre completo y el documento enmascarado. */
  private view(): DeliveryRoute {
    return {
      ...this.route,
      stops: this.route.stops.map((s) => {
        const t = s.packages[0].tracking;
        return { ...s, authorized: s.status === 'pendiente' ? this.person(t) : null, absenceNoticeAt: this.avisos.get(t) ?? null };
      }),
    };
  }

  private person(tracking: string): AuthorizedPerson | null {
    const a = this.autorizaciones.get(tracking);
    return a ? { id: a.id, name: a.name, relation: a.relation, docType: a.docType, docMasked: a.docMasked, notes: a.notes } : null;
  }

  private stopOf(tracking: string): DeliveryStop | undefined {
    return this.route.stops.find((s) => s.packages.some((p) => p.tracking === tracking));
  }
}

/** «Juan Vecino Pérez» → «Juan V. P.»: en la página pública no se enseña el nombre completo. */
function initials(name: string): string {
  const [first, ...rest] = name.split(' ');
  return [first, ...rest.map((p) => `${p[0]}.`)].join(' ');
}

/** «11111111H» → «••••••11H». */
function mask(doc: string): string {
  return '•'.repeat(Math.max(0, doc.length - 3)) + doc.slice(-3);
}

function dataUrlToBlob(dataUrl: string): Blob {
  const bin = atob(dataUrl.split(',')[1] ?? '');
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return new Blob([bytes], { type: /^data:([^;,]+)/.exec(dataUrl)?.[1] ?? 'image/png' });
}

function simuladorInicial(): { disponible: boolean; activo: boolean; velocidad: number; desde: string | null; minutos_preparacion: number; prob_ausente: number } {
  return { disponible: true, activo: false, velocidad: 1, desde: null, minutos_preparacion: 30, prob_ausente: 0.15 };
}
