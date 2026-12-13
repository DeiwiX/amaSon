import { MockBackendSetup } from '../../../environments/environment.model';
import { mockBackendInterceptor } from './mock-backend';
import { MOCK_PASSWORD } from './mock-data';

/**
 * Todo lo del modo simulado en un solo objeto. SOLO lo importan environment.development.ts y los tests:
 * así el simulado, sus datos y la contraseña de demo no entran en la compilación de producción
 * (ni en la de `servidor`), que usan environment.ts / environment.servidor.ts.
 */
export const MOCK_SETUP: MockBackendSetup = {
  interceptor: mockBackendInterceptor,
  demoLogin: { email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD },
  demoPackages: ['PED-2038', 'PED-2017', 'PED-2041'],
};
