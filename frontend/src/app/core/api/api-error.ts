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

interface ProblemBody {
  title?: string;
  status?: number;
  detail?: string;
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
};

export function toApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error;

  if (error instanceof HttpErrorResponse) {
    const body = (typeof error.error === 'object' && error.error !== null ? error.error : {}) as ProblemBody;
    const status = error.status;
    const title = body.title ?? DEFAULT_TITLES[status] ?? (status >= 500 ? 'Error del servidor' : 'Error inesperado');
    const code = body.code ?? (status === 0 ? 'NETWORK_ERROR' : `HTTP_${status}`);
    return new ApiError(status, title, code, body.detail, body.errors ?? {});
  }

  return new ApiError(-1, 'Error inesperado', 'UNKNOWN', error instanceof Error ? error.message : String(error));
}
