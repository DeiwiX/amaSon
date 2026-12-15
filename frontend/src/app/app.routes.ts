import { inject } from '@angular/core';
import { Routes } from '@angular/router';
import { authGuard, permissionGuard } from './core/auth/auth.guard';
import { AuthService } from './core/auth/auth.service';

/**
 * Flujo de entrada: 1) ID del paquete → 2) seguimiento público del paquete (sin sesión) →
 * 3) opcional: usuario y contraseña → correo (o «Mi panel» si el rol no tiene correo).
 * El login también se abre directamente: el backend real aún no tiene el módulo de envíos.
 * Las rutas exigen permisos del catálogo aprobado (`modulo.dato_accion`).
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
    // Ejecutables conectados (ADR-0014): a qué servidor se conecta la app.
    path: 'servidor',
    title: 'Servidor · amaSón',
    loadComponent: () => import('./features/auth/servidor.page').then((m) => m.ServidorPage),
  },
  {
    path: 'login',
    title: 'Iniciar sesión · amaSón',
    loadComponent: () => import('./features/auth/login.page').then((m) => m.LoginPage),
  },
  {
    path: 'correo',
    title: 'Correo · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'correo.mi_buzon_usar' },
    loadComponent: () => import('./features/mail/mail.page').then((m) => m.MailPage),
  },
  {
    // La contraseña inicial hay que cambiarla antes de poder usar nada más (backend: 409).
    path: 'cambiar-contrasena',
    title: 'Cambiar la contraseña · amaSón',
    canActivate: [authGuard],
    loadComponent: () => import('./features/auth/change-password.page').then((m) => m.ChangePasswordPage),
  },
  {
    path: 'panel',
    title: 'Mi panel · amaSón',
    canActivate: [authGuard],
    loadComponent: () => import('./features/panel/panel.page').then((m) => m.PanelPage),
  },
  {
    // Vista del repartidor: su ruta del día y registrar cada entrega con DNI y firma (PI-51, PI-52).
    path: 'reparto',
    title: 'Mi reparto · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'reparto.mis_entregas_registrar' },
    loadComponent: () => import('./features/reparto/reparto.page').then((m) => m.RepartoPage),
  },
  {
    // Gestión: todos los pedidos con filtros (HU-12). Cliente: solo los suyos (HU-10).
    path: 'pedidos',
    title: 'Pedidos · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: ['pedidos.pedidos_ver', 'pedidos.mis_pedidos_ver'] },
    loadComponent: () => import('./features/pedidos/pedidos.page').then((m) => m.PedidosPage),
  },
  {
    // Registrar un pedido comercial (HU-09). Va antes de pedidos/:id para que «nuevo» no se tome por un id.
    path: 'pedidos/nuevo',
    title: 'Nuevo pedido · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'pedidos.pedidos_crear' },
    loadComponent: () => import('./features/pedidos/pedido-nuevo.page').then((m) => m.PedidoNuevoPage),
  },
  {
    // Detalle de un pedido con sus artículos y su estado (HU-11).
    path: 'pedidos/:id',
    title: 'Pedido · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: ['pedidos.pedidos_ver', 'pedidos.mis_pedidos_ver'] },
    loadComponent: () => import('./features/pedidos/pedido.page').then((m) => m.PedidoPage),
  },
  {
    // Clientes (RF-03): listado con filtros, ficha, alta, modificación, baja y reactivación.
    path: 'clientes',
    title: 'Clientes · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'terceros.clientes_ver', kind: 'clientes' },
    loadComponent: () => import('./features/terceros/terceros.page').then((m) => m.TercerosPage),
  },
  {
    // Proveedores (RF-112), los «distribuidores» del dropshipping: la misma pantalla que clientes.
    path: 'proveedores',
    title: 'Proveedores · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'terceros.proveedores_ver', kind: 'proveedores' },
    loadComponent: () => import('./features/terceros/terceros.page').then((m) => m.TercerosPage),
  },
  {
    // Solicitudes de colaboración (RF-98): correo de desconocidos y peticiones de alta; responder, aceptar o rechazar.
    path: 'solicitudes',
    title: 'Solicitudes · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'terceros.solicitudes_ver' },
    loadComponent: () => import('./features/solicitudes/solicitudes.page').then((m) => m.SolicitudesPage),
  },
  {
    // Gestión documental: carpetas por departamento, versiones, búsqueda y papelera (RF-02, RF-102, RF-103).
    path: 'documentos',
    title: 'Documentos · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'docs.documentos_ver' },
    loadComponent: () => import('./features/docs/docs.page').then((m) => m.DocsPage),
  },
  {
    // Auditoría: qué hace cada empleado y cuándo (RF-106, PI-94). [PROVISIONAL, PI-112]
    path: 'auditoria',
    title: 'Auditoría · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'ident.auditoria_ver' },
    loadComponent: () => import('./features/auditoria/auditoria.page').then((m) => m.AuditoriaPage),
  },
  {
    path: 'panel/usuarios',
    title: 'Usuarios y roles · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'ident.usuarios_ver' },
    loadComponent: () => import('./features/panel/users.page').then((m) => m.UsersPage),
  },
  {
    // Escaneo de la etiqueta (QR) de cada bulto por el repartidor (RF-21, RF-25). [PROPUESTA: simulado]
    path: 'reparto/escanear',
    title: 'Escanear bultos · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'reparto.mis_entregas_registrar' },
    loadComponent: () => import('./features/reparto/escaneo.page').then((m) => m.EscaneoPage),
  },
  { path: '', pathMatch: 'full', redirectTo: () => inject(AuthService).homeUrl() },
  { path: '**', redirectTo: '' },
];
