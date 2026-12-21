import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';
import { AuthService } from './auth.service';

/** Protege las rutas privadas. Sin sesión, redirige al login recordando a dónde iba. */
export const authGuard: CanActivateFn = (_route, state) => {
  const auth = inject(AuthService);
  if (auth.isAuthenticated()) return true;
  return inject(Router).createUrlTree(['/login'], { queryParams: { returnUrl: state.url } });
};

export const loginGuard: CanActivateFn = (route) => {
  const auth = inject(AuthService);
  if (!auth.isAuthenticated()) return true;

  const router = inject(Router);
  if (auth.user()?.mustChangePassword) return router.createUrlTree(['/cambiar-contrasena']);

  const returnUrl = route.queryParamMap.get('returnUrl');
  if (returnUrl?.startsWith('/') && !returnUrl.startsWith('//')) return router.parseUrl(returnUrl);

  return router.parseUrl(auth.homeUrl());
};

/** Exige un permiso concreto, p. ej. `data: { permission: 'correo.consultar' }` en la ruta. */
export const permissionGuard: CanActivateFn = (route) => {
  const auth = inject(AuthService);
  // Un permiso, o una lista: basta con tener uno (p. ej. ver todos los pedidos o solo los suyos).
  const needed = route.data['permission'] as string | string[] | undefined;
  if (!needed || [needed].flat().some((p) => auth.hasPermission(p))) return true;
  // Sin permiso, a «Mi panel» (solo exige sesión, así que no hay bucles de redirección).
  return inject(Router).createUrlTree(['/panel']);
};
