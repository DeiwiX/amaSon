import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../api/api-config';
import { User } from './auth.models';

/**
 * Catálogo de opciones del ERP. Cada una exige un permiso del modelo de datos
 * (permiso.codigo = recurso.accion). El menú y el panel solo muestran las que el
 * usuario tiene, así que a más rol, más opciones. El backend vuelve a comprobarlo.
 */
export interface AppModule {
  id: string;
  title: string;
  icon: string;
  permission: string;
  group: 'operaciones' | 'gestion' | 'administracion';
  /** Ruta propia; si no la tiene, abre su tarjeta en el panel. */
  route?: string;
}

export const APP_MODULES: AppModule[] = [
  { id: 'envios', title: 'Envíos', icon: 'truck', permission: 'envio.consultar', group: 'operaciones' },
  { id: 'paquetes', title: 'Paquetes', icon: 'box', permission: 'paquete.consultar', group: 'operaciones' },
  { id: 'rutas', title: 'Rutas', icon: 'route', permission: 'ruta.consultar', group: 'operaciones' },
  { id: 'flota', title: 'Flota', icon: 'van', permission: 'vehiculo.consultar', group: 'operaciones' },
  { id: 'stock', title: 'Almacén', icon: 'stock', permission: 'stock.consultar', group: 'operaciones' },
  { id: 'pedidos', title: 'Pedidos', icon: 'cart', permission: 'pedido.consultar', group: 'gestion' },
  { id: 'compras', title: 'Compras', icon: 'bag', permission: 'compra.consultar', group: 'gestion' },
  { id: 'facturas', title: 'Facturación', icon: 'invoice', permission: 'factura.consultar', group: 'gestion' },
  { id: 'clientes', title: 'Clientes', icon: 'people', permission: 'cliente.consultar', group: 'gestion' },
  { id: 'proveedores', title: 'Proveedores', icon: 'factory', permission: 'proveedor.consultar', group: 'gestion' },
  { id: 'informes', title: 'Informes', icon: 'chart', permission: 'informe.consultar', group: 'gestion' },
  { id: 'empleados', title: 'Plantilla', icon: 'badge', permission: 'empleado.consultar', group: 'administracion' },
  { id: 'usuarios', title: 'Usuarios y roles', icon: 'shield', permission: 'usuario.consultar', group: 'administracion', route: '/panel/usuarios' },
  { id: 'auditoria', title: 'Auditoría', icon: 'eye', permission: 'auditoria.consultar', group: 'administracion' },
  { id: 'configuracion', title: 'Configuración', icon: 'gear', permission: 'parametro.modificar', group: 'administracion' },
];

export const GROUP_TITLES: Record<AppModule['group'], string> = {
  operaciones: 'OPERACIONES',
  gestion: 'GESTIÓN',
  administracion: 'ADMINISTRACIÓN',
};

export function visibleModules(user: User | null): AppModule[] {
  const perms = new Set(user?.permissions ?? []);
  return APP_MODULES.filter((m) => perms.has(m.permission));
}

/** Respuesta de GET /me/dashboard. [VALIDAR] con backend: no está aún en el contrato original. */
export interface DashboardModule {
  id: string;
  title: string;
  icon: string;
  permission: string;
  route: string | null;
  value: number;
  hint: string;
}
export interface Dashboard {
  user: User;
  modules: DashboardModule[];
}

/** Fila de GET /admin/users (exige usuario.consultar). [VALIDAR] */
export interface AdminUser {
  id: string;
  email: string;
  type: 'interno' | 'cliente' | 'comercio';
  status: 'activo' | 'bloqueado' | 'baja';
  lastAccess: string | null;
  employeeCode: string | null;
  fullName: string;
  position: string | null;
  department: string | null;
  roles: string[];
  level: number;
}

/** Fila de GET /admin/roles (exige usuario.consultar). [VALIDAR] */
export interface AdminRole {
  code: string;
  name: string;
  level: number;
  description: string | null;
  permissions: string[];
}

@Injectable({ providedIn: 'root' })
export class DashboardApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  dashboard(): Observable<Dashboard> {
    return this.http.get<Dashboard>(apiUrl(this.config, '/me/dashboard'));
  }
  users(): Observable<AdminUser[]> {
    return this.http.get<AdminUser[]>(apiUrl(this.config, '/admin/users'));
  }
  roles(): Observable<AdminRole[]> {
    return this.http.get<AdminRole[]>(apiUrl(this.config, '/admin/roles'));
  }
}
