/** Tipos del contrato docs/api/openapi.yaml · etiqueta "auth". */

export type AccountType = 'employee' | 'customer';

export interface User {
  id: string;
  fullName: string;
  email: string;
  accountType: AccountType;
  department: string | null;
  /** Códigos de rol del modelo de datos (rol.codigo), p. ej. 'JEFE_DEPTO'. */
  roles: string[];
  /** Nombres legibles de los roles, con su departamento si aplica. [VALIDAR] */
  roleNames?: string[];
  /** Nivel jerárquico más alto de sus roles (0-100). A más nivel, más opciones. [PROPUESTA, VALIDAR] */
  level?: number;
  /** Puesto del empleado, o «Cliente» / «Punto de recogida». */
  position?: string | null;
  /** Permisos efectivos con el formato del modelo de datos (permiso.codigo = recurso.accion), p. ej. 'correo.crear'. */
  permissions: string[];
}

export interface LoginRequest {
  email: string;
  password: string;
  accountType: AccountType;
  rememberMe?: boolean;
  /** ID del paquete introducido en la primera pantalla. [VALIDAR] con backend. */
  packageId?: string;
}

export interface AuthSession {
  accessToken: string;
  tokenType: 'Bearer';
  /** Segundos de vida del token de acceso. */
  expiresIn: number;
  user: User;
}

export interface AccessRequest {
  fullName: string;
  email: string;
  department: string;
  password: string;
}

export interface AccessRequestReceipt {
  id: string;
  status: 'pending' | 'approved' | 'rejected';
}
