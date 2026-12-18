import { HttpErrorResponse } from '@angular/common/http';

/**
 * Error normalizado que reciben los componentes, venga de donde venga.
 * Sigue el formato RFC 9457 (application/problem+json) del contrato.
 */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly title: string,
    readonly code: string,
    readonly detail?: string,
    /** Errores de validación por campo: { email: ['Formato no válido'] } */
    readonly fieldErrors: Record<string, string[]> = {},
  ) {
    super(detail ?? title);
    this.name = 'ApiError';
  }

  get isNetworkError(): boolean {
    return this.status === 0;
  }

  get isUnauthorized(): boolean {
    return this.status === 401;
  }

  get isValidation(): boolean {
    return this.status === 400 || this.status === 422;
  }
}

/**
 * Cuerpo RFC 9457. El backend real envía `codigo` (validacion, no_autenticado, prohibido,
 * no_encontrado, conflicto, no_disponible, interno) y, en validaciones, `campo`.
 * `code`/`errors` se aceptan aún por las rutas propuestas que no existen en el backend (correo, seguimiento).
 */
interface ProblemBody {
  title?: string;
  status?: number;
  detail?: string;
  codigo?: string;
  campo?: string | null;
  code?: string;
  errors?: Record<string, string[]>;
}

const DEFAULT_TITLES: Record<number, string> = {
  0: 'No se puede conectar con el servidor',
  400: 'Petición no válida',
  401: 'Tu sesión ha caducado',
  403: 'No tienes permiso para esta acción',
  404: 'No se ha encontrado',
  409: 'La operación entra en conflicto con el estado actual',
  413: 'El archivo es demasiado grande',
  422: 'Revisa los datos del formulario',
  429: 'Demasiados intentos, espera un momento',
  503: 'El servidor no está disponible ahora mismo',
};

export function toApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error;

  if (error instanceof HttpErrorResponse) {
    const body = (typeof error.error === 'object' && error.error !== null ? error.error : {}) as ProblemBody;
    const status = error.status;
    // El backend real (trae `codigo`) pone en `title` un resumen corto en castellano («Sin permiso»)
    // y el mensaje para el usuario en `detail`: se muestra ese, que dice qué ha pasado.
    const title =
      (body.codigo ? body.detail : body.title) ??
      body.title ??
      DEFAULT_TITLES[status] ??
      (status >= 500 ? 'Error del servidor' : 'Error inesperado');
    const code = body.codigo ?? body.code ?? (status === 0 ? 'NETWORK_ERROR' : `HTTP_${status}`);
    const fields = body.errors ?? (body.campo ? { [body.campo]: [body.detail ?? title] } : {});
    return new ApiError(status, title, code, body.detail, fields);
  }

  return new ApiError(-1, 'Error inesperado', 'UNKNOWN', error instanceof Error ? error.message : String(error));
}

/**
 * Mensaje de un 422 del servidor sin el «dato no válido en «campo»:» del principio, para enseñarlo
 * junto al propio campo, donde ya se ve cuál es.
 */
export function mensajeSinCampo(detalle: string): string {
  const m = detalle.match(/^dato no válido en «[^»]*»: (.+)$/);
  return m ? m[1].charAt(0).toUpperCase() + m[1].slice(1) + '.' : detalle;
}
