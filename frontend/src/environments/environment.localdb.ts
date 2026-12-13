import { AppEnvironment } from './environment.model';

/**
 * Desarrollo contra la BASE DE DATOS LOCAL (`npm run start:db`).
 * Las llamadas a /api van por proxy.conf.json a la API local (amason-api, puerto 8080),
 * que lee la base de datos amason_erp de XAMPP/phpMyAdmin. El navegador nunca toca la BD.
 */
export const environment: AppEnvironment = {
  production: false,
  apiBaseUrl: '/api/v1',
  mockBackend: null,
};
