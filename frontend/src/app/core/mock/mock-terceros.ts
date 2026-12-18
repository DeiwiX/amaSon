import { MockResult, problem } from './mock-backend';

/**
 * Clientes y proveedores del módulo `terceros` en el backend simulado, con las mismas rutas,
 * respuestas y validaciones que el servidor real (backend/modulos/terceros: clientes.rs,
 * proveedores.rs y dominio.rs; PI-02, PI-97, PI-98). Los pedidos simulados usan estos mismos
 * clientes. Datos FICTICIOS (RF-06), en memoria: se pierden al recargar.
 */

export interface DireccionMock {
  linea1: string;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  pais: string;
}

export interface ClienteMock {
  id: string;
  codigo: string;
  tipo: 'particular' | 'empresa';
  nombre: string;
  apellidos: string | null;
  documento_fiscal: string;
  email: string;
  telefono: string;
  direccion: DireccionMock;
  es_comercial: boolean;
  es_logistico: boolean;
  estado: 'alta' | 'baja';
  fecha_alta: string;
  fecha_baja: string | null;
  motivo_baja: string | null;
  /** Cuenta de acceso al portal (id de las cuentas simuladas), si la tiene. */
  usuarioId: string | null;
}

export interface ProveedorMock {
  id: string;
  codigo: string;
  razon_social: string;
  documento_fiscal: string;
  email: string;
  telefono: string;
  direccion: DireccionMock;
  condiciones: string | null;
  estado: 'alta' | 'baja';
  fecha_alta: string;
  fecha_baja: string | null;
  motivo_baja: string | null;
}

const sevilla = (linea1: string, codigo_postal: string): DireccionMock => ({ linea1, codigo_postal, localidad: 'Sevilla', provincia: 'Sevilla', pais: 'ES' });

function clientes(): ClienteMock[] {
  const base = { es_comercial: true, es_logistico: false, estado: 'alta' as const, fecha_alta: '2026-11-02', fecha_baja: null, motivo_baja: null };
  return [
    { ...base, id: '1', codigo: 'CLI-000001', tipo: 'particular', nombre: 'Laura', apellidos: 'Prueba Gómez', documento_fiscal: '00000000T',
      email: 'cliente@ejemplo.test', telefono: '600100001', direccion: sevilla('Calle Ejemplo 12, 3º B', '41010'), usuarioId: '7' },
    { ...base, id: '2', codigo: 'CLI-000002', tipo: 'empresa', nombre: 'Taller Demo Norte', apellidos: null, documento_fiscal: 'B00000000',
      email: 'taller@ejemplo.test', telefono: '600100002', direccion: sevilla('Plaza Ficticia 3, bajo', '41003'), es_logistico: true, usuarioId: null },
    { ...base, id: '3', codigo: 'CLI-000003', tipo: 'particular', nombre: 'Andrés', apellidos: 'Muestra Lara', documento_fiscal: '00000001R',
      email: 'andres@ejemplo.test', telefono: '600100003', direccion: sevilla('Avenida Demo 45', '41005'), usuarioId: null },
    { ...base, id: '4', codigo: 'CLI-000004', tipo: 'particular', nombre: 'Rosa', apellidos: 'Ficticia Peña', documento_fiscal: 'X0000000T',
      email: 'rosa@ejemplo.test', telefono: '600100004', direccion: sevilla('Calle Imaginaria 7', '41008'), estado: 'baja',
      fecha_baja: '2026-12-01', motivo_baja: 'Lo pidió la clienta', usuarioId: null },
  ];
}

function proveedores(): ProveedorMock[] {
  const base = { estado: 'alta' as const, fecha_alta: '2026-10-15', fecha_baja: null, motivo_baja: null };
  return [
    { ...base, id: '1', codigo: 'PRV-000001', razon_social: 'Electrónica Ficticia, S. L.', documento_fiscal: 'B00000018',
      email: 'pedidos@electronica.example', telefono: '955000001', direccion: sevilla('Polígono Demo, nave 4', '41016'),
      condiciones: 'Pago a 30 días. Portes pagados a partir de 300 €.' },
    { ...base, id: '2', codigo: 'PRV-000002', razon_social: 'Textiles de Prueba, S. A.', documento_fiscal: 'A00000026',
      email: 'ventas@textiles.example', telefono: '955000002', direccion: { linea1: 'Calle Telar 9', codigo_postal: '29004', localidad: 'Málaga', provincia: 'Málaga', pais: 'ES' },
      condiciones: null },
    { ...base, id: '3', codigo: 'PRV-000003', razon_social: 'Editorial Muestra', documento_fiscal: 'B00000034',
      email: 'distribucion@editorial.example', telefono: '+34955000003', direccion: sevilla('Calle Papel 2', '41001'),
      condiciones: 'Solo pedidos de más de 20 ejemplares.', estado: 'baja', fecha_baja: '2026-11-30', motivo_baja: 'Ha cerrado' },
  ];
}

interface MensajeMock {
  autor: 'solicitante' | 'amason';
  texto: string;
  momento: string;
}

/** Solicitud de colaboración (RF-98), como `terceros_solicitud` con su conversación. */
interface SolicitudMock {
  id: string;
  origen: 'correo' | 'alta';
  tipo: string | null;
  nombre: string;
  email: string;
  telefono: string | null;
  destinatario_email: string | null;
  asunto: string | null;
  texto: string | null;
  estado: 'pendiente' | 'aprobada' | 'rechazada';
  motivo_resolucion: string | null;
  revisada_en: string | null;
  recibida_en: string;
  mensajes: MensajeMock[];
  /** Solo en las solicitudes de alta como cliente (PI-68). */
  alta_cliente?: { tipo_cliente: 'particular' | 'empresa'; apellidos: string | null; documento_fiscal: string; direccion: DireccionMock };
}

function solicitudes(): SolicitudMock[] {
  const base = { motivo_resolucion: null, revisada_en: null };
  const sol = (s: Omit<SolicitudMock, 'mensajes' | 'motivo_resolucion' | 'revisada_en'>): SolicitudMock => ({
    ...base, ...s, mensajes: s.texto ? [{ autor: 'solicitante', texto: s.texto, momento: s.recibida_en }] : [],
  });
  const lista = [
    sol({ id: '1', origen: 'correo', tipo: null, nombre: 'Distribuciones Ejemplo, S. L.', email: 'contacto@distribuciones.example', telefono: null,
      destinatario_email: 'lucia.moreno@amason.es', asunto: 'Queremos vender nuestros productos con vosotros',
      texto: 'Buenos días:\n\nSomos una distribuidora de menaje y nos gustaría vender a través de amaSón. ¿Con quién podemos hablar?\n\nUn saludo.',
      estado: 'pendiente', recibida_en: '2026-12-15T08:12:00.000Z' }),
    sol({ id: '2', origen: 'alta', tipo: 'punto_recogida', nombre: 'Papelería La Prueba', email: 'papeleria@prueba.example', telefono: '955000777',
      destinatario_email: null, asunto: null, texto: 'Tenemos un local en el centro y queremos ser punto de recogida.',
      estado: 'pendiente', recibida_en: '2026-12-14T17:40:00.000Z' }),
    sol({ id: '3', origen: 'correo', tipo: null, nombre: 'Ofertas Increíbles', email: 'ofertas@ficticio.example', telefono: null,
      destinatario_email: 'ernesto.cazzo@amason.es', asunto: 'Compra seguidores', texto: 'Le ofrecemos seguidores a buen precio.',
      estado: 'rechazada', recibida_en: '2026-12-13T10:05:00.000Z' }),
  ];
  lista[2].motivo_resolucion = 'No es una propuesta de colaboración.';
  lista[2].revisada_en = '2026-12-13T11:00:00.000Z';
  lista[2].mensajes.push({ autor: 'amason', texto: 'Tu solicitud no ha sido aceptada. Motivo: No es una propuesta de colaboración.', momento: '2026-12-13T11:00:00.000Z' });
  return lista;
}

export class MockTerceros {
  clientes: ClienteMock[] = clientes();
  private proveedores: ProveedorMock[] = proveedores();
  private solicitudes: SolicitudMock[] = solicitudes();
  /** Contraseña elegida en cada solicitud de alta pendiente; nunca sale en las respuestas. */
  private clavesDeAlta = new Map<string, string>();
  /** ¿Hay ya una cuenta con ese correo? Lo conecta el backend simulado con `ident`. */
  existeCuenta: (email: string) => boolean = () => false;
  /** Crea la cuenta del cliente con el rol CLIENTE y devuelve su id. Lo conecta el backend simulado. */
  crearCuentaDeCliente: (email: string, nombre: string, clave: string) => string = () => '0';

  reset(): void {
    this.clientes = clientes();
    this.proveedores = proveedores();
    this.solicitudes = solicitudes();
    this.clavesDeAlta.clear();
  }

  /**
   * POST /terceros/solicitudes/alta-cliente, sin sesión (PI-68, 17 dic 2026): el cliente no se
   * registra él mismo; pide el alta y queda en la cola de solicitudes. Como
   * backend/modulos/terceros/src/alta_clientes.rs.
   */
  solicitarAlta(body: unknown): MockResult {
    const b = (body ?? {}) as Record<string, unknown>;
    const tipo = b['tipo'] === 'empresa' ? 'empresa' : b['tipo'] === 'particular' ? 'particular' : null;
    if (!tipo) return validacion('tipo', 'debe ser «particular» o «empresa»');
    const nombre = nombreYApellidos(tipo === 'empresa', b['nombre'], b['apellidos']);
    if ('status' in nombre) return nombre;
    const comun = comprobarComun(b, true);
    if ('status' in comun) return comun;
    const clave = typeof b['contrasena'] === 'string' ? b['contrasena'] : '';
    if ([...clave].length < 10) return validacion('contrasena', 'debe tener al menos 10 caracteres');
    if (clave !== clave.trim()) return validacion('contrasena', 'no puede empezar ni acabar en espacio');
    const email = comun.email!;
    if (this.existeCuenta(email)) return conflicto('ya hay una cuenta con ese correo: entra con ella o pide a amaSón que te ayude');
    if (this.clientes.some((c) => c.documento_fiscal === comun.documento_fiscal)) return conflicto('ya hay un cliente con ese documento: pide a amaSón que te dé acceso');
    if (this.clientes.some((c) => c.email === email)) return conflicto('ya hay un cliente con ese correo: pide a amaSón que te dé acceso');
    if (this.solicitudes.some((x) => x.estado === 'pendiente' && x.email === email)) return conflicto('ya tenemos una solicitud con ese correo; espera a que la revisemos');
    const comentario = typeof b['comentario'] === 'string' && b['comentario'].trim() ? b['comentario'].trim() : null;
    const id = String(Math.max(0, ...this.solicitudes.map((x) => Number(x.id))) + 1);
    const ahora = new Date().toISOString();
    this.solicitudes.push({
      id, origen: 'alta', tipo: 'cliente', nombre: nombre.nombre, email, telefono: comun.telefono!, destinatario_email: null,
      asunto: 'Solicitud de alta como cliente', texto: comentario, estado: 'pendiente', motivo_resolucion: null, revisada_en: null,
      recibida_en: ahora, mensajes: comentario ? [{ autor: 'solicitante', texto: comentario, momento: ahora }] : [],
      alta_cliente: { tipo_cliente: tipo, apellidos: nombre.apellidos, documento_fiscal: comun.documento_fiscal!, direccion: comun.direccion! },
    });
    this.clavesDeAlta.set(id, clave);
    return { status: 201, body: { id } };
  }

  /** Colaborador validado al que se puede escribir (RF-95, PI-114): empresa cliente o proveedor de alta. */
  /** Proveedores simulados, para compras (solo lectura). */
  listaProveedores(): readonly ProveedorMock[] {
    return this.proveedores;
  }

  esColaborador(email: string): boolean {
    const e = email.trim().toLowerCase();
    return this.clientes.some((c) => c.tipo === 'empresa' && c.estado === 'alta' && c.email.toLowerCase() === e)
      || this.proveedores.some((p) => p.estado === 'alta' && p.email.toLowerCase() === e);
  }

  /**
   * Solicitud pendiente que el módulo de puntos acepta como punto de recogida (RN-13), como
   * `terceros::interfaz::aprobar_como_punto`: la marca aceptada y devuelve con qué datos escribió.
   * Devuelve un error 404/409 si no existe o ya está resuelta.
   */
  solicitudParaPunto(id: string): { nombre: string; email: string; telefono: string | null } | MockResult {
    const s = this.solicitudes.find((x) => x.id === id);
    if (!s) return problem(404, 'No existe: solicitud', 'no_encontrado');
    if (s.estado !== 'pendiente') return conflicto('la solicitud ya está resuelta');
    return { nombre: s.nombre, email: s.email, telefono: s.telefono };
  }

  /** Marca la solicitud como aceptada como punto de recogida y se lo dice al comercio. */
  aceptarComoPunto(id: string, motivo: string | null): void {
    const s = this.solicitudes.find((x) => x.id === id);
    if (!s) return;
    const ahora = new Date().toISOString();
    Object.assign(s, { estado: 'aprobada', tipo: 'punto_recogida', motivo_resolucion: motivo, revisada_en: ahora });
    s.mensajes.push({ autor: 'amason', texto: 'Tu solicitud ha sido aceptada. Ya eres punto de recogida de amaSón.', momento: ahora });
  }

  /** /terceros/clientes y /terceros/proveedores. null si la ruta no es de aquí. */
  handle(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[]): MockResult | null {
    const r = this.route(method, route, query, body, perms);
    // Como por HTTP: cada respuesta es una copia, nunca el objeto guardado.
    return r && r.body !== undefined ? { ...r, body: structuredClone(r.body) } : r;
  }

  private route(method: string, route: string, query: URLSearchParams, body: unknown, perms: string[]): MockResult | null {
    const sol = route.match(/^\/terceros\/solicitudes(?:\/([^/]+))?(?:\/(responder|aprobar|aprobar-alta|rechazar))?$/);
    if (sol) return this.rutaSolicitudes(method, sol[1] ? decodeURIComponent(sol[1]) : null, sol[2] ?? null, query, (body ?? {}) as Record<string, unknown>, perms);
    const m = route.match(/^\/terceros\/(clientes|proveedores)(?:\/([^/]+))?(\/reactivar)?$/);
    if (!m) return null;
    const kind = m[1] as 'clientes' | 'proveedores';
    const id = m[2] ? decodeURIComponent(m[2]) : null;
    const has = (accion: string) => perms.includes(`terceros.${kind}_${accion}`);
    const deny = (accion: string) => prohibido(`terceros.${kind}_${accion}`);
    const b = (body ?? {}) as Record<string, unknown>;

    if (!id) {
      if (method === 'GET') {
        // El buscador de «Nuevo pedido» también lista clientes (HU-09).
        if (!has('ver') && !(kind === 'clientes' && perms.includes('pedidos.pedidos_crear'))) return deny('ver');
        return this.list(kind, query);
      }
      if (method === 'POST') return has('crear') ? this.create(kind, b) : deny('crear');
      return null;
    }
    if (m[3]) return method === 'POST' ? (has('dar_baja') ? this.setEstado(kind, id, true, null) : deny('dar_baja')) : null;
    if (method === 'GET') {
      if (!has('ver')) return deny('ver');
      const f = this.find(kind, id);
      return f ? { status: 200, body: fichaPublica(f) } : noEncontrado(kind);
    }
    if (method === 'PATCH') return has('modificar') ? this.update(kind, id, b) : deny('modificar');
    if (method === 'DELETE') return has('dar_baja') ? this.setEstado(kind, id, false, query.get('motivo')) : deny('dar_baja');
    return null;
  }

  private find(kind: 'clientes' | 'proveedores', id: string): ClienteMock | ProveedorMock | undefined {
    return kind === 'clientes' ? this.clientes.find((c) => c.id === id) : this.proveedores.find((p) => p.id === id);
  }

  private list(kind: 'clientes' | 'proveedores', q: URLSearchParams): MockResult {
    const estado = q.get('estado');
    const tipo = q.get('tipo');
    const buscar = (q.get('buscar') ?? '').trim().toLowerCase();
    if (estado && estado !== 'alta' && estado !== 'baja') return validacion('estado', 'debe ser «alta» o «baja»');
    const pagina = Math.max(1, Number(q.get('pagina') ?? 1));
    const tam = Math.min(200, Math.max(1, Number(q.get('tam') ?? 50)));
    const filas =
      kind === 'clientes'
        ? this.clientes
            .filter((c) => (!estado || c.estado === estado) && (!tipo || c.tipo === tipo))
            .filter((c) => !buscar || `${c.codigo} ${c.nombre} ${c.apellidos ?? ''} ${c.email} ${c.documento_fiscal}`.toLowerCase().includes(buscar))
            .map(({ id, codigo, tipo, nombre, apellidos, email, telefono, estado }) => ({ id, codigo, tipo, nombre, apellidos, email, telefono, estado }))
        : this.proveedores
            .filter((p) => !estado || p.estado === estado)
            .filter((p) => !buscar || `${p.codigo} ${p.razon_social} ${p.email} ${p.documento_fiscal}`.toLowerCase().includes(buscar))
            .map(({ id, codigo, razon_social, email, telefono, estado }) => ({ id, codigo, razon_social, email, telefono, estado }));
    return { status: 200, body: { datos: filas.slice((pagina - 1) * tam, pagina * tam), pagina, tam, total: filas.length } };
  }

  // ---------- Alta y cambios ----------

  private create(kind: 'clientes' | 'proveedores', b: Record<string, unknown>): MockResult {
    const comun = comprobarComun(b, true);
    if ('status' in comun) return comun;
    const hoy = new Date().toISOString().slice(0, 10);
    if (kind === 'clientes') {
      const tipo = b['tipo'] === 'empresa' ? 'empresa' : b['tipo'] === 'particular' ? 'particular' : null;
      if (!tipo) return validacion('tipo', 'debe ser «particular» o «empresa»');
      const nombre = nombreYApellidos(tipo === 'empresa', b['nombre'], b['apellidos']);
      if ('status' in nombre) return nombre;
      const es_comercial = b['es_comercial'] === undefined || b['es_comercial'] === null ? true : !!b['es_comercial'];
      const es_logistico = !!b['es_logistico'];
      if (!es_comercial && !es_logistico) return validacion('es_comercial', 'el cliente debe ser comercial, logístico o las dos cosas');
      const dup = this.duplicadoCliente(comun.documento_fiscal!, comun.email!, null);
      if (dup) return dup;
      const id = String(Math.max(0, ...this.clientes.map((c) => Number(c.id))) + 1);
      const codigo = `CLI-${id.padStart(6, '0')}`;
      this.clientes.push({
        id, codigo, tipo, ...nombre, documento_fiscal: comun.documento_fiscal!, email: comun.email!, telefono: comun.telefono!,
        direccion: comun.direccion!, es_comercial, es_logistico, estado: 'alta', fecha_alta: hoy, fecha_baja: null, motivo_baja: null, usuarioId: null,
      });
      return { status: 201, body: { id, codigo } };
    }
    const razon = texto('razon_social', b['razon_social'], 150);
    if (typeof razon !== 'string') return razon;
    const dup = this.duplicadoProveedor(comun.documento_fiscal!, comun.email!, null);
    if (dup) return dup;
    const condiciones = typeof b['condiciones'] === 'string' && b['condiciones'].trim() ? b['condiciones'].trim() : null;
    if (condiciones && condiciones.length > 5000) return validacion('condiciones', 'admite hasta 5000 caracteres');
    const id = String(Math.max(0, ...this.proveedores.map((p) => Number(p.id))) + 1);
    const codigo = `PRV-${id.padStart(6, '0')}`;
    this.proveedores.push({
      id, codigo, razon_social: razon, documento_fiscal: comun.documento_fiscal!, email: comun.email!, telefono: comun.telefono!,
      direccion: comun.direccion!, condiciones, estado: 'alta', fecha_alta: hoy, fecha_baja: null, motivo_baja: null,
    });
    return { status: 201, body: { id, codigo } };
  }

  private update(kind: 'clientes' | 'proveedores', id: string, b: Record<string, unknown>): MockResult {
    const actual = this.find(kind, id);
    if (!actual) return noEncontrado(kind);
    const campos = kind === 'clientes'
      ? ['nombre', 'apellidos', 'documento_fiscal', 'email', 'telefono', 'direccion', 'es_comercial', 'es_logistico']
      : ['razon_social', 'documento_fiscal', 'email', 'telefono', 'direccion', 'condiciones'];
    if (!campos.some((c) => b[c] !== undefined && b[c] !== null)) return validacion(kind === 'clientes' ? 'nombre' : 'razon_social', 'indica al menos un dato que cambiar');
    const comun = comprobarComun(b, false);
    if ('status' in comun) return comun;
    const documento = comun.documento_fiscal ?? actual.documento_fiscal;
    const email = comun.email ?? actual.email;
    if (kind === 'clientes') {
      const c = actual as ClienteMock;
      const nombre = nombreYApellidos(c.tipo === 'empresa', b['nombre'] ?? c.nombre, b['apellidos'] ?? c.apellidos);
      if ('status' in nombre) return nombre;
      const es_comercial = typeof b['es_comercial'] === 'boolean' ? b['es_comercial'] : c.es_comercial;
      const es_logistico = typeof b['es_logistico'] === 'boolean' ? b['es_logistico'] : c.es_logistico;
      if (!es_comercial && !es_logistico) return validacion('es_comercial', 'el cliente debe ser comercial, logístico o las dos cosas');
      const dup = this.duplicadoCliente(documento, email, c.id);
      if (dup) return dup;
      Object.assign(c, nombre, { documento_fiscal: documento, email, telefono: comun.telefono ?? c.telefono, direccion: comun.direccion ?? c.direccion, es_comercial, es_logistico });
      return { status: 204 };
    }
    const p = actual as ProveedorMock;
    let razon = p.razon_social;
    if (b['razon_social'] !== undefined && b['razon_social'] !== null) {
      const r = texto('razon_social', b['razon_social'], 150);
      if (typeof r !== 'string') return r;
      razon = r;
    }
    const dup = this.duplicadoProveedor(documento, email, p.id);
    if (dup) return dup;
    const condiciones = typeof b['condiciones'] === 'string' ? b['condiciones'].trim() || null : p.condiciones;
    Object.assign(p, { razon_social: razon, documento_fiscal: documento, email, telefono: comun.telefono ?? p.telefono, direccion: comun.direccion ?? p.direccion, condiciones });
    return { status: 204 };
  }

  private setEstado(kind: 'clientes' | 'proveedores', id: string, alta: boolean, motivo: string | null): MockResult {
    const f = this.find(kind, id);
    if (!f) return noEncontrado(kind);
    const uno = kind === 'clientes' ? 'el cliente' : 'el proveedor';
    if (alta && f.estado === 'alta') return conflicto(`${uno} no está dado de baja`);
    if (!alta && f.estado === 'baja') return conflicto(`${uno} ya está dado de baja`);
    const m = motivo?.trim() || null;
    if (m && m.length > 255) return validacion('motivo', 'admite hasta 255 caracteres');
    Object.assign(f, alta
      ? { estado: 'alta', fecha_baja: null, motivo_baja: null }
      : { estado: 'baja', fecha_baja: new Date().toISOString().slice(0, 10), motivo_baja: m });
    return { status: 204 };
  }

  // ---------- Solicitudes de colaboración (RF-98), como backend/modulos/terceros/src/solicitudes.rs ----------

  private rutaSolicitudes(method: string, id: string | null, accion: string | null, q: URLSearchParams, b: Record<string, unknown>, perms: string[]): MockResult | null {
    const ver = 'terceros.solicitudes_ver';
    const resolver = 'terceros.solicitudes_resolver';
    if (!id) {
      if (method !== 'GET') return null;
      if (!perms.includes(ver)) return prohibido(ver);
      const estado = q.get('estado');
      const buscar = (q.get('buscar') ?? '').trim().toLowerCase();
      const filas = this.solicitudes
        .filter((x) => !estado || x.estado === estado)
        .filter((x) => !buscar || `${x.nombre} ${x.email} ${x.asunto ?? ''}`.toLowerCase().includes(buscar))
        .sort((a, c) => c.recibida_en.localeCompare(a.recibida_en))
        .map(({ texto: _t, mensajes: _m, ...x }) => ({ ...x, mensajes: [] }));
      const pagina = Math.max(1, Number(q.get('pagina') ?? 1));
      const tam = Math.min(200, Math.max(1, Number(q.get('tam') ?? 50)));
      return { status: 200, body: { datos: filas.slice((pagina - 1) * tam, pagina * tam), pagina, tam, total: filas.length } };
    }
    const s = this.solicitudes.find((x) => x.id === id);
    if (!accion) {
      if (method !== 'GET') return null;
      if (!perms.includes(ver)) return prohibido(ver);
      return s ? { status: 200, body: s } : problem(404, 'No existe: solicitud', 'no_encontrado');
    }
    if (method !== 'POST') return null;
    if (!perms.includes(resolver)) return prohibido(resolver);
    if (!s) return problem(404, 'No existe: solicitud', 'no_encontrado');
    if (s.estado !== 'pendiente') return conflicto('la solicitud ya está resuelta');
    const ahora = new Date().toISOString();
    const escribir = (t: string) => s.mensajes.push({ autor: 'amason', texto: t, momento: ahora });
    if (accion === 'responder') {
      const t = texto('texto', b['texto'], 10000);
      if (typeof t !== 'string') return t;
      escribir(t);
      return { status: 204 };
    }
    if (accion === 'rechazar') {
      const motivo = texto('motivo', b['motivo'], 500);
      if (typeof motivo !== 'string') return motivo;
      Object.assign(s, { estado: 'rechazada', motivo_resolucion: motivo, revisada_en: ahora });
      this.clavesDeAlta.delete(s.id);
      escribir(`Tu solicitud no ha sido aceptada. Motivo: ${motivo}`);
      return { status: 204 };
    }
    if (accion === 'aprobar-alta') {
      const alta = s.alta_cliente;
      const clave = this.clavesDeAlta.get(s.id);
      if (!alta || !clave) return conflicto('no es una solicitud de alta como cliente: acéptala como colaborador');
      if (this.existeCuenta(s.email)) return conflicto('ya existe una cuenta con ese correo');
      const creada = this.create('clientes', {
        tipo: alta.tipo_cliente, nombre: s.nombre, apellidos: alta.apellidos, documento_fiscal: alta.documento_fiscal, email: s.email,
        telefono: s.telefono, direccion: alta.direccion, es_comercial: true, es_logistico: true,
      });
      if (creada.status !== 201) return creada;
      const ficha = creada.body as { id: string; codigo: string };
      const usuarioId = this.crearCuentaDeCliente(s.email, alta.apellidos ? `${s.nombre} ${alta.apellidos}` : s.nombre, clave);
      const cliente = this.clientes.find((c) => c.id === ficha.id);
      if (cliente) cliente.usuarioId = usuarioId;
      const motivo = typeof b['motivo'] === 'string' && b['motivo'].trim() ? b['motivo'].trim() : null;
      Object.assign(s, { estado: 'aprobada', motivo_resolucion: motivo, revisada_en: ahora });
      this.clavesDeAlta.delete(s.id);
      escribir('Tu solicitud de alta como cliente ha sido aceptada. Ya puedes entrar en amaSón con tu correo y la contraseña que elegiste al pedir el alta.');
      return { status: 200, body: { ficha_id: ficha.id, codigo: ficha.codigo, usuario_id: usuarioId } };
    }
    if (s.alta_cliente) return conflicto('es una solicitud de alta como cliente: acéptala con «Aceptar alta», que crea también su cuenta');
    // Aceptar: da de alta la ficha con el correo con el que escribió (PI-114).
    const tipo = b['tipo'];
    if (tipo === 'punto_recogida') return conflicto('los puntos de recogida se aceptan desde el módulo de puntos de recogida');
    if (tipo !== 'cliente' && tipo !== 'proveedor') return validacion('tipo', 'debe ser «cliente» o «proveedor»');
    const telefono = (typeof b['telefono'] === 'string' && b['telefono'].trim()) || s.telefono;
    if (!telefono) return validacion('telefono', 'la solicitud no trae teléfono: indícalo');
    const nombre = (typeof b['nombre'] === 'string' && b['nombre'].trim()) || s.nombre;
    const alta = tipo === 'cliente'
      ? this.create('clientes', { tipo: 'empresa', nombre, documento_fiscal: b['documento_fiscal'], email: s.email, telefono, direccion: b['direccion'], es_comercial: true })
      : this.create('proveedores', { razon_social: nombre, documento_fiscal: b['documento_fiscal'], email: s.email, telefono, direccion: b['direccion'] });
    if (alta.status !== 201) return alta;
    const motivo = typeof b['motivo'] === 'string' && b['motivo'].trim() ? b['motivo'].trim() : null;
    Object.assign(s, { estado: 'aprobada', tipo, motivo_resolucion: motivo, revisada_en: ahora });
    escribir('Tu solicitud ha sido aceptada. Ya puedes escribir a los trabajadores de amaSón.');
    const creado = alta.body as { id: string; codigo: string };
    return { status: 200, body: { tipo, ficha_id: creado.id, codigo: creado.codigo } };
  }

  private duplicadoCliente(documento: string, email: string, salvo: string | null): MockResult | null {
    const otros = this.clientes.filter((c) => c.id !== salvo);
    if (otros.some((c) => c.documento_fiscal === documento)) return conflicto('ya existe un cliente con ese documento fiscal');
    if (otros.some((c) => c.email === email)) return conflicto('ya existe un cliente con ese correo');
    return null;
  }

  private duplicadoProveedor(documento: string, email: string, salvo: string | null): MockResult | null {
    const otros = this.proveedores.filter((p) => p.id !== salvo);
    if (otros.some((p) => p.documento_fiscal === documento)) return conflicto('ya existe un proveedor con ese documento fiscal');
    if (otros.some((p) => p.email === email)) return conflicto('ya existe un proveedor con ese correo');
    return null;
  }
}

/** La ficha tal como la devuelve el servidor (sin datos internos del simulado). */
function fichaPublica(f: ClienteMock | ProveedorMock) {
  if ('razon_social' in f) return { ...f };
  const { usuarioId, ...c } = f;
  return { ...c, tiene_cuenta: usuarioId !== null };
}

// ---------- Validaciones, como backend/modulos/terceros/src/dominio.rs (PI-97) ----------

type Comun = { documento_fiscal?: string; email?: string; telefono?: string; direccion?: DireccionMock };

/** Documento fiscal, correo, teléfono y dirección: obligatorios en el alta, opcionales al modificar. */
function comprobarComun(b: Record<string, unknown>, alta: boolean): Comun | MockResult {
  const out: Comun = {};
  const falta = (campo: string) => alta && (b[campo] === undefined || b[campo] === null);
  if (falta('documento_fiscal') || (b['documento_fiscal'] ?? null) !== null) {
    const d = documentoFiscal(String(b['documento_fiscal'] ?? ''));
    if (!d) return validacion('documento_fiscal', 'debe ser un DNI, NIE o CIF válido, con su letra o dígito de control');
    out.documento_fiscal = d;
  }
  if (falta('email') || (b['email'] ?? null) !== null) {
    const e = String(b['email'] ?? '').trim().toLowerCase();
    const [u, dominio, ...resto] = e.split('@');
    if (!u || !dominio || resto.length || !dominio.includes('.') || dominio.startsWith('.') || dominio.endsWith('.') || /\s/.test(e)) {
      return validacion('email', 'debe ser una dirección de correo');
    }
    out.email = e;
  }
  if (falta('telefono') || (b['telefono'] ?? null) !== null) {
    const t = String(b['telefono'] ?? '').replace(/[\s-]/g, '');
    if (!(/^\d{9}$/.test(t) || /^\+\d{8,15}$/.test(t))) return validacion('telefono', 'debe tener 9 dígitos, o prefijo internacional con +');
    out.telefono = t;
  }
  if (falta('direccion') || (b['direccion'] ?? null) !== null) {
    const d = (b['direccion'] ?? {}) as Record<string, unknown>;
    const pais = String(d['pais'] ?? 'ES').trim().toUpperCase() || 'ES';
    if (!/^[A-Z]{2}$/.test(pais)) return validacion('pais', 'debe ser un código de país de dos letras, por ejemplo ES');
    const cp = String(d['codigo_postal'] ?? '').trim();
    if (pais === 'ES' ? !/^\d{5}$/.test(cp) : !/^[A-Za-z0-9 -]{1,10}$/.test(cp)) return validacion('codigo_postal', 'en España tiene 5 dígitos');
    const linea1 = texto('linea1', d['linea1'], 150);
    if (typeof linea1 !== 'string') return linea1;
    const localidad = texto('localidad', d['localidad'], 100);
    if (typeof localidad !== 'string') return localidad;
    const provincia = texto('provincia', d['provincia'], 100);
    if (typeof provincia !== 'string') return provincia;
    const linea2 = typeof d['linea2'] === 'string' && d['linea2'].trim() ? d['linea2'].trim() : null;
    out.direccion = { linea1, linea2, codigo_postal: cp, localidad, provincia, pais };
  }
  return out;
}

function nombreYApellidos(empresa: boolean, nombre: unknown, apellidos: unknown): { nombre: string; apellidos: string | null } | MockResult {
  const n = texto('nombre', nombre, 150);
  if (typeof n !== 'string') return n;
  const a = typeof apellidos === 'string' && apellidos.trim() ? apellidos.trim() : null;
  if (empresa && a) return validacion('apellidos', 'una empresa no lleva apellidos');
  if (!empresa && !a) return validacion('apellidos', 'son obligatorios en un particular');
  return { nombre: n, apellidos: a };
}

function texto(campo: string, valor: unknown, maximo: number): string | MockResult {
  const t = typeof valor === 'string' ? valor.trim() : '';
  return t && t.length <= maximo ? t : validacion(campo, `es obligatorio y admite hasta ${maximo} caracteres`);
}

const LETRAS_DNI = 'TRWAGMYFPDXBNJZSQVHLCKE';

/** DNI, NIE o CIF con su letra o dígito de control; en mayúsculas y sin espacios, guiones ni puntos. */
export function documentoFiscal(texto: string): string | null {
  const d = texto.replace(/[\s.-]/g, '').toUpperCase();
  if (/^\d{8}[A-Z]$/.test(d)) return LETRAS_DNI[Number(d.slice(0, 8)) % 23] === d[8] ? d : null;
  if (/^[XYZ]\d{7}[A-Z]$/.test(d)) {
    const n = Number('XYZ'.indexOf(d[0]) + d.slice(1, 8));
    return LETRAS_DNI[n % 23] === d[8] ? d : null;
  }
  if (/^[ABCDEFGHJNPQRSUVW]\d{7}[0-9A-J]$/.test(d)) {
    const digitos = d.slice(1, 8).split('').map(Number);
    let suma = 0;
    digitos.forEach((x, i) => {
      if (i % 2 === 0) {
        const doble = x * 2;
        suma += Math.floor(doble / 10) + (doble % 10);
      } else suma += x;
    });
    const control = (10 - (suma % 10)) % 10;
    const letra = 'JABCDEFGHI'[control];
    return d[8] === String(control) || d[8] === letra ? d : null;
  }
  return null;
}

const prohibido = (permiso: string) =>
  problem(403, 'No tienes permiso para esta acción', 'prohibido', undefined, undefined, `no tienes permiso para esta operación (${permiso})`);
const noEncontrado = (kind: 'clientes' | 'proveedores') => problem(404, `No existe: ${kind === 'clientes' ? 'cliente' : 'proveedor'}`, 'no_encontrado');
const conflicto = (detail: string) => problem(409, 'La operación entra en conflicto con el estado actual', 'conflicto', undefined, undefined, detail);
const validacion = (campo: string, detail: string) =>
  problem(422, 'Revisa los datos del formulario', 'validacion', undefined, campo, `dato no válido en «${campo}»: ${detail}`);
