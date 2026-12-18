/** Modelos del frontend para la sesión. Se construyen a partir de ident.models.ts (contrato real). */

export interface RoleAssignment {
  /** Código del rol (ident_rol.codigo), p. ej. 'JEFE_DEPTO'. */
  role: string;
  /** Departamento en el que tiene el rol, si aplica (p. ej. 'ALM'). */
  department: string | null;
}

export interface User {
  id: string;
  fullName: string;
  email: string;
  /** Códigos de rol, p. ej. ['JEFE_DEPTO', 'ALMACEN']. */
  roles: string[];
  roleAssignments: RoleAssignment[];
  /** Departamento del primer rol que lo tenga. */
  department: string | null;
  isSuperAdmin: boolean;
  /** Si es true, el servidor solo deja cambiar la contraseña o cerrar la sesión (409 en lo demás). */
  mustChangePassword: boolean;
  /**
   * Permisos con el formato del catálogo aprobado (`modulo.dato_accion`, p. ej. 'ident.usuarios_ver').
   * PROVISIONAL: se deducen de la matriz de permisos hasta que el backend los envíe.
   */
  permissions: string[];
}

export interface LoginRequest {
  email: string;
  password: string;
  /** «Mantener la sesión iniciada» (RF-152). Sin marcar, al cerrar la app hay que volver a entrar. */
  keep?: boolean;
}

/** Nombres legibles de los roles de sistema (backend: migración ident_datos_iniciales). */
export const ROLE_NAMES: Record<string, string> = {
  SUPERADMIN: 'Superadministrador',
  ADMIN: 'Administrador',
  ADMINISTRATIVO: 'Administrativo',
  LOGISTICA: 'Empleado de logística',
  ALMACEN: 'Empleado de almacén',
  REPARTIDOR: 'Repartidor',
  CLIENTE: 'Cliente registrado',
  COMERCIO: 'Comercio colaborador',
  COMPRAS: 'Empleado de compras',
  VENTAS: 'Empleado de ventas',
  CONTABILIDAD: 'Empleado de contabilidad',
  JEFE_DEPTO: 'Jefe de departamento',
};

/** Nombres de los departamentos (backend: ident_departamento). */
export const DEPARTMENT_NAMES: Record<string, string> = {
  ADM: 'Administración',
  COMP: 'Compras',
  VENT: 'Ventas',
  CONT: 'Contabilidad',
  LOG: 'Logística',
  ALM: 'Almacén',
};

export function roleLabel(a: RoleAssignment): string {
  const name = ROLE_NAMES[a.role] ?? a.role;
  return a.department ? `${name} · ${DEPARTMENT_NAMES[a.department] ?? a.department}` : name;
}
