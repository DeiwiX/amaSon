import { MOCK_SETUP } from '../app/core/mock/mock-setup';
import { AppEnvironment } from './environment.model';

/**
 * Desarrollo sin servidor (`ng serve`): el frontend funciona solo, con datos ficticios en memoria.
 * Para usar la API local con la base de datos, `npm run start:db` (environment.localdb.ts).
 * Este es el ÚNICO entorno que importa el simulado.
 */
export const environment: AppEnvironment = {
  production: false,
  apiBaseUrl: '/api/v1',
  mockBackend: MOCK_SETUP,
};
