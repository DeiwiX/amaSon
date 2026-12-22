import type { Parametro, TipoParametro } from '../../features/configuracion/configuracion.api';
import { MockResult, problem } from './mock-backend';

/**
 * Parámetros del sistema simulados con el contrato de `/ident/parametros` del servidor: los mismos
 * que siembran las migraciones de `main`, solo para quien tiene `ident.parametros_gestionar` (el
 * superadministrador, P-07) y con la misma validación por tipo (`nucleo::parametros::normalizar_valor`).
 * En memoria: se reinician al recargar.
 */
const INICIALES: Parametro[] = [
  { clave: 'auditoria.retencion_dias', valor: '365', tipo: 'entero', descripcion: 'Días que se conserva la auditoría (PI-94, RNF-13).' },
  { clave: 'contenidos.idioma_defecto', valor: 'es', tipo: 'texto', descripcion: 'Idioma de los textos e imágenes de la aplicación (RF-139, PI-113).' },
  { clave: 'contenidos.imagen_max_bytes', valor: '2097152', tipo: 'entero', descripcion: 'Tamaño máximo de una imagen de la aplicación: 2 MB (RF-139).' },
  { clave: 'correo.umbral_spam', valor: '4.0', tipo: 'decimal', descripcion: 'Puntuación a partir de la cual el correo externo se trata como spam (RF-99, PI-88).' },
  { clave: 'docs.papelera_dias', valor: '7', tipo: 'entero', descripcion: 'Días que se puede recuperar un documento de la papelera; luego se vacía a mano (PI-93, RN-18).' },
  { clave: 'envios.peso_defecto_g', valor: '1000', tipo: 'entero', descripcion: 'Peso de una unidad sin peso en el catálogo, en gramos (RN-01, ADR-0023).' },
  { clave: 'flota.capacidad_kg_defecto', valor: '500', tipo: 'decimal', descripcion: 'Capacidad de carga por defecto de una furgoneta (PI-25).' },
  { clave: 'flota.dias_aviso_mantenimiento', valor: '15', tipo: 'entero', descripcion: 'Días de antelación con que se avisa a Logística de la próxima revisión o ITV (RF-137).' },
  { clave: 'ident.sesion_minutos_inactividad', valor: '5', tipo: 'entero', descripcion: 'Minutos sin uso tras los que una sesión se da por abandonada y deja entrar desde otro equipo.' },
  { clave: 'ident.sesion_unica', valor: 'true', tipo: 'booleano', descripcion: 'Una cuenta solo puede estar abierta en un equipo a la vez (true/false).' },
  { clave: 'marketplace.plazo_devolucion_dias', valor: '14', tipo: 'entero', descripcion: 'Días desde la entrega para pedir una devolución en el Marketplace (RN-09, PI-55; provisional por PI-112).' },
  { clave: 'marketplace.redsys_pruebas', valor: 'false', tipo: 'booleano', descripcion: 'Pagar con tarjeta en la pasarela de pruebas de Redsys (true/false). No cobra dinero real; necesita Internet (PI-59, PI-112).' },
  { clave: 'moneda.defecto', valor: 'EUR', tipo: 'texto', descripcion: 'Moneda por defecto (ADR-0007, RNF-16).' },
  { clave: 'puntos.dias_custodia', valor: '3', tipo: 'entero', descripcion: 'Días que un punto de recogida guarda un paquete (PI-45).' },
  { clave: 'stock.minimo_defecto', valor: '50', tipo: 'entero', descripcion: 'Umbral de stock por defecto (PI-100).' },
];

/** Como `normalizar_valor` del servidor: el valor en su forma canónica, o el mensaje del 422. */
export function normalizarValor(tipo: TipoParametro, valor: string): { ok: string } | { error: string } {
  if ([...valor].length > 1000) return { error: 'admite hasta 1000 caracteres' };
  const v = valor.trim();
  switch (tipo) {
    case 'entero':
      return /^-?\d+$/.test(v) ? { ok: String(Number(v)) } : { error: 'debe ser un número entero' };
    case 'decimal':
      return /^-?\d+(\.\d+)?$/.test(v) && v.length <= 31 ? { ok: v } : { error: 'debe ser un número con punto decimal, por ejemplo 12.5' };
    case 'booleano':
      return v === 'true' || v === 'false' ? { ok: v } : { error: 'debe ser true o false' };
    case 'json':
      try {
        JSON.parse(v);
        return { ok: v };
      } catch {
        return { error: 'debe ser JSON válido' };
      }
    default:
      if (!v) return { error: 'no puede quedar vacío' };
      // eslint-disable-next-line no-control-regex
      return /[\u0000-\u001f\u007f]/.test(v) ? { error: 'no admite caracteres de control' } : { ok: v };
  }
}

export class MockParametros {
  private lista: Parametro[] = INICIALES.map((p) => ({ ...p }));

  reset(): void {
    this.lista = INICIALES.map((p) => ({ ...p }));
  }

  handle(method: string, route: string, body: unknown, perms: readonly string[]): MockResult | null {
    if (route !== '/ident/parametros' && !route.startsWith('/ident/parametros/')) return null;
    if (!perms.includes('ident.parametros_gestionar')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');

    if (method === 'GET' && route === '/ident/parametros') {
      return { status: 200, body: { datos: [...this.lista].sort((a, b) => a.clave.localeCompare(b.clave)).map((p) => ({ ...p })) } };
    }
    const m = route.match(/^\/ident\/parametros\/([^/]+)$/);
    if (method === 'PATCH' && m) {
      const p = this.lista.find((x) => x.clave === decodeURIComponent(m[1]));
      if (!p) return problem(404, 'No se ha encontrado el parámetro', 'no_encontrado');
      const valor = (body as { valor?: unknown } | null)?.valor;
      if (typeof valor !== 'string') return problem(422, 'Revisa los datos del formulario', 'validacion', undefined, 'valor', 'dato no válido en «valor»: es obligatorio');
      const r = normalizarValor(p.tipo, valor);
      if ('error' in r) return problem(422, 'Revisa los datos del formulario', 'validacion', undefined, 'valor', `dato no válido en «valor»: ${r.error}`);
      if (r.ok !== p.valor) {
        p.valor = r.ok;
        p.actualizado_en = new Date().toISOString();
      }
      return { status: 200, body: { ...p } };
    }
    return null;
  }
}
