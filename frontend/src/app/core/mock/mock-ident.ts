import { DEPARTMENT_NAMES } from '../auth/auth.models';
import { CATALOGO_PERMISOS, PERMISOS_POR_ROL, TODOS_LOS_PERMISOS } from '../auth/matriz-permisos';
import { MOCK_ROLES, MOCK_USERS, MockAccount } from './mock-data';

type Result = { status: number; body?: unknown };

interface Rol {
  codigo: string;
  nombre: string;
  descripcion: string | null;
  es_sistema: boolean;
  estado: 'alta' | 'baja';
}

interface Concesion {
  id: string;
  rol: string;
  permiso: string;
  ambito: 'propio' | 'todos';
  departamento: string | null;
}

interface Asignacion {
  id: string;
  rol: string;
  departamento: string | null;
  desde: string;
  hasta: string | null;
}

/** Permisos que solo concede o retira un superadministrador (P-04, P-07). */
const RESERVADOS = ['ident.permisos_gestionar', 'ident.parametros_gestionar'];
/** Roles que asigna solo quien gestiona permisos (administración, P-12). */
const ROLES_DE_ADMINISTRACION = ['ADMIN', 'JEFE_DEPTO'];
const CODIGO_ROL = /^[A-Z][A-Z0-9_]{1,39}$/;
/** Copia de las cuentas tal como empiezan, para que `reset()` deshaga altas, bajas y cambios. */
const CUENTAS_INICIALES = MOCK_USERS.map((u) => ({ ...u, roles: u.roles.map((r) => ({ ...r })) }));

/**
 * Gestión de roles y permisos del módulo `ident` en el backend simulado, con las mismas rutas y
 * reglas que el servidor real (backend/modulos/ident: roles.rs y gestion.rs; §8.1 de los
 * requisitos). Los cambios valen al instante (P-21): la sesión siguiente ya los refleja.
 * Estado solo en memoria; los datos son ficticios (RF-06).
 */
export class MockIdent {
  /** Cuentas simuladas (las de MOCK_USERS más las que se den de alta). */
  usuarios: MockAccount[] = [];
  /** Contraseñas cambiadas o fijadas; las demás son MOCK_PASSWORD. */
  readonly passwords = new Map<string, string>();
  private roles: Rol[] = [];
  private concesiones: Concesion[] = [];
  private asignaciones = new Map<string, Asignacion[]>();
  /**
   * Buzón personal de cada cuenta que ya lo tiene (hoja del cliente, bloque 5). Las cuentas de
   * partida ya lo tienen (el correo simulado las usa); las nuevas, si lo crea administración.
   */
  private buzones = new Map<string, string>();
  private seq = 0;

  constructor() {
    this.reset();
  }

  reset(): void {
    this.seq = 0;
    // Se reutilizan los objetos de MOCK_USERS (otras piezas los consultan), con sus datos iniciales.
    // Los roles se copian uno a uno: si no, lo que cambie una prueba lo verían las siguientes (T-FE-N06).
    MOCK_USERS.forEach((u, i) => Object.assign(u, CUENTAS_INICIALES[i], { roles: CUENTAS_INICIALES[i].roles.map((r) => ({ ...r })) }));
    this.usuarios = [...MOCK_USERS];
    this.passwords.clear();
    this.buzones = new Map(MOCK_USERS.filter((u) => u.type === 'interno').map((u) => [u.id, u.email.toLowerCase()]));
    this.roles = MOCK_ROLES.map(([codigo, nombre, descripcion]) => ({ codigo, nombre, descripcion, es_sistema: true, estado: 'alta' }));
    this.concesiones = Object.entries(PERMISOS_POR_ROL).flatMap(([rol, permisos]) =>
      permisos.map((permiso) => ({ id: this.nextId(), rol, permiso, ambito: 'todos' as const, departamento: null })),
    );
    this.asignaciones = new Map(
      MOCK_USERS.map((u) => [u.id, u.roles.map((r) => ({ id: this.nextId(), rol: r.rol, departamento: r.departamento, desde: '2026-12-01', hasta: null }))]),
    );
  }

  /** ¿Hay alguna cuenta con ese correo? */
  existeCuenta(email: string): boolean {
    const e = email.trim().toLowerCase();
    return this.usuarios.some((u) => u.email.toLowerCase() === e);
  }

  /**
   * Cuenta de cliente creada al aceptar su solicitud de alta (PI-68), como
   * `ident::interfaz::crear_cuenta_de_cliente`: rol CLIENTE, con la contraseña que eligió y sin
   * obligarle a cambiarla. Devuelve su id.
   */
  crearCuentaDeCliente(email: string, nombre: string, clave: string): string {
    const id = String(Math.max(0, ...this.usuarios.map((u) => Number(u.id) || 0)) + 1);
    this.usuarios.push({
      id, fullName: nombre, email: email.trim().toLowerCase(), type: 'cliente', status: 'activo', superadmin: false,
      mustChangePassword: false, roles: [{ rol: 'CLIENTE', departamento: null }],
    });
    this.asignaciones.set(id, [{ id: this.nextId(), rol: 'CLIENTE', departamento: null, desde: new Date().toISOString().slice(0, 10), hasta: null }]);
    this.passwords.set(id, clave);
    return id;
  }

  /** Roles vigentes del usuario, como los devuelve GET /ident/sesion. */
  rolesOf(user: MockAccount): { rol: string; departamento: string | null }[] {
    return this.vigentes(user.id).map((a) => ({ rol: a.rol, departamento: a.departamento }));
  }

  isSuperAdmin(user: MockAccount): boolean {
    return this.vigentes(user.id).some((a) => a.rol === 'SUPERADMIN');
  }

  /** Permisos que tiene ahora el usuario (P-21: se calculan en cada petición). */
  permissionsOf(user: MockAccount): string[] {
    if (this.isSuperAdmin(user)) return [...TODOS_LOS_PERMISOS];
    const roles = this.vigentes(user.id);
    return [
      ...new Set(
        this.concesiones
          .filter((c) => this.rolDeAlta(c.rol) && roles.some((r) => r.rol === c.rol && (!c.departamento || c.departamento === r.departamento)))
          .map((c) => c.permiso),
      ),
    ].sort();
  }

  /** Filas de GET /ident/usuarios. */
  userRows(users: MockAccount[]) {
    return users.map((u) => ({
      id: u.id, correo: u.email, nombre_visible: u.fullName, tipo: u.type, estado: u.status, ultimo_acceso: null,
      roles: this.vigentes(u.id).map(({ id, rol, departamento, desde, hasta }) => ({ id, rol, departamento, desde, ...(hasta ? { hasta } : {}) })),
    }));
  }

  /** Rutas de roles, permisos, departamentos y asignaciones. null si la ruta no es de aquí. */
  handle(method: string, route: string, body: unknown, actor: MockAccount, perms: string[]): Result | null {
    const b = (body ?? {}) as Record<string, unknown>;
    const ver = () => (perms.includes('ident.permisos_ver') ? null : prohibido());

    if (method === 'GET' && route === '/ident/departamentos') {
      return ver() ?? ok(pagina(Object.entries(DEPARTMENT_NAMES).map(([codigo, nombre]) => ({ codigo, nombre, estado: 'alta' }))));
    }
    if (method === 'GET' && route === '/ident/permisos') return ver() ?? ok(pagina(CATALOGO_PERMISOS.map((p) => ({ ...p }))));
    if (method === 'GET' && route === '/ident/roles') return ver() ?? ok(pagina(this.roles.map((r) => ({ ...r }))));
    if (method === 'POST' && route === '/ident/roles') return this.crearRol(b, perms);

    const rol = route.match(/^\/ident\/roles\/([^/]+)$/);
    if (rol && method === 'PATCH') return this.modificarRol(decodeURIComponent(rol[1]), b, perms);
    if (rol && method === 'DELETE') return this.cambiarEstadoRol(decodeURIComponent(rol[1]), false, perms);
    const reactivar = route.match(/^\/ident\/roles\/([^/]+)\/reactivar$/);
    if (reactivar && method === 'POST') return this.cambiarEstadoRol(decodeURIComponent(reactivar[1]), true, perms);

    const permisos = route.match(/^\/ident\/roles\/([^/]+)\/permisos$/);
    if (permisos && method === 'GET') {
      const codigo = decodeURIComponent(permisos[1]);
      if (ver()) return ver();
      if (!this.rol(codigo)) return noEncontrado('rol');
      return ok(pagina(this.concesiones.filter((c) => c.rol === codigo).map(({ id, permiso, ambito, departamento }) => ({
        id, permiso, ambito, departamento, sensible: sensible(permiso),
      }))));
    }
    if (permisos && method === 'POST') return this.conceder(decodeURIComponent(permisos[1]), b, actor, perms);
    const concesion = route.match(/^\/ident\/roles\/([^/]+)\/permisos\/([^/]+)$/);
    if (concesion && method === 'DELETE') return this.retirarPermiso(decodeURIComponent(concesion[1]), decodeURIComponent(concesion[2]), actor, perms);

    if (method === 'POST' && route === '/ident/usuarios') return this.crearUsuario(b, actor, perms);
    if (method === 'POST' && route === '/correo/buzones/personales') return this.crearBuzon(String(b['usuario_id'] ?? '').trim(), perms);
    const usuario = route.match(/^\/ident\/usuarios\/([^/]+)(?:\/(reactivar|eliminar|restablecer-contrasena))?$/);
    if (usuario) {
      const id = decodeURIComponent(usuario[1]);
      if (!usuario[2] && method === 'PATCH') return this.modificarUsuario(id, b, actor, perms);
      if (!usuario[2] && method === 'DELETE') return this.bajaUsuario(id, false, actor, perms);
      if (usuario[2] === 'reactivar' && method === 'POST') return this.bajaUsuario(id, true, actor, perms);
      if (usuario[2] === 'eliminar' && method === 'POST') return this.eliminarUsuario(id, actor, perms);
      if (usuario[2] === 'restablecer-contrasena' && method === 'POST') return this.restablecer(id, b, actor, perms);
    }

    const asignar = route.match(/^\/ident\/usuarios\/([^/]+)\/roles$/);
    if (asignar && method === 'POST') return this.asignar(decodeURIComponent(asignar[1]), b, actor, perms);
    const retirar = route.match(/^\/ident\/usuarios\/([^/]+)\/roles\/([^/]+)$/);
    if (retirar && method === 'DELETE') return this.retirarRol(decodeURIComponent(retirar[1]), decodeURIComponent(retirar[2]), actor, perms);
    return null;
  }

  // ---------- Roles ----------

  private crearRol(b: Record<string, unknown>, perms: string[]): Result {
    if (!perms.includes('ident.roles_gestionar')) return prohibido();
    const codigo = String(b['codigo'] ?? '').trim();
    const nombre = String(b['nombre'] ?? '').trim();
    if (!CODIGO_ROL.test(codigo)) return validacion('codigo', 'Entre 2 y 40 caracteres: mayúsculas sin tilde, cifras y guion bajo, empezando por letra');
    if (!nombre) return validacion('nombre', 'El nombre es obligatorio');
    if (this.rol(codigo)) return conflicto('ya existe un rol con ese código');
    const descripcion = String(b['descripcion'] ?? '').trim() || null;
    this.roles.push({ codigo, nombre, descripcion, es_sistema: false, estado: 'alta' });
    return { status: 201, body: { id: codigo } };
  }

  private modificarRol(codigo: string, b: Record<string, unknown>, perms: string[]): Result {
    if (!perms.includes('ident.roles_gestionar')) return prohibido();
    const rol = this.rol(codigo);
    if (!rol) return noEncontrado('rol');
    if (rol.es_sistema) return conflicto('los roles de sistema no se modifican');
    if (typeof b['nombre'] === 'string') {
      if (!b['nombre'].trim()) return validacion('nombre', 'El nombre es obligatorio');
      rol.nombre = b['nombre'].trim();
    }
    if (typeof b['descripcion'] === 'string') rol.descripcion = b['descripcion'].trim() || null;
    return { status: 204 };
  }

  private cambiarEstadoRol(codigo: string, alta: boolean, perms: string[]): Result {
    if (!perms.includes('ident.roles_gestionar')) return prohibido();
    const rol = this.rol(codigo);
    if (!rol) return noEncontrado('rol');
    if (alta) {
      if (rol.estado === 'alta') return conflicto('el rol no está dado de baja');
    } else {
      if (rol.es_sistema) return conflicto('los roles de sistema no se dan de baja');
      if (rol.estado === 'baja') return conflicto('el rol ya está dado de baja');
      const titulares = [...this.asignaciones.keys()].filter((u) => this.vigentes(u).some((a) => a.rol === codigo)).length;
      if (titulares > 0) return conflicto(`el rol lo tienen asignado ${titulares} usuarios`);
    }
    rol.estado = alta ? 'alta' : 'baja';
    return { status: 204 };
  }

  // ---------- Concesiones ----------

  private conceder(codigo: string, b: Record<string, unknown>, actor: MockAccount, perms: string[]): Result {
    const permiso = String(b['permiso'] ?? '');
    if (!perms.includes('ident.permisos_gestionar')) return prohibido();
    if (RESERVADOS.includes(permiso) && !this.isSuperAdmin(actor)) return prohibido(permiso);
    const rol = this.rol(codigo);
    if (!rol) return noEncontrado('rol');
    if (rol.estado !== 'alta') return conflicto('el rol está dado de baja');
    if (!TODOS_LOS_PERMISOS.includes(permiso)) return validacion('permiso', 'no existe en el catálogo de permisos');
    const ambito = b['ambito'] === 'propio' ? 'propio' : b['ambito'] === 'todos' ? 'todos' : null;
    if (!ambito) return validacion('ambito', 'debe ser «propio» o «todos»');
    if (codigo === 'SUPERADMIN') return validacion('rol', 'el superadministrador lo puede todo y no recibe concesiones');
    if (codigo === 'JEFE_DEPTO' && ambito === 'todos' && sensible(permiso)) {
      return validacion('ambito', 'un permiso sensible no entra en el acceso de los jefes a todos los departamentos');
    }
    const departamento = typeof b['departamento'] === 'string' && b['departamento'] ? b['departamento'] : null;
    if (departamento && !DEPARTMENT_NAMES[departamento]) return validacion('departamento', 'no existe o está dado de baja');
    if (this.concesiones.some((c) => c.rol === codigo && c.permiso === permiso && c.departamento === departamento)) {
      return conflicto('el rol ya tiene ese permiso');
    }
    const id = this.nextId();
    this.concesiones.push({ id, rol: codigo, permiso, ambito, departamento });
    return { status: 201, body: { id } };
  }

  private retirarPermiso(codigo: string, id: string, actor: MockAccount, perms: string[]): Result {
    if (!perms.includes('ident.permisos_gestionar')) return prohibido();
    const c = this.concesiones.find((x) => x.id === id && x.rol === codigo);
    if (!c) return noEncontrado('permiso del rol');
    if (RESERVADOS.includes(c.permiso) && !this.isSuperAdmin(actor)) return prohibido(c.permiso);
    this.concesiones = this.concesiones.filter((x) => x !== c);
    return { status: 204 };
  }

  // ---------- Cuentas (gestion.rs y servicio.rs del servidor) ----------

  /** Departamentos en los que el actor es jefe (su «Su dpto.» de la matriz). */
  private jefeDe(actor: MockAccount): (string | null)[] {
    return this.vigentes(actor.id).filter((a) => a.rol === 'JEFE_DEPTO').map((a) => a.departamento);
  }

  /** Si el permiso del actor cubre al usuario: para todos, o un jefe sobre los de su departamento (P-12). */
  private cubre(actor: MockAccount, perms: string[], permiso: string, usuarioId: string | null, departamento: string | null = null): boolean {
    if (!perms.includes(permiso)) return false;
    if (this.isSuperAdmin(actor) || perms.includes('ident.permisos_gestionar')) return true;
    const suyos = this.jefeDe(actor);
    if (!suyos.length) return true;
    const deps = usuarioId ? this.vigentes(usuarioId).map((a) => a.departamento) : [departamento];
    return deps.length > 0 && deps.every((d) => d !== null && suyos.includes(d));
  }

  private crearUsuario(b: Record<string, unknown>, actor: MockAccount, perms: string[]): Result {
    const correo = String(b['correo'] ?? '').trim().toLowerCase();
    const nombre = String(b['nombre_visible'] ?? '').trim();
    const rol = String(b['rol'] ?? '');
    const departamento = typeof b['departamento'] === 'string' && b['departamento'] ? b['departamento'] : null;
    const tipo = b['tipo'];
    const clave = String(b['contrasena_inicial'] ?? '');
    const pideBuzon = typeof b['crear_buzon'] === 'boolean' ? b['crear_buzon'] : null;
    const puedeBuzon = perms.includes('correo.cuentas_gestionar');
    if (!this.cubre(actor, perms, 'ident.usuarios_crear', null, departamento)) return prohibido('ident.usuarios_crear');
    // Con el buzón pedido expresamente, todo se comprueba antes de crear la cuenta (como el servidor).
    if (pideBuzon === true && tipo !== 'interno') return validacion('crear_buzon', 'solo las cuentas de empleado tienen buzón corporativo');
    if (pideBuzon === true && !puedeBuzon) return prohibido('correo.cuentas_gestionar');
    const puedeRol = rol === 'SUPERADMIN' ? this.isSuperAdmin(actor) : !ROLES_DE_ADMINISTRACION.includes(rol) || this.isSuperAdmin(actor) || perms.includes('ident.permisos_gestionar');
    if (!puedeRol) return prohibido('ident.permisos_gestionar');
    if (!esCorreo(correo)) return validacion('login', 'debe ser una dirección de correo');
    if (!nombre || nombre.length > 150) return validacion('nombre_visible', 'es obligatorio y admite hasta 150 caracteres');
    if (tipo !== 'interno' && tipo !== 'cliente' && tipo !== 'comercio') return validacion('tipo', 'debe ser interno, cliente o comercio');
    const politica = politicaClave(clave, correo, 'contrasena_inicial');
    if (politica) return politica;
    if (!this.rolDeAlta(rol) || (departamento && !DEPARTMENT_NAMES[departamento])) {
      return validacion('rol', 'el rol o el departamento no existen o están dados de baja');
    }
    if (this.usuarios.some((u) => u.email.toLowerCase() === correo)) return conflicto('ya existe un usuario con ese correo');
    const id = String(Math.max(0, ...this.usuarios.map((u) => Number(u.id) || 0)) + 1);
    this.usuarios.push({ id, fullName: nombre, email: correo, type: tipo, status: 'activo', superadmin: rol === 'SUPERADMIN', mustChangePassword: true, roles: [] });
    this.asignaciones.set(id, [{ id: this.nextId(), rol, departamento, desde: hoy(), hasta: null }]);
    this.passwords.set(id, clave);
    const conBuzon = tipo === 'interno' && (pideBuzon ?? puedeBuzon);
    if (conBuzon) this.buzones.set(id, correo);
    return { status: 201, body: { id, buzon: conBuzon ? { id: `b${id}`, direccion: correo } : null, aviso_buzon: null } };
  }

  /** POST /correo/buzones/personales (correo.cuentas_gestionar; hoja del cliente, bloque 5). */
  private crearBuzon(id: string, perms: string[]): Result {
    if (!perms.includes('correo.cuentas_gestionar')) return prohibido('correo.cuentas_gestionar');
    const u = this.usuarios.find((x) => x.id === id);
    if (!u || u.type !== 'interno' || u.status === 'baja') {
      return validacion('usuario_id', 'solo las cuentas de empleado que no están de baja tienen buzón corporativo');
    }
    const ya = this.buzones.get(id);
    if (ya) return conflicto(`ya tiene su buzón: ${ya}`);
    const direccion = u.email.toLowerCase();
    this.buzones.set(id, direccion);
    return { status: 201, body: { id: `b${id}`, direccion } };
  }

  private modificarUsuario(id: string, b: Record<string, unknown>, actor: MockAccount, perms: string[]): Result {
    const u = this.usuarios.find((x) => x.id === id);
    if (!u) return noEncontrado('usuario');
    if (!this.cubre(actor, perms, 'ident.usuarios_modificar', id) || (this.esSuper(id) && !this.isSuperAdmin(actor))) return prohibido('ident.usuarios_modificar');
    const correo = typeof b['correo'] === 'string' ? b['correo'].trim().toLowerCase() : null;
    const nombre = typeof b['nombre_visible'] === 'string' ? b['nombre_visible'].trim() : null;
    if (correo === null && nombre === null) return validacion('nombre_visible', 'indica al menos un dato que cambiar');
    if (correo !== null && !esCorreo(correo)) return validacion('login', 'debe ser una dirección de correo');
    if (nombre !== null && (!nombre || nombre.length > 150)) return validacion('nombre_visible', 'es obligatorio y admite hasta 150 caracteres');
    if (correo !== null && this.usuarios.some((x) => x.id !== id && x.email.toLowerCase() === correo)) return conflicto('ya existe un usuario con ese correo');
    if (correo !== null) u.email = correo;
    if (nombre !== null) u.fullName = nombre;
    return { status: 204 };
  }

  private bajaUsuario(id: string, reactivar: boolean, actor: MockAccount, perms: string[]): Result {
    const u = this.usuarios.find((x) => x.id === id);
    if (!u) return noEncontrado('usuario');
    if (!this.cubre(actor, perms, 'ident.usuarios_dar_baja', id) || (this.esSuper(id) && !this.isSuperAdmin(actor))) return prohibido('ident.usuarios_dar_baja');
    if (reactivar) {
      if (u.status !== 'baja') return conflicto('el usuario no está dado de baja');
      u.status = 'activo';
      return { status: 204 };
    }
    if (id === actor.id) return conflicto('no puedes darte de baja a ti mismo');
    if (u.status === 'baja') return conflicto('el usuario ya está dado de baja');
    if (this.esSuper(id) && this.usuarios.filter((x) => x.status !== 'baja' && this.esSuper(x.id)).length <= 1) {
      return conflicto('es el único superadministrador activo');
    }
    u.status = 'baja';
    return { status: 204 };
  }

  private eliminarUsuario(id: string, actor: MockAccount, perms: string[]): Result {
    const u = this.usuarios.find((x) => x.id === id);
    if (!u) return noEncontrado('usuario');
    if (!this.cubre(actor, perms, 'ident.usuarios_eliminar', id) || (this.esSuper(id) && !this.isSuperAdmin(actor))) return prohibido('ident.usuarios_eliminar');
    if (id === actor.id) return conflicto('no puedes eliminarte a ti mismo');
    if (u.status !== 'baja') return conflicto('antes de eliminar al usuario hay que darlo de baja');
    // Las cuentas de partida «figuran en otros registros» (correo, pedidos…): como el servidor, se quedan de baja.
    if (CUENTAS_INICIALES.some((x) => x.id === id)) return conflicto('el usuario figura en otros registros que hay que conservar; se queda de baja');
    this.usuarios = this.usuarios.filter((x) => x !== u);
    this.asignaciones.delete(id);
    this.passwords.delete(id);
    // Su buzón vacío no la retiene (hoja del cliente, bloque 5).
    this.buzones.delete(id);
    return { status: 204 };
  }

  private restablecer(id: string, b: Record<string, unknown>, actor: MockAccount, perms: string[]): Result {
    const u = this.usuarios.find((x) => x.id === id);
    if (!u) return noEncontrado('usuario');
    if (!perms.includes('ident.contrasenas_restablecer') || (this.esSuper(id) && !this.isSuperAdmin(actor))) return prohibido('ident.contrasenas_restablecer');
    const clave = String(b['contrasena_nueva'] ?? '');
    const politica = politicaClave(clave, u.email, 'contrasena_nueva');
    if (politica) return politica;
    this.passwords.set(id, clave);
    u.mustChangePassword = true;
    return { status: 204 };
  }

  private esSuper(usuarioId: string): boolean {
    return this.vigentes(usuarioId).some((a) => a.rol === 'SUPERADMIN');
  }

  // ---------- Asignaciones ----------

  /** Permiso que le falta al actor para asignar o retirar ese rol (P-12); null si puede. */
  private faltaParaAsignar(actor: MockAccount, perms: string[], rol: string, departamento: string | null): string | null {
    if (!perms.includes('ident.roles_asignar')) return 'ident.roles_asignar';
    if (rol === 'SUPERADMIN') return this.isSuperAdmin(actor) ? null : 'ident.permisos_gestionar';
    if (this.isSuperAdmin(actor) || perms.includes('ident.permisos_gestionar')) return null;
    if (ROLES_DE_ADMINISTRACION.includes(rol)) return 'ident.permisos_gestionar';
    const suyos = this.vigentes(actor.id).filter((a) => a.rol === 'JEFE_DEPTO').map((a) => a.departamento);
    return departamento && suyos.includes(departamento) ? null : 'ident.roles_asignar';
  }

  private asignar(usuarioId: string, b: Record<string, unknown>, actor: MockAccount, perms: string[]): Result {
    const usuario = this.usuarios.find((u) => u.id === usuarioId);
    if (!usuario) return noEncontrado('usuario');
    const rol = String(b['rol'] ?? '');
    const departamento = typeof b['departamento'] === 'string' && b['departamento'] ? b['departamento'] : null;
    const hasta = typeof b['hasta'] === 'string' && b['hasta'] ? b['hasta'] : null;
    const falta = this.faltaParaAsignar(actor, perms, rol, departamento);
    if (falta) return prohibido(falta);
    if (usuario.status === 'baja') return conflicto('el usuario está dado de baja');
    if (hasta && (!/^\d{4}-\d{2}-\d{2}$/.test(hasta) || hasta < hoy())) return validacion('hasta', 'no puede ser anterior a hoy');
    if (!this.rolDeAlta(rol) || (departamento && !DEPARTMENT_NAMES[departamento])) {
      return validacion('rol', 'el rol o el departamento no existen o están dados de baja');
    }
    const lista = this.asignaciones.get(usuarioId) ?? [];
    if (this.vigentes(usuarioId).some((a) => a.rol === rol && a.departamento === departamento)) {
      return conflicto('el usuario ya tiene ese rol en ese departamento');
    }
    const id = this.nextId();
    lista.push({ id, rol, departamento, desde: hoy(), hasta });
    this.asignaciones.set(usuarioId, lista);
    return { status: 201, body: { id } };
  }

  private retirarRol(usuarioId: string, id: string, actor: MockAccount, perms: string[]): Result {
    const lista = this.asignaciones.get(usuarioId) ?? [];
    const a = lista.find((x) => x.id === id);
    if (!a) return noEncontrado('rol del usuario');
    const falta = this.faltaParaAsignar(actor, perms, a.rol, a.departamento);
    if (falta) return prohibido(falta);
    if (a.rol === 'SUPERADMIN' && usuarioId === actor.id) return conflicto('no puedes retirarte el rol de superadministrador');
    this.asignaciones.set(usuarioId, lista.filter((x) => x !== a));
    return { status: 204 };
  }

  // ---------- Ayudas ----------

  private vigentes(usuarioId: string): Asignacion[] {
    const h = hoy();
    return (this.asignaciones.get(usuarioId) ?? []).filter((a) => !a.hasta || a.hasta >= h);
  }

  private rol(codigo: string): Rol | undefined {
    return this.roles.find((r) => r.codigo === codigo);
  }

  private rolDeAlta(codigo: string): boolean {
    return this.rol(codigo)?.estado === 'alta';
  }

  private nextId(): string {
    return String(++this.seq);
  }
}

function esCorreo(c: string): boolean {
  const [u, d, ...resto] = c.split('@');
  return c.length <= 254 && !!u && !!d && !resto.length && d.includes('.') && !d.startsWith('.') && !d.endsWith('.') && !/\s/.test(c);
}

/** Política de contraseñas del servidor (ADR-0009): de 10 a 128 caracteres, sin espacios en los extremos y distinta del correo. */
function politicaClave(clave: string, correo: string, campo: string): Result | null {
  if (clave.length < 10) return validacion(campo, 'la contraseña debe tener al menos 10 caracteres');
  if (clave.length > 128) return validacion(campo, 'la contraseña admite hasta 128 caracteres');
  if (clave !== clave.trim()) return validacion(campo, 'no puede empezar ni acabar en espacio');
  if (clave.toLowerCase() === correo.toLowerCase()) return validacion(campo, 'la contraseña no puede ser el correo');
  return null;
}

function sensible(permiso: string): boolean {
  return CATALOGO_PERMISOS.find((p) => p.codigo === permiso)?.sensible ?? false;
}

function hoy(): string {
  return new Date().toISOString().slice(0, 10);
}

function ok(body: unknown): Result {
  return { status: 200, body };
}

function pagina<T>(datos: T[]) {
  return { datos, pagina: 1, tam: 200, total: datos.length };
}

function error(status: number, title: string, codigo: string, detail = title, campo?: string): Result {
  return { status, body: { type: 'about:blank', title, status, detail, codigo, ...(campo ? { campo } : {}) } };
}

/** Como el servidor: «no tienes permiso para esta operación (permiso que falta)». */
const prohibido = (permiso = '') =>
  error(403, 'No tienes permiso para esta acción', 'prohibido', `no tienes permiso para esta operación${permiso ? ` (${permiso})` : ''}`);
const noEncontrado = (que: string) => error(404, `No existe: ${que}`, 'no_encontrado');
const conflicto = (detail: string) => error(409, 'La operación entra en conflicto con el estado actual', 'conflicto', detail);
const validacion = (campo: string, detail: string) => error(422, 'Revisa los datos del formulario', 'validacion', detail, campo);
