/**
 * Tipos del contrato REAL del backend (backend/openapi/openapi.json · módulo `ident`).
 * Claves en snake_case y en español, como manda el ADR-0010. No los uses en las pantallas:
 * AuthService e IdentApi los traducen a los modelos del frontend.
 */

export interface PeticionSesion {
  correo: string;
  contrasena: string;
  /** `web`: sesión en cookie HttpOnly (amason_sesion). `aplicacion`: token (ejecutables conectados, ADR-0014). */
  tipo?: 'web' | 'aplicacion';
  /** «Mantener la sesión iniciada» (RF-152): en web, la cookie sobrevive al cierre del navegador. */
  mantener?: boolean;
  /** Identificador al azar de este equipo: volver a entrar desde él sustituye la sesión anterior (RF-151). */
  equipo?: string;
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
  /** Al iniciar sesión: lo mismo que GET /ident/sesion, para no pedirlo aparte. */
  sesion?: RespuestaSesionActual | null;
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
  /** Permisos vigentes del usuario (`modulo.dato_accion`). Si faltan (servidor antiguo), se deducen de la matriz. */
  permisos?: string[];
}

/** Listados paginados (ADR-0010). */
export interface Pagina<T> {
  datos: T[];
  pagina: number;
  tam: number;
  total: number;
}

/** Fila de GET /ident/permisos. */
export interface PermisoCatalogo {
  codigo: string;
  modulo: string;
  descripcion?: string | null;
  sensible: boolean;
}

/** Fila de GET /ident/departamentos. */
export interface DepartamentoCatalogo {
  codigo: string;
  nombre: string;
  estado: 'alta' | 'baja' | string;
}

/** POST /ident/roles. */
export interface PeticionNuevoRol {
  codigo: string;
  nombre: string;
  descripcion?: string | null;
}

/** PATCH /ident/roles/{codigo}. Lo que no se envía no se toca. */
export interface PeticionModificarRol {
  nombre?: string | null;
  descripcion?: string | null;
}

/** POST /ident/roles/{codigo}/permisos. */
export interface PeticionConcederPermiso {
  permiso: string;
  ambito: 'propio' | 'todos';
  departamento?: string | null;
}

/** POST /ident/usuarios/{id}/roles. */
export interface PeticionAsignarRol {
  rol: string;
  departamento?: string | null;
  /** Último día de vigencia (AAAA-MM-DD). Sin él, indefinido. */
  hasta?: string | null;
}

/** POST /ident/usuarios: alta con su rol inicial (PI-68, P-12). */
export interface PeticionNuevoUsuario {
  correo: string;
  nombre_visible: string;
  tipo: 'interno' | 'cliente' | 'comercio';
  rol: string;
  departamento?: string | null;
  /** El usuario tendrá que cambiarla en su primer acceso. */
  contrasena_inicial: string;
  /**
   * Crear ya su buzón de correo (hoja del cliente, bloque 5): solo cuentas internas y con
   * `correo.cuentas_gestionar`. Sin el campo lo decide el servidor (lo crea si quien da el alta puede).
   */
  crear_buzon?: boolean;
}

/** PATCH /ident/usuarios/{id}. Lo que no se envía no se toca. */
export interface PeticionModificarUsuario {
  correo?: string | null;
  nombre_visible?: string | null;
}

export interface RespuestaCreado {
  id: string;
}

/** Buzón personal recién creado (POST /correo/buzones/personales o con el alta). */
export interface BuzonPersonal {
  id: string;
  direccion: string;
}

/** Respuesta de POST /ident/usuarios: la cuenta y, si se ha creado con ella, su buzón. */
export interface RespuestaUsuarioCreado extends RespuestaCreado {
  buzon?: BuzonPersonal | null;
  /** Por qué no se ha creado el buzón que tocaba (la cuenta sí). */
  aviso_buzon?: string | null;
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
