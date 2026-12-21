import { HttpInterceptorFn, provideHttpClient, withFetch, withInterceptors } from '@angular/common/http';
import { EnvironmentProviders, inject, makeEnvironmentProviders, provideAppInitializer } from '@angular/core';
import { firstValueFrom } from 'rxjs';
import { AppEnvironment } from '../../../environments/environment.model';
import { authInterceptor } from '../auth/auth.interceptor';
import { AuthService } from '../auth/auth.service';
import { SesionViva } from '../auth/sesion-viva';
import { ContenidosService } from '../contenidos/contenidos';
import { API_CONFIG } from './api-config';
import { errorInterceptor } from './error.interceptor';
import { SESION_POR_TOKEN, ServidorConectado } from './servidor-conectado';

/**
 * Todo lo necesario para hablar con el backend, en una sola llamada:
 *   providers: [provideApi(environment, { cargarContenidos: true })]
 * La configuración raíz activa la carga de textos para las pantallas.
 *
 * Orden de los interceptores (de fuera a dentro):
 *   errorInterceptor → authInterceptor → [mockBackendInterceptor] → servidor
 */
export function provideApi(
  env: AppEnvironment,
  { cargarContenidos = false }: { cargarContenidos?: boolean } = {},
): EnvironmentProviders {
  const interceptors: HttpInterceptorFn[] = [errorInterceptor, authInterceptor];
  // El simulado llega por el entorno: solo el de desarrollo lo trae, así no entra en producción.
  if (env.mockBackend) interceptors.push(env.mockBackend.interceptor);

  return makeEnvironmentProviders([
    // Objeto propio y no constante: en los ejecutables conectados la dirección se decide al arrancar.
    { provide: API_CONFIG, useFactory: () => ({ baseUrl: env.apiBaseUrl }) },
    { provide: SESION_POR_TOKEN, useValue: env.aplicacion ?? false },
    provideHttpClient(withFetch(), withInterceptors(interceptors)),
    // Al arrancar: en los ejecutables conectados, busca el servidor (ADR-0014); después intenta
    // recuperar la sesión (la cookie en web, el token de la aplicación) y cargar los textos.
    provideAppInitializer(async () => {
      const servidor = inject(ServidorConectado);
      const auth = inject(AuthService);
      const contenidos = cargarContenidos ? inject(ContenidosService) : undefined;
      // Mientras haya sesión, avisa al servidor cada minuto de que sigue en uso (una persona por cuenta).
      inject(SesionViva);
      if (env.aplicacion) await servidor.descubrir();
      await Promise.all([
        firstValueFrom(auth.restoreSession()),
        contenidos && esperarContenidos(contenidos),
      ]);
    }),
  ]);
}

async function esperarContenidos(contenidos: ContenidosService): Promise<void> {
  let temporizador: ReturnType<typeof setTimeout> | undefined;
  try {
    await Promise.race([
      contenidos.cargar(),
      new Promise<void>((resolver) => {
        temporizador = setTimeout(resolver, 2_000);
      }),
    ]);
  } catch {
    // La carga de contenidos es opcional para el arranque.
  } finally {
    clearTimeout(temporizador);
  }
}
