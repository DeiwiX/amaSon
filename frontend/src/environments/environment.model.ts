import { HttpInterceptorFn } from '@angular/common/http';

export interface AppEnvironment {
  production: boolean;
  /**
   * Raíz de la API, con versión. Relativa ('/api/v1') en web.
   * En Tauri 2 tendrá que ser absoluta (https://api.<dominio>/api/v1), porque la
   * aplicación nativa no comparte origen con el servidor.
   */
  apiBaseUrl: string;
  /**
   * Backend simulado en memoria, o null para hablar con el servidor real.
   * Solo environment.development.ts lo rellena (con MOCK_SETUP), para que el simulado
   * no se incluya en las demás compilaciones.
   */
  mockBackend: MockBackendSetup | null;
}

export interface MockBackendSetup {
  /** Interceptor que responde en lugar del servidor. */
  interceptor: HttpInterceptorFn;
  /** Usuario de prueba para el botón «Usar el usuario de prueba» del login. */
  demoLogin: { email: string; password: string };
  /** Paquetes de prueba; el primero va en directo. */
  demoPackages: string[];
}
