import { HttpInterceptorFn } from '@angular/common/http';
import { catchError, throwError } from 'rxjs';
import { toApiError } from './api-error';

/**
 * Convierte cualquier fallo HTTP en un ApiError, para que los componentes
 * no dependan de HttpErrorResponse ni del formato exacto del servidor.
 * Va el primero de la cadena: ve los errores ya procesados por los demás.
 */
export const errorInterceptor: HttpInterceptorFn = (req, next) =>
  next(req).pipe(catchError((err: unknown) => throwError(() => toApiError(err))));
