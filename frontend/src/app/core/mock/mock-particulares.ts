import type { Cotizacion, DireccionEnvio, EstadoEnvio, FichaEnvio, PeticionCotizacion, PeticionEnvio, TipoPaquete } from '../../features/envios/particulares.api';
import { SIGUIENTES_ENVIO } from '../../features/envios/particulares.api';
import { MockResult, problem } from './mock-backend';
import { plazoHabil } from './mock-envios';
import { MockTerceros } from './mock-terceros';

/**
 * Envíos de particulares simulados con el contrato del módulo `envios` (HU-87, HU-39): tipos y
 * cotización públicos, contratar y pagar (simulado) con la cuenta de cliente, bandeja de Logística y
 * seguimiento público por código (RN-11). Mismas reglas que el servidor: tarifa por tipo y tramo de
 * peso [PROVISIONAL · PI-15], días por código postal [PROVISIONAL · PI-31]. Datos FICTICIOS (RF-06),
 * en memoria. [PROPUESTA · RL2]
 */

const TIPOS: TipoPaquete[] = [
  { codigo: 'CARTA', nombre: 'Carta o sobre', peso_max_g: 500, largo_max_mm: 353, ancho_max_mm: 250, alto_max_mm: 20, precio_desde: { centimos: 350, moneda: 'EUR' } },
  { codigo: 'PAQ_PEQ', nombre: 'Paquete pequeño', peso_max_g: 2000, largo_max_mm: 400, ancho_max_mm: 300, alto_max_mm: 150, precio_desde: { centimos: 595, moneda: 'EUR' } },
  { codigo: 'PAQ_MED', nombre: 'Paquete mediano', peso_max_g: 10000, largo_max_mm: 600, ancho_max_mm: 400, alto_max_mm: 400, precio_desde: { centimos: 895, moneda: 'EUR' } },
  { codigo: 'PAQ_GRA', nombre: 'Paquete grande', peso_max_g: 30000, largo_max_mm: 1000, ancho_max_mm: 600, alto_max_mm: 600, precio_desde: { centimos: 1495, moneda: 'EUR' } },
];

/** [tipo, desde (sin incluir), hasta (incluido), céntimos] */
const TARIFAS: [string, number, number, number][] = [
  ['CARTA', 0, 500, 350], ['PAQ_PEQ', 0, 2000, 595], ['PAQ_MED', 0, 5000, 895], ['PAQ_MED', 5000, 10000, 1195],
  ['PAQ_GRA', 0, 15000, 1495], ['PAQ_GRA', 15000, 30000, 1995],
];

type EnvioMock = FichaEnvio & { usuarioId: string };

export class MockParticulares {
  private envios: EnvioMock[] = [];
  private siguiente = 1;

  constructor(private readonly terceros: MockTerceros) {}

  reset(): void {
    this.envios = [];
    this.siguiente = 1;
  }

  handlePublic(method: string, route: string, body: unknown): MockResult | null {
    if (method === 'GET' && route === '/envios/tipos-paquete') return { status: 200, body: TIPOS };
    if (method === 'POST' && route === '/envios/cotizacion') {
      const r = this.cotizar((body ?? {}) as PeticionCotizacion);
      return 'status' in r ? r : { status: 200, body: r };
    }
    const m = route.match(/^\/envios\/seguimiento-envio\/([^/]+)$/);
    if (method === 'GET' && m) {
      const e = this.envios.find((x) => x.codigo_seguimiento === decodeURIComponent(m[1]).toUpperCase());
      if (!e) return problem(404, 'No encontrado: envío', 'no_encontrado');
      return {
        status: 200,
        body: {
          codigo_seguimiento: e.codigo_seguimiento, estado: e.estado, codigo_postal: e.destino?.codigo_postal ?? '',
          localidad: e.destino?.localidad ?? '', fecha_estimada: e.fecha_estimada, pasos: e.pasos.map((p) => ({ estado: p.estado, momento: p.momento })),
        },
      };
    }
    return null;
  }

  handle(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], usuarioId: string, actor: string): MockResult | null {
    if (route === '/envios/mis-envios') {
      if (method === 'GET') {
        if (!perms.includes('envios.mis_envios_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
        const mios = this.envios.filter((e) => e.usuarioId === usuarioId).map(sinUsuario);
        return { status: 200, body: { datos: mios, pagina: 1, tam: 100, total: mios.length } };
      }
      if (method === 'POST') {
        if (!perms.includes('envios.mis_envios_contratar')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
        return this.contratar((body ?? {}) as PeticionEnvio, usuarioId);
      }
    }
    const pago = route.match(/^\/envios\/mis-envios\/([^/]+)\/pago$/);
    if (pago && method === 'POST') {
      const e = this.envios.find((x) => x.id === pago[1] && x.usuarioId === usuarioId);
      if (!e) return problem(404, 'No encontrado: envío', 'no_encontrado');
      if (e.pagado) return problem(409, 'Este envío ya está pagado', 'conflicto');
      e.pagado = true;
      return { status: 200, body: sinUsuario(e) };
    }
    if (route === '/envios/envios' && method === 'GET') {
      if (!perms.includes('envios.envios_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
      const q = (query.get('q') ?? '').toLowerCase();
      const estado = query.get('estado') ?? '';
      const lista = this.envios
        .filter((e) => (!estado || e.estado === estado) && (!q || `${e.codigo_seguimiento} ${e.remitente_nombre} ${e.destinatario_nombre}`.toLowerCase().includes(q)))
        .map(sinUsuario);
      return { status: 200, body: { datos: lista, pagina: 1, tam: 20, total: lista.length } };
    }
    const est = route.match(/^\/envios\/envios\/([^/]+)\/estado$/);
    if (est && method === 'POST') {
      if (!perms.includes('envios.envios_modificar')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
      const e = this.envios.find((x) => x.id === est[1]);
      if (!e) return problem(404, 'No encontrado: envío', 'no_encontrado');
      const b = (body ?? {}) as { estado?: EstadoEnvio; nota?: string | null };
      const destino = b.estado as EstadoEnvio;
      if (destino === 'incidencia' && !b.nota?.trim()) return problem(422, 'Revisa los datos', 'validacion', { nota: ['explica qué ha pasado al abrir una incidencia'] });
      if (!SIGUIENTES_ENVIO[e.estado]?.includes(destino)) return problem(409, `Un envío ${e.estado} no puede pasar a ${destino}`, 'conflicto');
      const ahora = new Date().toISOString();
      e.estado = destino;
      e.actualizado_en = ahora;
      if (destino === 'entregado') e.entregado_en = ahora;
      e.pasos.push({ estado: destino, momento: ahora, observaciones: b.nota?.trim() || null, usuario_nombre: actor });
      return { status: 200, body: sinUsuario(e) };
    }
    return null;
  }

  private cotizar(p: PeticionCotizacion): Cotizacion | MockResult {
    const tipo = TIPOS.find((t) => t.codigo === String(p.tipo_paquete ?? '').toUpperCase());
    if (!tipo) return problem(422, 'Revisa los datos', 'validacion', { tipo_paquete: ['no es un tipo de paquete disponible'] });
    const peso = Number(p.peso_g);
    if (!peso || peso < 1 || peso > (tipo.peso_max_g ?? 30000)) return problem(422, 'Revisa los datos', 'validacion', { peso_g: [`este tipo admite hasta ${tipo.peso_max_g} g`] });
    for (const [campo, cp] of [['codigo_postal_origen', p.codigo_postal_origen], ['codigo_postal_destino', p.codigo_postal_destino]] as const) {
      if (!/^\d{5}$/.test(String(cp ?? '').trim())) return problem(422, 'Revisa los datos', 'validacion', { [campo]: ['no es un código postal válido (en España son cinco dígitos)'] });
    }
    const tarifa = TARIFAS.find(([t, desde, hasta]) => t === tipo.codigo && peso > desde && peso <= hasta);
    if (!tarifa) return problem(422, 'Revisa los datos', 'validacion', { peso_g: ['no hay tarifa para ese tipo y ese peso'] });
    const dias = p.codigo_postal_origen.slice(0, 2) === p.codigo_postal_destino.slice(0, 2) ? 1 : 2;
    return { tipo_paquete: tipo.codigo, peso_g: peso, precio: { centimos: tarifa[3], moneda: 'EUR' }, dias_laborables: dias, fecha_estimada: plazoHabil(new Date(), dias) };
  }

  private contratar(b: PeticionEnvio, usuarioId: string): MockResult {
    const cliente = this.terceros.clientes.find((c) => c.usuarioId === usuarioId && c.estado === 'alta');
    if (!cliente) return problem(409, 'Tu cuenta no tiene ficha de cliente', 'conflicto');
    const recogida: DireccionEnvio = b.recogida?.linea1?.trim()
      ? { linea1: b.recogida.linea1, linea2: b.recogida.linea2 ?? null, codigo_postal: b.recogida.codigo_postal, localidad: b.recogida.localidad, provincia: b.recogida.provincia, pais: 'ES' }
      : { linea1: cliente.direccion.linea1, linea2: null, codigo_postal: cliente.direccion.codigo_postal, localidad: cliente.direccion.localidad, provincia: cliente.direccion.provincia, pais: 'ES' };
    const errores: Record<string, string[]> = {};
    if (!b.destinatario?.nombre?.trim()) errores['destinatario.nombre'] = ['es obligatorio'];
    for (const c of ['linea1', 'localidad', 'provincia'] as const) if (!b.destino?.[c]?.trim()) errores[`destino.${c}`] = ['es obligatorio'];
    if (Object.keys(errores).length) return problem(422, 'Revisa los datos', 'validacion', errores);
    const c = this.cotizar({ tipo_paquete: b.tipo_paquete, peso_g: b.peso_g, codigo_postal_origen: recogida.codigo_postal, codigo_postal_destino: b.destino.codigo_postal });
    if ('status' in c) return c;
    const n = this.siguiente++;
    const ahora = new Date().toISOString();
    const e: EnvioMock = {
      usuarioId, id: String(n), codigo_seguimiento: `AMS-2026-${String(n).padStart(6, '0')}`, etiqueta: 'particular',
      remitente_nombre: [cliente.nombre, cliente.apellidos].filter(Boolean).join(' '), recogida,
      destinatario_nombre: b.destinatario.nombre.trim(), destinatario_telefono: b.destinatario.telefono ?? null, destinatario_email: b.destinatario.email ?? null,
      destino: { linea1: b.destino.linea1, linea2: b.destino.linea2 ?? null, codigo_postal: b.destino.codigo_postal, localidad: b.destino.localidad, provincia: b.destino.provincia, pais: 'ES' },
      tipo_paquete: c.tipo_paquete, peso_g: c.peso_g, codigo_qr: `PAQ-2026-${String(n).padStart(6, '0')}`, precio: c.precio, pagado: false,
      estado: 'solicitado', fecha_estimada: c.fecha_estimada, entregado_en: null, creado_en: ahora, actualizado_en: ahora,
      pasos: [{ estado: 'solicitado', momento: ahora, observaciones: 'Contratado en el portal de Logística', usuario_nombre: null }],
    };
    this.envios.unshift(e);
    return { status: 201, body: sinUsuario(e) };
  }
}

function sinUsuario({ usuarioId: _u, ...e }: EnvioMock): FichaEnvio {
  return e;
}
