import { TipoImpuesto, hoyIso } from '../../features/catalogo/impuestos.api';
import { MockResult, problem } from './mock-backend';

/**
 * Tipos de impuesto simulados con el contrato de `/catalogo/impuestos` del servidor (PI-104): los
 * cuatro que siembra la migración de `catalogo` y las mismas reglas (código único de hasta 20 letras,
 * cifras o guion bajo; porcentaje entre 0 y 100 con dos decimales; nombre de hasta 60; el fin de la
 * vigencia no puede ser anterior al inicio; el código y el porcentaje no cambian; un PATCH vacío da 422).
 * En memoria: se reinician al recargar.
 */
type Fila = Omit<TipoImpuesto, 'vigente'>;

const INICIALES: Fila[] = [
  { id: '1', codigo: 'IVA21', nombre: 'IVA general', porcentaje: 21, vigente_desde: '2012-09-01', vigente_hasta: null },
  { id: '2', codigo: 'IVA10', nombre: 'IVA reducido', porcentaje: 10, vigente_desde: '2012-09-01', vigente_hasta: null },
  { id: '3', codigo: 'IVA4', nombre: 'IVA superreducido', porcentaje: 4, vigente_desde: '1995-01-01', vigente_hasta: null },
  { id: '4', codigo: 'EXENTO', nombre: 'Exento', porcentaje: 0, vigente_desde: '1993-01-01', vigente_hasta: null },
];

const FECHA = /^\d{4}-\d{2}-\d{2}$/;
const invalido = (campo: string, mensaje: string) =>
  problem(422, 'Revisa los datos del formulario', 'validacion', undefined, campo, `dato no válido en «${campo}»: ${mensaje}`);

export class MockImpuestos {
  private filas: Fila[] = INICIALES.map((f) => ({ ...f }));
  private seq = INICIALES.length;

  reset(): void {
    this.filas = INICIALES.map((f) => ({ ...f }));
    this.seq = INICIALES.length;
  }

  handle(method: string, route: string, query: URLSearchParams, body: unknown, perms: readonly string[]): MockResult | null {
    if (route === '/catalogo/impuestos' && method === 'GET') {
      if (!perms.includes('catalogo.articulos_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
      const hoy = hoyIso();
      const lista = this.filas
        .map((f) => ({ ...f, vigente: f.vigente_desde <= hoy && (!f.vigente_hasta || f.vigente_hasta >= hoy) }))
        .filter((t) => query.get('vigentes') !== 'true' || t.vigente)
        .sort((a, b) => b.porcentaje - a.porcentaje || a.codigo.localeCompare(b.codigo));
      return { status: 200, body: lista };
    }
    const gestionar = () => (perms.includes('catalogo.impuestos_gestionar') ? null : problem(403, 'No tienes permiso para esta acción', 'prohibido'));
    const b = (body ?? {}) as Record<string, unknown>;

    if (route === '/catalogo/impuestos' && method === 'POST') {
      const denegado = gestionar();
      if (denegado) return denegado;
      const codigo = String(b['codigo'] ?? '').trim().toUpperCase();
      if (!/^[A-Z0-9_]{1,20}$/.test(codigo)) return invalido('codigo', 'admite hasta 20 letras sin tilde, cifras o guiones bajos, por ejemplo IVA21');
      const nombre = String(b['nombre'] ?? '').trim();
      if (!nombre || nombre.length > 60) return invalido('nombre', 'es obligatorio y admite hasta 60 caracteres');
      const porcentaje = b['porcentaje'];
      if (typeof porcentaje !== 'number' || !Number.isFinite(porcentaje) || porcentaje < 0 || porcentaje > 100 || Math.abs(porcentaje * 100 - Math.round(porcentaje * 100)) > 1e-6) {
        return invalido('porcentaje', 'debe estar entre 0 y 100, con dos decimales como mucho');
      }
      const desde = String(b['vigente_desde'] ?? '');
      if (!FECHA.test(desde)) return invalido('vigente_desde', 'debe ser una fecha AAAA-MM-DD');
      const hasta = b['vigente_hasta'] == null || b['vigente_hasta'] === '' ? null : String(b['vigente_hasta']);
      if (hasta !== null && !FECHA.test(hasta)) return invalido('vigente_hasta', 'debe ser una fecha AAAA-MM-DD');
      if (hasta !== null && hasta < desde) return invalido('vigente_hasta', 'no puede ser anterior a vigente_desde');
      if (this.filas.some((f) => f.codigo === codigo)) return problem(409, 'Ya existe un tipo de impuesto con ese código', 'conflicto');
      const id = String(++this.seq);
      this.filas.push({ id, codigo, nombre, porcentaje, vigente_desde: desde, vigente_hasta: hasta });
      return { status: 201, body: { id } };
    }

    const m = route.match(/^\/catalogo\/impuestos\/([^/]+)$/);
    if (m && method === 'PATCH') {
      const denegado = gestionar();
      if (denegado) return denegado;
      const fila = this.filas.find((f) => f.id === decodeURIComponent(m[1]));
      if (!fila) return problem(404, 'No se ha encontrado el tipo de impuesto', 'no_encontrado');
      if (!('nombre' in b) && !('vigente_hasta' in b)) return invalido('nombre', 'no se envía ningún cambio');
      let nombre = fila.nombre;
      if ('nombre' in b) {
        nombre = String(b['nombre'] ?? '').trim();
        if (!nombre || nombre.length > 60) return invalido('nombre', 'es obligatorio y admite hasta 60 caracteres');
      }
      let hasta = fila.vigente_hasta ?? null;
      if ('vigente_hasta' in b) {
        hasta = b['vigente_hasta'] == null ? null : String(b['vigente_hasta']);
        if (hasta !== null && !FECHA.test(hasta)) return invalido('vigente_hasta', 'debe ser una fecha AAAA-MM-DD');
        if (hasta !== null && hasta < fila.vigente_desde) return invalido('vigente_hasta', 'no puede ser anterior a vigente_desde');
      }
      fila.nombre = nombre;
      fila.vigente_hasta = hasta;
      return { status: 204 };
    }
    return null;
  }
}
