import { HttpInterceptorFn, provideHttpClient, withFetch, withInterceptors } from '@angular/common/http';
import { EnvironmentProviders, inject, makeEnvironmentProviders, provideAppInitializer } from '@angular/core';
import { firstValueFrom } from 'rxjs';
import { AppEnvironment } from '../../../environments/environment.model';
import { authInterceptor } from '../auth/auth.interceptor';
import { ContenidosService } from '../contenidos/contenidos.service';
import { AuthService } from '../auth/auth.service';
import { SesionViva } from '../auth/sesion-viva';
import { API_CONFIG } from './api-config';
import { errorInterceptor } from './error.interceptor';
import { SESION_POR_TOKEN, ServidorConectado } from './servidor-conectado';

/**
 * Todo lo necesario para hablar con el backend, en una sola llamada:
 *   providers: [provideApi(environment)]
 *
 * Orden de los interceptores (de fuera a dentro):
 *   errorInterceptor → authInterceptor → [mockBackendInterceptor] → servidor
 */
export function provideApi(env: AppEnvironment): EnvironmentProviders {
  const interceptors: HttpInterceptorFn[] = [errorInterceptor, authInterceptor];
  // El simulado llega por el entorno: solo el de desarrollo lo trae, así no entra en producción.
  if (env.mockBackend) interceptors.push(env.mockBackend.interceptor);

  return makeEnvironmentProviders([
    // Objeto propio y no constante: en los ejecutables conectados la dirección se decide al arrancar.
    { provide: API_CONFIG, useFactory: () => ({ baseUrl: env.apiBaseUrl }) },
    { provide: SESION_POR_TOKEN, useValue: env.aplicacion ?? false },
    provideHttpClient(withFetch(), withInterceptors(interceptors)),
    // Al arrancar: en los ejecutables conectados, busca el servidor (ADR-0014); después intenta
    // recuperar la sesión (la cookie en web, el token guardado en la aplicación).
    provideAppInitializer(async () => {
      const servidor = inject(ServidorConectado);
      const auth = inject(AuthService);
      // Mientras haya sesión, avisa al servidor cada minuto de que sigue en uso (una persona por cuenta).
      inject(SesionViva);
      const contenidos = inject(ContenidosService);
      if (env.aplicacion) await servidor.descubrir();
      // Textos e imágenes (RF-139): sin esperar; mientras llegan, la copia de respaldo.
      void contenidos.cargar();
      await firstValueFrom(auth.restoreSession());
    }),
  ]);
}
