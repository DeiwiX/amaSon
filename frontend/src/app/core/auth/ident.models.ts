/**
 * Tipos del contrato REAL del backend (backend/openapi/openapi.json · módulo `ident`).
 * Claves en snake_case y en español, como manda el ADR-0010. No los uses en las pantallas:
 * AuthService e IdentApi los traducen a los modelos del frontend.
 */

export interface PeticionSesion {
  correo: string;
  contrasena: string;
  /** `web`: sesión en cookie HttpOnly (amason_sesion). `aplicacion`: token (Tauri, pendiente). */
  tipo?: 'web' | 'aplicacion';
}

export interface UsuarioSesion {
  id: string;
  nombre_visible: string;
}

/** POST /ident/sesion. En sesiones web no trae token: va en la cookie. */
export interface RespuestaSesion {
  usuario: UsuarioSesion;
  debe_cambiar_contrasena: boolean;
  expira_en: string;
  token?: string | null;
}

export interface RolSesion {
  rol: string;
  departamento?: string | null;
}

/** GET /ident/sesion. */
export interface RespuestaSesionActual {
  usuario: UsuarioSesion;
  correo: string;
  roles: RolSesion[];
  es_superadministrador: boolean;
  debe_cambiar_contrasena: boolean;
  /** [PROPUESTA] Permisos efectivos. Aún no los envía el backend; si llegan, se usan en vez de la matriz. */
  permisos?: string[];
}

/** Listados paginados (ADR-0010). */
export interface Pagina<T> {
  datos: T[];
  pagina: number;
  tam: number;
  total: number;
}

export interface RolUsuario {
  id: string;
  rol: string;
  departamento?: string | null;
  desde: string;
  hasta?: string | null;
}

/** Fila de GET /ident/usuarios. */
export interface UsuarioListado {
  id: string;
  correo: string;
  nombre_visible: string;
  tipo: 'interno' | 'cliente' | 'comercio' | string;
  estado: 'activo' | 'bloqueado' | 'baja' | string;
  roles: RolUsuario[];
  ultimo_acceso?: string | null;
}

/** Fila de GET /ident/roles. */
export interface RolCatalogo {
  codigo: string;
  nombre: string;
  descripcion?: string | null;
  es_sistema: boolean;
  estado: 'alta' | 'baja' | string;
}

/** Fila de GET /ident/roles/{codigo}/permisos. */
export interface PermisoDeRol {
  id: string;
  permiso: string;
  sensible: boolean;
  ambito: 'propio' | 'todos';
  departamento?: string | null;
}

/** Fila de GET /modulos (público). */
export interface InfoModulo {
  codigo: string;
  nombre: string;
  version: string;
}

/** Cuerpo de error común (RFC 9457) con los campos propios del backend. */
export interface Problema {
  type?: string;
  title?: string;
  status?: number;
  detail?: string;
  /** Código estable: `validacion`, `prohibido`… */
  codigo?: string;
  /** Campo afectado, en errores de validación. */
  campo?: string | null;
}
