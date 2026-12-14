import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { API_CONFIG, apiUrl } from '../api/api-config';
import { User } from './auth.models';
import { Pagina, PermisoDeRol, RolCatalogo, UsuarioListado } from './ident.models';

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
  /** Código del módulo del backend que la sirve (GET /api/v1/modulos). */
  backendModule: string;
  group: 'operaciones' | 'gestion' | 'administracion';
  /** Ruta propia; si no la tiene, abre su tarjeta en el panel. */
  route?: string;
}

export const APP_MODULES: AppModule[] = [
  { id: 'envios', title: 'Envíos', icon: 'truck', permission: 'envios.envios_ver', alsoWith: ['envios.mis_envios_ver'], backendModule: 'envios', group: 'operaciones' },
  { id: 'rutas', title: 'Rutas', icon: 'route', permission: 'reparto.rutas_ver', alsoWith: ['reparto.mis_rutas_ver'], backendModule: 'reparto', group: 'operaciones' },
  { id: 'escaneo', title: 'Escanear bultos', icon: 'box', permission: 'reparto.mis_entregas_registrar', backendModule: 'reparto', group: 'operaciones', route: '/reparto/escanear' },
  { id: 'flota', title: 'Flota', icon: 'van', permission: 'flota.vehiculos_ver', alsoWith: ['flota.mi_vehiculo_ver'], backendModule: 'flota', group: 'operaciones' },
  { id: 'stock', title: 'Almacén', icon: 'stock', permission: 'almacen.existencias_ver', backendModule: 'almacen', group: 'operaciones' },
  { id: 'pedidos', title: 'Pedidos', icon: 'cart', permission: 'pedidos.pedidos_ver', alsoWith: ['pedidos.mis_pedidos_ver'], backendModule: 'pedidos', group: 'gestion', route: '/pedidos' },
  { id: 'compras', title: 'Compras', icon: 'bag', permission: 'compras.pedidos_ver', backendModule: 'compras', group: 'gestion' },
  { id: 'facturas', title: 'Facturación', icon: 'invoice', permission: 'facturacion.facturas_ver', alsoWith: ['facturacion.mis_facturas_ver'], backendModule: 'facturacion', group: 'gestion' },
  { id: 'clientes', title: 'Clientes', icon: 'people', permission: 'terceros.clientes_ver', backendModule: 'terceros', group: 'gestion' },
  { id: 'proveedores', title: 'Proveedores', icon: 'factory', permission: 'terceros.proveedores_ver', backendModule: 'terceros', group: 'gestion' },
  { id: 'empleados', title: 'Plantilla', icon: 'badge', permission: 'rrhh.empleados_ver', backendModule: 'rrhh', group: 'administracion' },
  { id: 'usuarios', title: 'Usuarios y roles', icon: 'shield', permission: 'ident.usuarios_ver', backendModule: 'ident', group: 'administracion', route: '/panel/usuarios' },
  { id: 'auditoria', title: 'Auditoría', icon: 'eye', permission: 'ident.auditoria_ver', backendModule: 'ident', group: 'administracion' },
  { id: 'configuracion', title: 'Configuración', icon: 'gear', permission: 'ident.parametros_gestionar', backendModule: 'ident', group: 'administracion' },
];

export const GROUP_TITLES: Record<AppModule['group'], string> = {
  operaciones: 'OPERACIONES',
  gestion: 'GESTIÓN',
  administracion: 'ADMINISTRACIÓN',
};

/** Opciones a las que el usuario tiene permiso, aunque su módulo aún no esté en el servidor. */
export function permittedModules(user: User | null): AppModule[] {
  const perms = new Set(user?.permissions ?? []);
  return APP_MODULES.filter((m) => perms.has(m.permission) || (m.alsoWith ?? []).some((p) => perms.has(p)));
}

/**
 * Opciones que se enseñan: con permiso y con su módulo activo en el servidor (GET /modulos).
 * Si no se sabe qué módulos hay (`active` null), no se oculta ninguna por eso.
 */
export function visibleModules(user: User | null, active: readonly string[] | null = null): AppModule[] {
  return permittedModules(user).filter((m) => active === null || active.includes(m.backendModule));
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
  roles: { role: string; department: string | null; until: string | null }[];
}

export interface AdminRole {
  code: string;
  name: string;
  description: string | null;
  system: boolean;
  active: boolean;
}

/** Acceso a las rutas de administración del módulo `ident` del backend real. */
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
          roles: u.roles.map((r) => ({ role: r.rol, department: r.departamento ?? null, until: r.hasta ?? null })),
        })),
      })),
    );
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
}
