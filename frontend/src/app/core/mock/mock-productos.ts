import type { EstadoProducto, PeticionProducto, PeticionPublicar, Producto } from '../../features/marketplace/productos/productos.api';
import { MockResult, problem } from './mock-backend';

/**
 * Productos que proponen los clientes y que publica administración, con el contrato del backend
 * (`/marketplace/mis-productos` y `/marketplace/productos`, RF-146) [PROPUESTA]. Datos FICTICIOS
 * (RF-06), en memoria. Al publicar no se añade al escaparate simulado.
 */
const PROPONER = 'marketplace.mis_productos_proponer';
const PUBLICAR = 'marketplace.productos_publicar';

/** Ficha de cliente ficticia de cada cuenta de cliente simulada. */
const CLIENTES: Record<string, { id: string; codigo: string; nombre: string }> = {
  '7': { id: '1', codigo: 'CLI-000001', nombre: 'Laura Prueba Gómez' },
};

function inicial(): Producto[] {
  return [
    {
      id: '1', codigo: 'PRP-000001', cliente_id: '1', cliente_codigo: 'CLI-000001', cliente_nombre: 'Laura Prueba Gómez',
      nombre: 'Cuenco de cerámica pintado a mano', descripcion: 'Cuenco de 15 cm hecho a mano en un taller ficticio.',
      fabricante: 'Taller Ficticio', ean: null, precio_venta: { centimos: 1500, moneda: 'EUR' },
      peso_g: 400, largo_mm: 150, ancho_mm: 150, alto_mm: 80, estado: 'pendiente', motivo: null,
      articulo_id: null, articulo_codigo: null, precio_publicado: null, creado_en: '2026-12-18T08:30:00.000Z', revisado_en: null,
    },
  ];
}

export class MockProductos {
  private productos = inicial();
  private siguiente = 2;
  private articulo = 900;

  reset(): void {
    this.productos = inicial();
    this.siguiente = 2;
    this.articulo = 900;
  }

  handle(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[], usuarioId: string): MockResult | null {
    if (!route.startsWith('/marketplace/mis-productos') && !route.startsWith('/marketplace/productos')) return null;
    const mio = route.startsWith('/marketplace/mis-productos');
    if (!perms.includes(mio ? PROPONER : PUBLICAR)) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
    const estado = (query.get('estado') ?? '') as EstadoProducto | '';
    if (mio) {
      const cliente = CLIENTES[usuarioId];
      if (route === '/marketplace/mis-productos' && method === 'GET') {
        return lista(this.productos.filter((p) => cliente && p.cliente_id === cliente.id && (!estado || p.estado === estado)));
      }
      if (!cliente) return problem(409, 'tu cuenta no tiene ficha de cliente: pide a amaSón que la complete', 'conflicto');
      if (route === '/marketplace/mis-productos' && method === 'POST') return this.proponer(body as PeticionProducto, cliente);
      const m = route.match(/^\/marketplace\/mis-productos\/([^/]+)(\/retirar)?$/);
      const p = m ? this.productos.find((x) => x.id === m[1] && x.cliente_id === cliente.id) : undefined;
      if (!p) return problem(404, 'No existe el producto', 'no_encontrado');
      if (m?.[2] && method === 'POST') return this.retirar(p, 'Retirado por el cliente');
      if (method === 'PUT') {
        if (p.estado !== 'pendiente' && p.estado !== 'rechazado') return problem(409, 'solo se corrige un producto pendiente o rechazado', 'conflicto');
        const err = validar(body as PeticionProducto);
        if (err) return err;
        Object.assign(p, datos(body as PeticionProducto), { estado: 'pendiente', motivo: null });
        return { status: 200, body: p };
      }
      return problem(405, 'Método no permitido', 'no_permitido');
    }
    if (route === '/marketplace/productos' && method === 'GET') return lista(this.productos.filter((p) => !estado || p.estado === estado));
    const m = route.match(/^\/marketplace\/productos\/([^/]+)(?:\/(publicar|rechazar|retirar))?$/);
    const p = m ? this.productos.find((x) => x.id === m[1]) : undefined;
    if (!p) return problem(404, 'No existe el producto', 'no_encontrado');
    if (!m?.[2]) return method === 'GET' ? { status: 200, body: p } : problem(405, 'Método no permitido', 'no_permitido');
    const motivo = ((body as { motivo?: string } | null)?.motivo ?? '').trim();
    if (m[2] === 'publicar') {
      if (p.estado !== 'pendiente') return problem(409, 'solo se publica un producto pendiente de revisión', 'conflicto');
      const b = body as PeticionPublicar;
      if (!b?.impuesto?.trim()) return problem(422, 'elige el tipo de impuesto del producto', 'validacion', undefined, 'impuesto');
      this.articulo += 1;
      Object.assign(p, {
        estado: 'publicado', motivo: null, articulo_id: String(this.articulo),
        articulo_codigo: b.codigo_articulo?.trim() || `ART-${String(this.articulo).padStart(6, '0')}`,
        precio_publicado: { centimos: b.precio_venta_centimos ?? p.precio_venta.centimos, moneda: p.precio_venta.moneda },
        revisado_en: new Date().toISOString(),
      });
      return { status: 200, body: p };
    }
    if (!motivo) return problem(422, 'explica al cliente el motivo', 'validacion', undefined, 'motivo');
    if (m[2] === 'rechazar') {
      if (p.estado !== 'pendiente') return problem(409, 'solo se rechaza un producto pendiente de revisión', 'conflicto');
      Object.assign(p, { estado: 'rechazado', motivo, revisado_en: new Date().toISOString() });
      return { status: 200, body: p };
    }
    return this.retirar(p, motivo);
  }

  private proponer(b: PeticionProducto, cliente: { id: string; codigo: string; nombre: string }): MockResult {
    const err = validar(b);
    if (err) return err;
    const id = String(this.siguiente++);
    const p: Producto = {
      id, codigo: `PRP-${id.padStart(6, '0')}`, cliente_id: cliente.id, cliente_codigo: cliente.codigo, cliente_nombre: cliente.nombre,
      ...datos(b), estado: 'pendiente', motivo: null, articulo_id: null, articulo_codigo: null, precio_publicado: null,
      creado_en: new Date().toISOString(), revisado_en: null,
    };
    this.productos.unshift(p);
    return { status: 201, body: p };
  }

  private retirar(p: Producto, motivo: string): MockResult {
    if (p.estado !== 'pendiente' && p.estado !== 'publicado') return problem(409, 'solo se retira un producto pendiente o a la venta', 'conflicto');
    Object.assign(p, { estado: 'retirado', motivo });
    return { status: 200, body: p };
  }
}

function datos(b: PeticionProducto) {
  return {
    nombre: b.nombre.trim(), descripcion: b.descripcion.trim(), fabricante: b.fabricante, ean: b.ean,
    precio_venta: b.precio_venta, peso_g: b.peso_g, largo_mm: b.largo_mm, ancho_mm: b.ancho_mm, alto_mm: b.alto_mm,
  };
}

function validar(b: PeticionProducto | null): MockResult | null {
  if (!b?.nombre?.trim()) return problem(422, 'el nombre es obligatorio', 'validacion', undefined, 'nombre');
  if (!b.descripcion?.trim()) return problem(422, 'describe el producto para el comprador', 'validacion', undefined, 'descripcion');
  if (!(b.precio_venta?.centimos >= 0)) return problem(422, 'debe ser un importe en céntimos mayor o igual que cero', 'validacion', undefined, 'precio_venta');
  return null;
}

function lista(l: Producto[]): MockResult {
  return { status: 200, body: { datos: l, pagina: 1, tam: 200, total: l.length } };
}
