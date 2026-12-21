import { inject } from '@angular/core';
import { Routes } from '@angular/router';
import { authGuard, loginGuard, permissionGuard } from './core/auth/auth.guard';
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
    canActivate: [loginGuard],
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
    // Ver su ruta, como GET /reparto/mis-rutas (QA-40); las acciones piden registrar entregas.
    data: { permission: 'reparto.mis_rutas_ver' },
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
    // Pedidos de compra a proveedores (HU-49, RF-113, RF-114).
    path: 'compras',
    title: 'Compras · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'compras.pedidos_ver' },
    loadComponent: () => import('./features/compras/compras.page').then((m) => m.ComprasPage),
  },
  {
    // Va antes de compras/:id para que «nuevo» y «facturas» no se tomen por un id.
    path: 'compras/nuevo',
    title: 'Nuevo pedido de compra · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'compras.pedidos_crear' },
    loadComponent: () => import('./features/compras/compra-nueva.page').then((m) => m.CompraNuevaPage),
  },
  {
    // Facturas de proveedor, alta y IVA soportado (HU-49, PI-101).
    path: 'compras/facturas',
    title: 'Facturas de proveedor · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'compras.facturas_ver' },
    loadComponent: () => import('./features/compras/facturas-compra.page').then((m) => m.FacturasCompraPage),
  },
  {
    path: 'compras/facturas/:id',
    title: 'Factura de proveedor · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'compras.facturas_ver' },
    loadComponent: () => import('./features/compras/factura-compra.page').then((m) => m.FacturaCompraPage),
  },
  {
    // Ficha de un pedido de compra: estados, recepción y facturas (HU-49, RN-22).
    path: 'compras/:id',
    title: 'Pedido de compra · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'compras.pedidos_ver' },
    loadComponent: () => import('./features/compras/compra.page').then((m) => m.CompraPage),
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
    // Mis documentos del cliente (RF-150, RN-28): sube a la parte pública de su zona y ve solo lo suyo.
    path: 'mis-documentos',
    title: 'Mis documentos · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'docs.mi_zona_usar' },
    loadComponent: () => import('./features/docs/mi-zona.page').then((m) => m.MiZonaPage),
  },
  {
    // Mis productos del cliente (RF-146) [PROPUESTA]: propone productos para el Marketplace y sigue su revisión.
    path: 'mis-productos',
    title: 'Mis productos · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'marketplace.mis_productos_proponer' },
    loadComponent: () => import('./features/marketplace/productos/mis-productos.page').then((m) => m.MisProductosPage),
  },
  {
    // Productos de clientes (RF-146) [PROPUESTA]: administración los publica, rechaza o retira.
    path: 'marketplace/productos',
    title: 'Productos de clientes · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'marketplace.productos_publicar' },
    loadComponent: () => import('./features/marketplace/productos/productos-revision.page').then((m) => m.ProductosRevisionPage),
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
    // Plantilla (RF-04, RF-118, PI-101): fichas de empleados, horarios, ausencias, calendario y
    // documentos laborales. Administración todo; el jefe, los horarios de su departamento. [PROVISIONAL · PI-112]
    path: 'plantilla',
    title: 'Plantilla · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: ['rrhh.empleados_ver', 'rrhh.horarios_ver', 'rrhh.ausencias_ver'] },
    loadComponent: () => import('./features/rrhh/plantilla.page').then((m) => m.PlantillaPage),
  },
  {
    // Mi ficha: datos, horario y vacaciones del propio empleado; desde aquí las pide (decisión del 16 dic 2026).
    path: 'mi-ficha',
    title: 'Mi ficha · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'rrhh.mi_ficha_ver' },
    loadComponent: () => import('./features/rrhh/mi-ficha.page').then((m) => m.MiFichaPage),
  },
  {
    // Facturación (RF-07, RF-123, PI-66): facturas, albaranes, cobros e IVA; el cliente ve «Mis facturas».
    path: 'facturacion',
    title: 'Facturación · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: ['facturacion.facturas_ver', 'facturacion.mis_facturas_ver'] },
    loadComponent: () => import('./features/facturacion/facturacion.page').then((m) => m.FacturacionPage),
  },
  {
    // Rutas (ADR-0023, RN-25): rutas del día, planificación, inicio/cierre y envíos pendientes de ruta.
    path: 'rutas',
    title: 'Rutas · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'reparto.rutas_ver' },
    loadComponent: () => import('./features/rutas/rutas.page').then((m) => m.RutasPage),
  },
  {
    // Tráfico (PI-34, ADR-0023; QA-41): encender y apagar el simulador del reparto.
    path: 'trafico',
    title: 'Tráfico · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'reparto.rutas_ver' },
    loadComponent: () => import('./features/trafico/trafico.page').then((m) => m.TraficoPage),
  },
  {
    // Flota (PI-24 a PI-26, RF-36, RF-137): vehículos, talleres, mantenimiento y asignaciones a repartidores.
    path: 'flota',
    title: 'Flota · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'flota.vehiculos_ver' },
    loadComponent: () => import('./features/flota/flota.page').then((m) => m.FlotaPage),
  },
  {
    // Almacén (RF-30, RF-31, RF-114, RF-117): existencias, movimientos y alertas de existencias bajas.
    path: 'almacen',
    title: 'Almacén · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'almacen.existencias_ver' },
    loadComponent: () => import('./features/almacen/almacen.page').then((m) => m.AlmacenPage),
  },
  {
    // Mi vehículo: la furgoneta que el repartidor lleva hoy y sus próximas asignaciones.
    path: 'mi-vehiculo',
    title: 'Mi vehículo · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'flota.mi_vehiculo_ver' },
    loadComponent: () => import('./features/flota/mi-vehiculo.page').then((m) => m.MiVehiculoPage),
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
  {
    // Solicitar el alta como cliente, sin sesión (PI-68, 17 dic 2026): no hay autorregistro; la acepta administración.
    path: 'alta-cliente',
    title: 'Solicitar el alta como cliente · amaSón',
    loadComponent: () => import('./features/alta-cliente/alta-cliente.page').then((m) => m.AltaClientePage),
  },
  {
    // Marketplace (RF-142, HU-18): escaparate, artículo y carrito públicos, sin sesión. [PROPUESTA · RL2]
    path: 'marketplace',
    title: 'Marketplace · amaSón',
    loadComponent: () => import('./features/marketplace/escaparate.page').then((m) => m.EscaparatePage),
  },
  {
    path: 'marketplace/articulo/:id',
    title: 'Artículo · Marketplace · amaSón',
    loadComponent: () => import('./features/marketplace/articulo.page').then((m) => m.ArticuloPage),
  },
  {
    path: 'marketplace/carrito',
    title: 'Carrito · Marketplace · amaSón',
    loadComponent: () => import('./features/marketplace/carrito.page').then((m) => m.CarritoPage),
  },
  {
    // Confirmar la compra con la cuenta de cliente: crea el pedido y la orden de envío (RF-143).
    path: 'marketplace/confirmar',
    title: 'Confirmar la compra · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'marketplace.comprar' },
    loadComponent: () => import('./features/marketplace/confirmar.page').then((m) => m.ConfirmarPage),
  },
  // «Mis compras» se unificó con «Mis pedidos» (RF-26, RF-144): las compras del Marketplace son pedidos del cliente.
  { path: 'mis-compras', pathMatch: 'full', redirectTo: 'pedidos' },
  {
    // Artículos del catálogo y dónde está su mercancía (HU-21, RL2 §6.2). [PROVISIONAL · PI-119, PI-120]
    path: 'catalogo/articulos',
    title: 'Artículos · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'catalogo.articulos_ver' },
    loadComponent: () => import('./features/catalogo/articulos.page').then((m) => m.ArticulosPage),
  },
  {
    // Tipos de impuesto (PI-104, RF-126): consulta con catalogo.articulos_ver; alta y cambios con
    // catalogo.impuestos_gestionar (Administración y Contabilidad).
    path: 'catalogo/impuestos',
    title: 'Tipos de impuesto · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'catalogo.articulos_ver' },
    loadComponent: () => import('./features/catalogo/impuestos.page').then((m) => m.ImpuestosPage),
  },
  {
    // Configuración: parámetros del sistema; solo el superadministrador (§8.1 regla 7, P-07).
    path: 'configuracion',
    title: 'Configuración · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'ident.parametros_gestionar' },
    loadComponent: () => import('./features/configuracion/configuracion.page').then((m) => m.ConfiguracionPage),
  },
  {
    // Bandeja de Logística: órdenes de envío del Marketplace (RF-143, RL2 §4). [PROPUESTA · RL2]
    path: 'logistica/ordenes',
    title: 'Envíos · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'envios.ordenes_ver' },
    loadComponent: () => import('./features/logistica/ordenes.page').then((m) => m.OrdenesPage),
  },
  {
    // Ficha de la orden: historial y cambio de estado (envios.ordenes_gestionar; RF-144).
    path: 'logistica/ordenes/:id',
    title: 'Orden de envío · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'envios.ordenes_ver' },
    loadComponent: () => import('./features/logistica/orden.page').then((m) => m.OrdenPage),
  },
  // ---- Envíos directos de particulares y empresas (RF-145, PI-124) [PROPUESTA · RL2] ----
  {
    path: 'mis-envios',
    title: 'Mis envíos · amaSón',
    canActivate: [authGuard, permissionGuard],
    // Consultar, como el servidor; contratar solo para «Enviar un paquete» (QA-37).
    data: { permission: 'envios.mis_envios_ver' },
    loadComponent: () => import('./features/envios-directos/mis-envios.page').then((m) => m.MisEnviosPage),
  },
  {
    path: 'mis-envios/nuevo',
    title: 'Enviar un paquete · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'envios.mis_envios_contratar' },
    loadComponent: () => import('./features/envios-directos/nuevo-envio.page').then((m) => m.NuevoEnvioPage),
  },
  {
    path: 'mis-envios/:id',
    title: 'Envío · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'envios.mis_envios_ver' },
    loadComponent: () => import('./features/envios-directos/mi-envio.page').then((m) => m.MiEnvioPage),
  },
  {
    // Claves de la API para empresas (RF-147) [PROVISIONAL · PI-121, PI-123].
    path: 'logistica/claves-api',
    title: 'Claves de la API · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'envios.credenciales_api_gestionar' },
    loadComponent: () => import('./features/envios-directos/claves-api.page').then((m) => m.ClavesApiPage),
  },
  // ---- Puntos de recogida (RF-58, RF-63, P-14) ----
  {
    // Gestión de los puntos: datos, condiciones, horario, cuenta del comercio, activar, baja y eliminar.
    path: 'puntos',
    title: 'Puntos de recogida · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'puntos.puntos_ver' },
    loadComponent: () => import('./features/puntos/puntos.page').then((m) => m.PuntosPage),
  },
  {
    // Mi punto: lo que ve el comercio colaborador de su punto. Los paquetes (RF-64) llegarán con envíos.
    path: 'mi-punto',
    title: 'Mi punto · amaSón',
    canActivate: [authGuard, permissionGuard],
    data: { permission: 'puntos.mi_punto_gestionar' },
    loadComponent: () => import('./features/puntos/mi-punto.page').then((m) => m.MiPuntoPage),
  },
  {
    // Público, sin sesión: puntos de recogida disponibles por código postal o localidad (RF-63). [PROPUESTA]
    path: 'puntos-disponibles',
    title: 'Puntos de recogida · amaSón',
    loadComponent: () => import('./features/puntos/disponibles.page').then((m) => m.PuntosDisponiblesPage),
  },
  { path: '', pathMatch: 'full', redirectTo: () => inject(AuthService).homeUrl() },
  { path: '**', redirectTo: '' },
];
