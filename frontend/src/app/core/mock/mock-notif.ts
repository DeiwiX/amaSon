import { Aviso, ResumenAvisos } from '../avisos/avisos.api';
import { MockResult, problem } from './mock-backend';

interface AvisoGuardado extends Aviso {
  usuarioId: string;
}

let siguienteId = 100;

function semilla(): AvisoGuardado[] {
  const hace = (min: number) => new Date(Date.now() - min * 60_000).toISOString();
  return [
    // Laura (cliente, id 7): su pedido PED-2038 va en reparto (RF-144, HU-20).
    { id: '1', usuarioId: '7', evento: 'envios.estado_cambiado', titulo: 'Tu pedido PED-2038: en reparto', cuerpo: 'La orden de envío ENV-2026-000001 ha pasado a «En reparto».',
      prioridad: 'normal', requiere_confirmacion: false, creado_en: hace(40), leido_en: null, referencia: { entidad: 'envios_orden', id: '1' } },
    { id: '2', usuarioId: '7', evento: 'envios.estado_cambiado', titulo: 'Tu pedido PED-2029: entregada', cuerpo: 'La orden de envío ENV-2026-000004 ha pasado a «Entregada».',
      prioridad: 'normal', requiere_confirmacion: false, creado_en: hace(60 * 26), leido_en: hace(60 * 25), referencia: { entidad: 'envios_orden', id: '4' } },
    // Ernesto (administración, id 2): existencias bajas, crítico y con confirmación (RF-55).
    // [PROVISIONAL · PI-100] El servidor aún no envía este aviso (almacen lo dejará en notif); aquí, para la demo.
    { id: '3', usuarioId: '2', evento: 'almacen.existencias_bajas', titulo: 'Existencias bajas: Mochila impermeable', cuerpo: 'Quedan 3 unidades en ALM-01 (umbral 5).',
      prioridad: 'critica', requiere_confirmacion: true, creado_en: hace(15), leido_en: null, referencia: { entidad: 'almacen_alerta', id: '1' } },
    { id: '4', usuarioId: '2', evento: 'ident.contrasena_restablecida', titulo: 'Contraseña restablecida', cuerpo: 'Se restableció la contraseña de Tomás León.',
      prioridad: 'normal', requiere_confirmacion: false, creado_en: hace(90), leido_en: null, referencia: null },
  ];
}

/**
 * Avisos simulados (módulo notif, RF-88): mismas rutas y formas que `backend/openapi/openapi.json`.
 * Sin WebSocket: la aplicación pregunta `GET /notif/avisos/resumen`, que es el respaldo del contrato.
 */
export class MockNotif {
  private avisos: AvisoGuardado[] = semilla();

  reset(): void {
    this.avisos = semilla();
  }

  /** Crea un aviso, como `notif::interfaz::avisar` en el servidor. */
  avisar(usuarioId: string, a: Pick<Aviso, 'evento' | 'titulo'> & Partial<Aviso>): void {
    this.avisos.push({
      prioridad: 'normal', requiere_confirmacion: false, cuerpo: null, referencia: null, leido_en: null, confirmado_en: null, ...a,
      id: String(++siguienteId), usuarioId, creado_en: new Date().toISOString(),
    });
  }

  handle(method: string, route: string, query: URLSearchParams, perms: string[], usuarioId: string): MockResult | null {
    if (!route.startsWith('/notif/')) return null;
    if (!perms.includes('notif.mis_avisos_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
    const mios = this.avisos.filter((a) => a.usuarioId === usuarioId).sort((a, b) => b.creado_en.localeCompare(a.creado_en) || Number(b.id) - Number(a.id));
    const limpio = ({ usuarioId: _u, ...a }: AvisoGuardado): Aviso => ({ ...a });

    if (method === 'GET' && route === '/notif/avisos/resumen') {
      const r: ResumenAvisos = {
        no_leidos: mios.filter((a) => !a.leido_en).length,
        criticos_no_leidos: mios.filter((a) => !a.leido_en && a.prioridad === 'critica').length,
        sin_confirmar: mios.filter((a) => a.requiere_confirmacion && !a.confirmado_en).length,
        ultimo_id: mios[0]?.id ?? null,
      };
      return { status: 200, body: r };
    }
    if (method === 'GET' && route === '/notif/avisos') {
      const lista = mios.filter((a) => (query.get('no_leidos') !== 'true' || !a.leido_en) && (query.get('sin_confirmar') !== 'true' || (a.requiere_confirmacion && !a.confirmado_en)));
      const tam = Math.min(200, Math.max(1, Number(query.get('tam')) || 50));
      const pagina = Math.max(1, Number(query.get('pagina')) || 1);
      return { status: 200, body: { datos: lista.slice((pagina - 1) * tam, pagina * tam).map(limpio), pagina, tam, total: lista.length } };
    }
    if (method === 'POST' && route === '/notif/avisos/leer-todos') {
      const ahora = new Date().toISOString();
      let marcados = 0;
      for (const a of mios) if (!a.leido_en) { a.leido_en = ahora; marcados++; }
      return { status: 200, body: { marcados } };
    }
    const m = route.match(/^\/notif\/avisos\/([^/]+)(\/leer|\/confirmar)?$/);
    const a = m ? mios.find((x) => x.id === decodeURIComponent(m[1])) : undefined;
    if (!m || !a) return problem(404, 'No encontramos ese aviso', 'no_encontrado');
    if (method === 'GET' && !m[2]) return { status: 200, body: limpio(a) };
    if (method === 'POST' && m[2] === '/leer') {
      a.leido_en ??= new Date().toISOString();
      return { status: 204 };
    }
    if (method === 'POST' && m[2] === '/confirmar') {
      if (!a.requiere_confirmacion) return problem(409, 'Este aviso no pide confirmación', 'conflicto');
      const ahora = new Date().toISOString();
      a.confirmado_en ??= ahora;
      a.leido_en ??= ahora;
      return { status: 204 };
    }
    return problem(405, 'Método no permitido', 'no_permitido');
  }
}
