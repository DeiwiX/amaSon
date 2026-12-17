import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { API_CONFIG, apiUrl } from '../api/api-config';
import { texto } from '../contenidos/contenidos';
import { User } from './auth.models';
import {
  DepartamentoCatalogo,
  Pagina,
  PeticionAsignarRol,
  PeticionConcederPermiso,
  PeticionModificarRol,
  PeticionModificarUsuario,
  PeticionNuevoUsuario,
  PeticionNuevoRol,
  PermisoCatalogo,
  PermisoDeRol,
  RespuestaCreado,
  RolCatalogo,
  UsuarioListado,
} from './ident.models';

/**
 * Catálogo de opciones del ERP. Cada una exige un permiso del catálogo aprobado
 * (docs/requisitos/permisos/matriz-permisos.csv) y pertenece a un módulo del backend.
 * El menú y el panel solo muestran las que el usuario tiene; el backend vuelve a comprobarlo.
 */
export interface AppModule {
  id: string;
  title: string;
  icon: string;
  /** Permiso que da acceso, `modulo.dato_accion`. */
  permission: string;
  /** Permisos «de lo suyo» que también dan acceso (p. ej. el repartidor ve sus rutas). */
  alsoWith?: string[];
  /**
   * Si el usuario tiene alguno de estos permisos, la opción no se enseña: es la versión «de lo suyo»
   * de otra que ya ve completa (p. ej. «Mis documentos» frente a «Documentos»). Solo afecta a menú y panel.
   */
  hiddenWith?: string[];
  /**
   * [PROVISIONAL] La pantalla solo funciona con el módulo simulado (desarrollo y demo): con el servidor
   * real pediría rutas que no tiene. No se enseña hasta que se adapte al servidor.
   */
  soloSimulado?: boolean;
  /** Código del módulo del backend que la sirve (GET /api/v1/modulos). */
  backendModule: string;
  group: 'operaciones' | 'gestion' | 'administracion';
  /** Pantalla de la opción. Sin ella, la opción no se enseña: no hay tarjetas que no lleven a nada (RNF-01). */
  route?: string;
  /**
   * Cómo se llama y adónde lleva para quien solo tiene el permiso «de lo suyo» (`alsoWith`), p. ej. el
   * cliente ve «Mis pedidos». Sin `route`, para él la opción no se enseña.
   */
  suyo?: { title: string; route?: string };
}

export const APP_MODULES: AppModule[] = [
  { id: 'ordenes-envio', title: 'Envíos', icon: 'truck', permission: 'envios.ordenes_ver', backendModule: 'envios', group: 'operaciones', route: '/logistica/ordenes' },
  { id: 'claves-api', title: 'Claves de la API', icon: 'shield', permission: 'envios.credenciales_api_gestionar', backendModule: 'envios', group: 'operaciones', route: '/logistica/claves-api' },
  // «Rutas» (reparto.rutas_ver) no sale hasta que tenga pantalla (PR 7 del plan de reparto, ADR-0023):
  // sin ella llevaba a «Mi panel». Los repartidores tienen «Mi reparto».
  // [PROVISIONAL · PR 8 del plan de reparto] El escaneo usa /reparto/mi-ruta y /reparto/lecturas, que el servidor aún no tiene.
  { id: 'escaneo', title: 'Escanear bultos', icon: 'box', permission: 'reparto.mis_entregas_registrar', soloSimulado: true, backendModule: 'reparto', group: 'operaciones', route: '/reparto/escanear' },
  { id: 'flota', title: 'Flota', icon: 'van', permission: 'flota.vehiculos_ver', backendModule: 'flota', group: 'operaciones', route: '/flota' },
  { id: 'puntos', title: 'Puntos de recogida', icon: 'pin', permission: 'puntos.puntos_ver', backendModule: 'puntos', group: 'operaciones', route: '/puntos' },
  { id: 'stock', title: 'Almacén', icon: 'stock', permission: 'almacen.existencias_ver', backendModule: 'almacen', group: 'operaciones', route: '/almacen' },
  { id: 'articulos', title: 'Artículos', icon: 'box', permission: 'catalogo.articulos_ver', backendModule: 'catalogo', group: 'gestion', route: '/catalogo/articulos' },
  { id: 'pedidos', title: 'Pedidos', icon: 'cart', permission: 'pedidos.pedidos_ver', alsoWith: ['pedidos.mis_pedidos_ver'], backendModule: 'pedidos', group: 'gestion', route: '/pedidos',
    suyo: { title: 'Mis pedidos', route: '/pedidos' } },
  { id: 'impuestos', title: 'Impuestos', icon: 'invoice', permission: 'catalogo.impuestos_gestionar', backendModule: 'catalogo', group: 'gestion', route: '/catalogo/impuestos' },
  { id: 'mis-envios', title: 'Mis envíos', icon: 'truck', permission: 'envios.mis_envios_contratar', backendModule: 'envios', group: 'gestion', route: '/mis-envios' },
  { id: 'marketplace', title: 'Marketplace', icon: 'bag', permission: 'marketplace.comprar', backendModule: 'marketplace', group: 'gestion', route: '/marketplace' },
  { id: 'mis-productos', title: 'Mis productos', icon: 'box', permission: 'marketplace.mis_productos_proponer', backendModule: 'marketplace', group: 'gestion', route: '/mis-productos' },
  { id: 'productos-clientes', title: 'Productos de clientes', icon: 'box', permission: 'marketplace.productos_publicar', backendModule: 'marketplace', group: 'gestion', route: '/marketplace/productos' },
  { id: 'compras', title: 'Compras', icon: 'bag', permission: 'compras.pedidos_ver', backendModule: 'compras', group: 'gestion', route: '/compras' },
  { id: 'facturas', title: 'Facturación', icon: 'invoice', permission: 'facturacion.facturas_ver', alsoWith: ['facturacion.mis_facturas_ver'], backendModule: 'facturacion', group: 'gestion', route: '/facturacion' },
  { id: 'documentos', title: 'Documentos', icon: 'archive', permission: 'docs.documentos_ver', backendModule: 'docs', group: 'gestion', route: '/documentos' },
  { id: 'mis-documentos', title: 'Mis documentos', icon: 'archive', permission: 'docs.mi_zona_usar', hiddenWith: ['docs.documentos_ver'], backendModule: 'docs', group: 'gestion', route: '/mis-documentos' },
  { id: 'clientes', title: 'Clientes', icon: 'people', permission: 'terceros.clientes_ver', backendModule: 'terceros', group: 'gestion', route: '/clientes' },
  { id: 'proveedores', title: 'Proveedores', icon: 'factory', permission: 'terceros.proveedores_ver', backendModule: 'terceros', group: 'gestion', route: '/proveedores' },
  { id: 'solicitudes', title: 'Solicitudes', icon: 'inbox', permission: 'terceros.solicitudes_ver', backendModule: 'terceros', group: 'gestion', route: '/solicitudes' },
  { id: 'empleados', title: 'Plantilla', icon: 'badge', permission: 'rrhh.empleados_ver', alsoWith: ['rrhh.horarios_ver', 'rrhh.ausencias_ver'], backendModule: 'rrhh', group: 'administracion', route: '/plantilla' },
  { id: 'usuarios', title: 'Usuarios y roles', icon: 'shield', permission: 'ident.usuarios_ver', backendModule: 'ident', group: 'administracion', route: '/panel/usuarios' },
  { id: 'auditoria', title: 'Auditoría', icon: 'eye', permission: 'ident.auditoria_ver', backendModule: 'ident', group: 'administracion', route: '/auditoria' },
  { id: 'configuracion', title: 'Configuración', icon: 'gear', permission: 'ident.parametros_gestionar', backendModule: 'ident', group: 'administracion', route: '/configuracion' },
];

export const GROUP_TITLES: Record<AppModule['group'], string> = {
  operaciones: 'OPERACIONES',
  gestion: 'GESTIÓN',
  administracion: 'ADMINISTRACIÓN',
};

/** Opciones a las que el usuario tiene permiso, aunque su módulo aún no esté en el servidor. */
export function permittedModules(user: User | null): AppModule[] {
  const perms = new Set(user?.permissions ?? []);
  return APP_MODULES.filter(
    (m) =>
      (perms.has(m.permission) || (m.alsoWith ?? []).some((p) => perms.has(p))) && !(m.hiddenWith ?? []).some((p) => perms.has(p)),
  );
}

/**
 * Opciones que existen en este servidor: su módulo está activo (GET /modulos) y, si la pantalla solo
 * funciona con el simulado, ese módulo es el simulado. Si no se sabe qué módulos hay (`active` null),
 * no se oculta ninguna por estar inactiva.
 */
export function availableModules(active: readonly string[] | null = null, simulated: readonly string[] = []): AppModule[] {
  return APP_MODULES.filter(
    (m) => (active === null || active.includes(m.backendModule)) && (!m.soloSimulado || simulated.includes(m.backendModule)),
  );
}

/**
 * Opciones que se enseñan: con permiso y disponibles en este servidor ({@link availableModules}).
 * Las que aún no tienen pantalla tampoco se enseñan, y quien solo ve «lo suyo» recibe su nombre y
 * su ruta (`suyo`).
 */
export function visibleModules(user: User | null, active: readonly string[] | null = null, simulated: readonly string[] = []): AppModule[] {
  const perms = new Set(user?.permissions ?? []);
  const available = new Set(availableModules(active, simulated));
  return permittedModules(user)
    .filter((m) => available.has(m))
    .map((m) => {
      // Solo «lo suyo»: su nombre y su pantalla (el envío del cliente se ve en «Mis pedidos», RF-144).
      const soloLoSuyo = !perms.has(m.permission);
      const route = soloLoSuyo ? m.suyo?.route : m.route;
      const title = soloLoSuyo && m.suyo ? texto(`modulos.${m.id}_suyo`, m.suyo.title) : texto(`modulos.${m.id}`, m.title);
      return { ...m, title, route };
    })
    .filter((m) => !!m.route);
}

/** Usuario del listado, ya traducido para la pantalla. */
export interface AdminUser {
  id: string;
  email: string;
  fullName: string;
  type: string;
  status: string;
  lastAccess: string | null;
  /** Roles con su departamento, p. ej. 'Jefe de departamento · Almacén'. */
  roles: { id: string; role: string; department: string | null; since: string; until: string | null }[];
}

export interface AdminRole {
  code: string;
  name: string;
  description: string | null;
  system: boolean;
  active: boolean;
}

/** Permiso concedido a un rol, ya traducido. */
export interface RoleGrant {
  /** Identificador de la concesión: es el que se usa para retirarla. */
  id: string;
  permission: string;
  sensitive: boolean;
  /** `todos`: datos de cualquier departamento. `propio`: solo los de su departamento. */
  scope: 'propio' | 'todos';
  department: string | null;
}

export interface CatalogPermission {
  code: string;
  module: string;
  description: string | null;
  sensitive: boolean;
}

export interface Department {
  code: string;
  name: string;
  active: boolean;
}

/**
 * Acceso a las rutas de administración del módulo `ident` del backend real (RF-14, §8.1).
 * Las reglas (quién asigna qué rol, permisos reservados, sensibles…) las aplica el servidor;
 * la pantalla solo enseña lo que el usuario puede intentar y muestra el error si el servidor dice que no.
 */
@Injectable({ providedIn: 'root' })
export class IdentApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  /** GET /ident/usuarios (permiso ident.usuarios_ver). Hasta 200 por página (ADR-0010). */
  users(query: { page?: number; size?: number; search?: string } = {}): Observable<Pagina<AdminUser>> {
    let params = new HttpParams().set('pagina', query.page ?? 1).set('tam', query.size ?? 200);
    if (query.search?.trim()) params = params.set('buscar', query.search.trim());
    return this.http.get<Pagina<UsuarioListado>>(apiUrl(this.config, '/ident/usuarios'), { params }).pipe(
      map((p) => ({
        ...p,
        datos: p.datos.map((u) => ({
          id: u.id,
          email: u.correo,
          fullName: u.nombre_visible,
          type: u.tipo,
          status: u.estado,
          lastAccess: u.ultimo_acceso ?? null,
          roles: u.roles.map((r) => ({ id: r.id, role: r.rol, department: r.departamento ?? null, since: r.desde, until: r.hasta ?? null })),
        })),
      })),
    );
  }

  /** POST /ident/usuarios (permiso ident.usuarios_crear). Un jefe, solo en su departamento y con roles de empleado (P-12). */
  createUser(body: PeticionNuevoUsuario): Observable<RespuestaCreado> {
    return this.http.post<RespuestaCreado>(apiUrl(this.config, '/ident/usuarios'), body);
  }

  /** PATCH /ident/usuarios/{id} (permiso ident.usuarios_modificar): correo o nombre. */
  updateUser(id: string, body: PeticionModificarUsuario): Observable<void> {
    return this.http.patch<void>(apiUrl(this.config, `/ident/usuarios/${encodeURIComponent(id)}`), body);
  }

  /** DELETE /ident/usuarios/{id} (permiso ident.usuarios_dar_baja): baja y cierre de sus sesiones. */
  deactivateUser(id: string): Observable<void> {
    return this.http.delete<void>(apiUrl(this.config, `/ident/usuarios/${encodeURIComponent(id)}`));
  }

  /** POST /ident/usuarios/{id}/reactivar (permiso ident.usuarios_dar_baja). */
  reactivateUser(id: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, `/ident/usuarios/${encodeURIComponent(id)}/reactivar`), null);
  }

  /** POST /ident/usuarios/{id}/eliminar (permiso ident.usuarios_eliminar). Solo cuentas ya de baja (P-08). */
  deleteUser(id: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, `/ident/usuarios/${encodeURIComponent(id)}/eliminar`), null);
  }

  /** POST /ident/usuarios/{id}/restablecer-contrasena (permiso ident.contrasenas_restablecer, PI-69). */
  resetPassword(id: string, contrasenaNueva: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, `/ident/usuarios/${encodeURIComponent(id)}/restablecer-contrasena`), {
      contrasena_nueva: contrasenaNueva,
    });
  }

  /** GET /ident/roles (permiso ident.permisos_ver). */
  roles(): Observable<AdminRole[]> {
    const params = new HttpParams().set('pagina', 1).set('tam', 200);
    return this.http.get<Pagina<RolCatalogo>>(apiUrl(this.config, '/ident/roles'), { params }).pipe(
      map((p) =>
        p.datos.map((r) => ({
          code: r.codigo,
          name: r.nombre,
          description: r.descripcion ?? null,
          system: r.es_sistema,
          active: r.estado === 'alta',
        })),
      ),
    );
  }

  /** GET /ident/roles/{codigo}/permisos (permiso ident.permisos_ver). */
  rolePermissions(code: string): Observable<PermisoDeRol[]> {
    const params = new HttpParams().set('pagina', 1).set('tam', 200);
    return this.http
      .get<Pagina<PermisoDeRol>>(apiUrl(this.config, `/ident/roles/${encodeURIComponent(code)}/permisos`), { params })
      .pipe(map((p) => p.datos));
  }

  /** Lo mismo, traducido para la pantalla. */
  roleGrants(code: string): Observable<RoleGrant[]> {
    return this.rolePermissions(code).pipe(
      map((list) =>
        list.map((g) => ({ id: g.id, permission: g.permiso, sensitive: g.sensible, scope: g.ambito, department: g.departamento ?? null })),
      ),
    );
  }

  /** GET /ident/permisos (permiso ident.permisos_ver): catálogo que declaran los módulos. */
  permissionCatalog(): Observable<CatalogPermission[]> {
    const params = new HttpParams().set('pagina', 1).set('tam', 200);
    return this.http.get<Pagina<PermisoCatalogo>>(apiUrl(this.config, '/ident/permisos'), { params }).pipe(
      map((p) => p.datos.map((x) => ({ code: x.codigo, module: x.modulo, description: x.descripcion ?? null, sensitive: x.sensible }))),
    );
  }

  /** GET /ident/departamentos (permiso ident.permisos_ver). */
  departments(): Observable<Department[]> {
    const params = new HttpParams().set('pagina', 1).set('tam', 200);
    return this.http.get<Pagina<DepartamentoCatalogo>>(apiUrl(this.config, '/ident/departamentos'), { params }).pipe(
      map((p) => p.datos.map((d) => ({ code: d.codigo, name: d.nombre, active: d.estado === 'alta' }))),
    );
  }

  /** POST /ident/usuarios/{id}/roles (permiso ident.roles_asignar). */
  assignRole(userId: string, body: PeticionAsignarRol): Observable<RespuestaCreado> {
    return this.http.post<RespuestaCreado>(apiUrl(this.config, `/ident/usuarios/${encodeURIComponent(userId)}/roles`), body);
  }

  /** DELETE /ident/usuarios/{id}/roles/{asignacion_id} (permiso ident.roles_asignar). Efecto inmediato. */
  removeRole(userId: string, assignmentId: string): Observable<void> {
    return this.http.delete<void>(
      apiUrl(this.config, `/ident/usuarios/${encodeURIComponent(userId)}/roles/${encodeURIComponent(assignmentId)}`),
    );
  }

  /** POST /ident/roles (permiso ident.roles_gestionar). El rol nace sin permisos. */
  createRole(body: PeticionNuevoRol): Observable<RespuestaCreado> {
    return this.http.post<RespuestaCreado>(apiUrl(this.config, '/ident/roles'), body);
  }

  /** PATCH /ident/roles/{codigo} (permiso ident.roles_gestionar). Los de sistema no se modifican. */
  updateRole(code: string, body: PeticionModificarRol): Observable<void> {
    return this.http.patch<void>(apiUrl(this.config, `/ident/roles/${encodeURIComponent(code)}`), body);
  }

  /** DELETE /ident/roles/{codigo}: baja del rol, que se conserva y se puede reactivar. */
  deactivateRole(code: string): Observable<void> {
    return this.http.delete<void>(apiUrl(this.config, `/ident/roles/${encodeURIComponent(code)}`));
  }

  /** POST /ident/roles/{codigo}/reactivar. */
  reactivateRole(code: string): Observable<void> {
    return this.http.post<void>(apiUrl(this.config, `/ident/roles/${encodeURIComponent(code)}/reactivar`), null);
  }

  /** POST /ident/roles/{codigo}/permisos (permiso ident.permisos_gestionar). Efecto inmediato (P-21). */
  grantPermission(code: string, body: PeticionConcederPermiso): Observable<RespuestaCreado> {
    return this.http.post<RespuestaCreado>(apiUrl(this.config, `/ident/roles/${encodeURIComponent(code)}/permisos`), body);
  }

  /** DELETE /ident/roles/{codigo}/permisos/{concesion_id} (permiso ident.permisos_gestionar). */
  revokePermission(code: string, grantId: string): Observable<void> {
    return this.http.delete<void>(
      apiUrl(this.config, `/ident/roles/${encodeURIComponent(code)}/permisos/${encodeURIComponent(grantId)}`),
    );
  }
}
