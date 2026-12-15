import { AppEnvironment } from './environment.model';

/**
 * EJECUTABLES CONECTADOS (`npm run build:conectado`, ADR-0014) [PROVISIONAL · PI-72]: escritorio,
 * web y móvil contra el servidor real, sin nada simulado.
 *
 * La dirección del servidor no se sabe al compilar (va por un túnel cuya dirección cambia): la app
 * la busca al arrancar (core/api/servidor-conectado.ts) y `apiBaseUrl` solo es el último recurso.
 * La sesión va por token, porque la cookie (SameSite=Strict, Path=/api) no viaja a otro origen.
 */
export const environment: AppEnvironment = {
  production: true,
  apiBaseUrl: 'http://127.0.0.1:8080/api/v1',
  mockBackend: null,
  aplicacion: true,
};
