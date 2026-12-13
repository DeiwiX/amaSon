import { AppEnvironment } from './environment.model';

/** Producción (web): la API se sirve en el mismo dominio, detrás del proxy inverso, para que la cookie de sesión (SameSite=Strict, Path=/api) funcione. */
export const environment: AppEnvironment = {
  production: true,
  apiBaseUrl: '/api/v1',
  mockBackend: null,
};
