import { HttpInterceptorFn, provideHttpClient, withFetch, withInterceptors } from '@angular/common/http';
import { EnvironmentProviders, inject, makeEnvironmentProviders, provideAppInitializer } from '@angular/core';
import { firstValueFrom } from 'rxjs';
import { AppEnvironment } from '../../../environments/environment.model';
import { authInterceptor } from '../auth/auth.interceptor';
import { AuthService } from '../auth/auth.service';
import { API_CONFIG } from './api-config';
import { errorInterceptor } from './error.interceptor';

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
    { provide: API_CONFIG, useValue: { baseUrl: env.apiBaseUrl } },
    provideHttpClient(withFetch(), withInterceptors(interceptors)),
    // Al arrancar, intenta recuperar la sesión con la cookie de refresco.
    provideAppInitializer(() => firstValueFrom(inject(AuthService).restoreSession())),
  ]);
}
