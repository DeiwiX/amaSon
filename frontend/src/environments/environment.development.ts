import { MOCK_SETUP } from '../app/core/mock/mock-setup';
import { AppEnvironment } from './environment.model';

/**
 * Desarrollo sin servidor (`ng serve`): el frontend funciona solo, con datos ficticios en memoria.
 * Para usar el servidor real del equipo, `npm run start:servidor` (environment.servidor.ts).
 * También lo usa la compilación `demo-local` de los ejecutables de demostración (README.md).
 * Es el ÚNICO entorno que importa el simulado completo.
 */
export const environment: AppEnvironment = {
  production: false,
  apiBaseUrl: '/api/v1',
  mockBackend: MOCK_SETUP,
};
