import { HttpErrorResponse } from '@angular/common/http';
import { ApiError, toApiError } from './api-error';

/**
 * QA · Errores del servidor tal como los manda el backend real (RFC 9457, ADR-0010).
 * El backend real pone en `title` la frase HTTP en inglés («Unauthorized», «Bad Request»…)
 * y el texto para la persona en `detail`; el simulado pone castellano en los dos.
 */
function delServidor(status: number, title: string, codigo: string, detail: string, campo?: string): HttpErrorResponse {
  return new HttpErrorResponse({
    status,
    error: { type: `https://amason.local/problemas/${codigo}`, title, status, detail, codigo, ...(campo ? { campo } : {}) },
  });
}

describe('toApiError (QA)', () => {
  it('lleva el campo de una validación a fieldErrors (422, RNF-01) (T-FE-N03)', () => {
    const e = toApiError(delServidor(422, 'Unprocessable Entity', 'validacion', 'dato no válido en «email»', 'email'));
    expect(e).toBeInstanceOf(ApiError);
    expect(e.isValidation).toBe(true);
    expect(e.code).toBe('validacion');
    expect(e.fieldErrors).toEqual({ email: ['dato no válido en «email»'] });
  });

  it('distingue sin conexión, sin sesión y sin permiso (T-FE-N03)', () => {
    expect(toApiError(new HttpErrorResponse({ status: 0 })).isNetworkError).toBe(true);
    expect(toApiError(delServidor(401, 'Unauthorized', 'no_autenticado', 'sesión no válida')).isUnauthorized).toBe(true);
    const prohibido = toApiError(delServidor(403, 'Forbidden', 'prohibido', 'no tienes permiso'));
    expect(prohibido.status).toBe(403);
    expect(prohibido.code).toBe('prohibido');
  });

  it('sin cuerpo de problema usa los títulos en castellano (405, 413, 500) (T-FE-N03)', () => {
    expect(toApiError(new HttpErrorResponse({ status: 413 })).title).toBe('El archivo es demasiado grande');
    expect(toApiError(new HttpErrorResponse({ status: 500 })).title).toBe('Error del servidor');
    expect(toApiError(new HttpErrorResponse({ status: 405 })).title).toBe('Error inesperado');
  });

  it('no envuelve dos veces un ApiError (T-FE-N03)', () => {
    const e = new ApiError(409, 'Conflicto', 'conflicto');
    expect(toApiError(e)).toBe(e);
  });

  // QA-09 (corregido): con el backend real, la persona veía «Unauthorized» o «Bad Request» en lugar de un
  // mensaje en castellano (RNF-01). El login y la lista de usuarios muestran `title`.
  it('QA-09: el título que ve la persona está en castellano aunque el servidor mande la frase HTTP (T-FE-N03)', () => {
    for (const [status, title, codigo] of [
      [401, 'Unauthorized', 'no_autenticado'],
      [403, 'Forbidden', 'prohibido'],
      [422, 'Unprocessable Entity', 'validacion'],
      [400, 'Bad Request', 'consulta_no_valida'],
    ] as const) {
      const e = toApiError(delServidor(status, title, codigo, 'texto del servidor'));
      expect(e.title).not.toBe(title);
    }
  });
});
