import { inject } from '@angular/core';
import { Routes } from '@angular/router';
import { authGuard, permissionGuard } from './core/auth/auth.guard';
import { AuthService } from './core/auth/auth.service';
import { packageGuard } from './features/package/package.service';

/**
 * Flujo de entrada: 1) ID del paquete → 2) seguimiento público del paquete (sin sesión) →
 * 3) opcional: usuario y contraseña → correo (o «Mi panel» si el rol no tiene correo).
 * Las rutas exigen permisos del modelo de datos (permiso.codigo = recurso.accion).
 */
export const routes: Routes = [
  {
    path: 'paquete',
    title: 'ID del paquete · amaSón',
    loadComponent: () => import('./features/package/package.page').then((m) => m.PackagePage),
  },
  {
    // Público: cualquiera con el ID del paquete puede ver su seguimiento, sin cuenta.
    path: 'seguimiento/:id',
    title: 'Seguimiento del paquete · amaSón',
    loadComponent: () => import('./features/tracking/tracking.page').then((m) => m.TrackingPage),
  },
  {
    path: 'login',
    title: 'Iniciar sesión · amaSón',
    canActivate: [packageGuard],
    loadComponent: () => import('./features/auth/login.page').then((m) => m.LoginPage),
  },
  {
    path: 'correo',
    title: 'Correo · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'correo.consultar' },
    loadComponent: () => import('./features/mail/mail.page').then((m) => m.MailPage),
  },
  {
    path: 'panel',
    title: 'Mi panel · amaSón',
    canActivate: [authGuard],
    loadComponent: () => import('./features/panel/panel.page').then((m) => m.PanelPage),
  },
  {
    path: 'panel/usuarios',
    title: 'Usuarios y roles · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'usuario.consultar' },
    loadComponent: () => import('./features/panel/users.page').then((m) => m.UsersPage),
  },
  { path: '', pathMatch: 'full', redirectTo: () => inject(AuthService).homeUrl() },
  { path: '**', redirectTo: '' },
];
