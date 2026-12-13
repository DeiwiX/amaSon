import { AppEnvironment } from './environment.model';

/**
 * Desarrollo contra el SERVIDOR REAL del equipo (`npm run start:servidor`).
 * Las llamadas a /api van por proxy.conf.json al backend Rust (`cargo run -p servidor`, por defecto
 * 127.0.0.1:8080). Arráncalo con `AMASON_MODULOS=ident` (ver backend/README.md).
 * La cookie de sesión (amason_sesion, Path=/api) funciona porque el proxy sirve la API en el mismo origen.
 */
export const environment: AppEnvironment = {
  production: false,
  apiBaseUrl: '/api/v1',
  mockBackend: null,
};
