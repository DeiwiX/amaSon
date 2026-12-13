import { DEMO_SETUP } from '../app/core/mock/demo-backend';
import { AppEnvironment } from './environment.model';

/**
 * DEMOSTRACIÓN (`npm run start:demo`): acceso, usuarios y roles contra el SERVIDOR REAL
 * (como `start:servidor`, por proxy.conf.json), y correo interno y seguimiento por número de pedido
 * simulados en el navegador, porque el backend aún no tiene esos módulos. [PROVISIONAL]
 */
export const environment: AppEnvironment = {
  production: false,
  apiBaseUrl: '/api/v1',
  mockBackend: DEMO_SETUP,
};
