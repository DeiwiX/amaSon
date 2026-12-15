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
   * Solo lo rellenan environment.development.ts (todo simulado, MOCK_SETUP) y environment.demo.ts
   * (servidor real + correo y seguimiento simulados, DEMO_SETUP), para que el simulado no se
   * incluya en producción ni en `servidor`.
   */
  mockBackend: MockBackendSetup | null;
  /**
   * Ejecutables conectados (`environment.conectado.ts`, ADR-0014) [PROVISIONAL · PI-72]: la app no
   * comparte origen con el servidor, así que la sesión va por token (`Authorization: Bearer`) y la
   * dirección del servidor se busca al arrancar (core/api/servidor-conectado.ts). Sin valor, false.
   */
  aplicacion?: boolean;
}

export interface MockBackendSetup {
  /** Interceptor que responde en lugar del servidor. */
  interceptor: HttpInterceptorFn;
  /** Usuario de prueba para el botón «Usar el usuario de prueba» del login; null con el servidor real. */
  demoLogin: { email: string; password: string } | null;
  /** Números de pedido de prueba; el primero va en directo. */
  demoPackages: string[];
}
