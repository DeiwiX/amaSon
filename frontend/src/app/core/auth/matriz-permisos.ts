// GENERADO por scripts/permisos-desde-matriz.mjs a partir de docs/requisitos/permisos/matriz-permisos.csv.
// No lo edites a mano: cambia la matriz y ejecuta `npm run permisos`.
// Los permisos de verdad los envía GET /api/v1/ident/sesion; esto vale para lo simulado (ver docs/INTEGRACION.md).

/** Todos los permisos del catálogo aprobado (el superadministrador los tiene todos). */
export const TODOS_LOS_PERMISOS: readonly string[] = ["ident.usuarios_ver","ident.usuarios_crear","ident.usuarios_modificar","ident.usuarios_dar_baja","ident.usuarios_eliminar","ident.contrasenas_restablecer","ident.roles_asignar","ident.roles_gestionar","ident.permisos_ver","ident.permisos_gestionar","ident.auditoria_ver","ident.parametros_gestionar","ident.contenidos_gestionar","docs.documentos_ver","docs.documentos_crear","docs.documentos_modificar","docs.documentos_dar_baja","docs.documentos_eliminar","docs.mi_zona_usar","notif.mis_avisos_ver","terceros.clientes_ver","terceros.clientes_crear","terceros.clientes_modificar","terceros.clientes_dar_baja","terceros.clientes_eliminar","terceros.clientes_condiciones_modificar","terceros.proveedores_ver","terceros.proveedores_crear","terceros.proveedores_modificar","terceros.proveedores_dar_baja","terceros.proveedores_eliminar","terceros.solicitudes_ver","terceros.solicitudes_resolver","rrhh.empleados_ver","rrhh.empleados_crear","rrhh.empleados_modificar","rrhh.empleados_dar_baja","rrhh.empleados_eliminar","rrhh.horarios_ver","rrhh.horarios_gestionar","rrhh.ausencias_ver","rrhh.ausencias_gestionar","rrhh.mi_ficha_ver","rrhh.mis_ausencias_solicitar","correo.mi_buzon_usar","correo.buzon_departamento_usar","correo.externo_usar","correo.cuentas_gestionar","correo.contactos_confianza_gestionar","correo.reglas_gestionar","correo.programa_enviar","catalogo.articulos_ver","catalogo.articulos_crear","catalogo.articulos_modificar","catalogo.articulos_dar_baja","catalogo.articulos_eliminar","catalogo.impuestos_gestionar","almacen.existencias_ver","almacen.movimientos_crear","almacen.ubicaciones_gestionar","almacen.alertas_gestionar","pedidos.pedidos_ver","pedidos.pedidos_crear","pedidos.pedidos_modificar","pedidos.pedidos_dar_baja","pedidos.pedidos_eliminar","pedidos.mis_pedidos_ver","compras.pedidos_ver","compras.pedidos_crear","compras.pedidos_modificar","compras.pedidos_dar_baja","compras.pedidos_eliminar","compras.facturas_ver","compras.facturas_gestionar","compras.pagos_ver","compras.pagos_registrar","puntos.puntos_ver","puntos.puntos_crear","puntos.puntos_modificar","puntos.puntos_dar_baja","puntos.puntos_eliminar","puntos.mi_punto_gestionar","envios.envios_ver","envios.envios_crear","envios.envios_modificar","envios.envios_dar_baja","envios.envios_eliminar","envios.tarifas_gestionar","envios.devoluciones_gestionar","envios.incidencias_gestionar","envios.mis_envios_ver","envios.mis_envios_cancelar_devolver","envios.ordenes_ver","envios.ordenes_gestionar","envios.mis_envios_contratar","envios.credenciales_api_gestionar","flota.vehiculos_ver","flota.vehiculos_crear","flota.vehiculos_modificar","flota.vehiculos_dar_baja","flota.vehiculos_eliminar","flota.mantenimientos_gestionar","flota.asignaciones_gestionar","flota.mi_vehiculo_ver","reparto.rutas_ver","reparto.rutas_crear","reparto.rutas_modificar","reparto.rutas_dar_baja","reparto.rutas_eliminar","reparto.zonas_gestionar","reparto.alertas_gestionar","reparto.posiciones_ver","reparto.pruebas_entrega_ver","reparto.mis_rutas_ver","reparto.mis_entregas_registrar","reparto.mi_seguimiento_ver","facturacion.albaranes_ver","facturacion.albaranes_gestionar","facturacion.facturas_ver","facturacion.facturas_emitir","facturacion.facturas_rectificar","facturacion.pagos_ver","facturacion.pagos_registrar","facturacion.pagos_aplazados_autorizar","facturacion.reclamaciones_gestionar","facturacion.mis_facturas_ver","facturacion.mis_pagos_realizar","marketplace.comprar","marketplace.mis_productos_proponer","marketplace.productos_publicar"];

/** Catálogo con descripción y si es sensible, como GET /api/v1/ident/permisos (lo usa el simulado). */
export const CATALOGO_PERMISOS: readonly { codigo: string; modulo: string; descripcion: string | null; sensible: boolean }[] = [
  {
    "codigo": "ident.usuarios_ver",
    "modulo": "ident",
    "descripcion": "Consultar usuarios y sus perfiles",
    "sensible": false
  },
  {
    "codigo": "ident.usuarios_crear",
    "modulo": "ident",
    "descripcion": "Dar de alta usuarios (PI-68)",
    "sensible": false
  },
  {
    "codigo": "ident.usuarios_modificar",
    "modulo": "ident",
    "descripcion": "Modificar datos de usuarios",
    "sensible": false
  },
  {
    "codigo": "ident.usuarios_dar_baja",
    "modulo": "ident",
    "descripcion": "Dar de baja y reactivar usuarios (PI-98, P-13)",
    "sensible": false
  },
  {
    "codigo": "ident.usuarios_eliminar",
    "modulo": "ident",
    "descripcion": "Eliminar definitivamente usuarios (P-08)",
    "sensible": false
  },
  {
    "codigo": "ident.contrasenas_restablecer",
    "modulo": "ident",
    "descripcion": "Restablecer la contraseña de otro usuario (PI-69)",
    "sensible": true
  },
  {
    "codigo": "ident.roles_asignar",
    "modulo": "ident",
    "descripcion": "Asignar y retirar roles a usuarios, con fecha de fin opcional (P-12, P-19)",
    "sensible": false
  },
  {
    "codigo": "ident.roles_gestionar",
    "modulo": "ident",
    "descripcion": "Crear, modificar y dar de baja roles que no son de sistema (P-20)",
    "sensible": false
  },
  {
    "codigo": "ident.permisos_ver",
    "modulo": "ident",
    "descripcion": "Consultar roles, departamentos y permisos",
    "sensible": false
  },
  {
    "codigo": "ident.permisos_gestionar",
    "modulo": "ident",
    "descripcion": "Conceder y retirar permisos a roles y departamentos (RF-14, RN-17, P-04)",
    "sensible": true
  },
  {
    "codigo": "ident.auditoria_ver",
    "modulo": "ident",
    "descripcion": "Consultar y exportar la auditoría (RF-106, PI-94, P-11)",
    "sensible": true
  },
  {
    "codigo": "ident.parametros_gestionar",
    "modulo": "ident",
    "descripcion": "Cambiar los parámetros del sistema (P-07)",
    "sensible": true
  },
  {
    "codigo": "ident.contenidos_gestionar",
    "modulo": "ident",
    "descripcion": "Modificar los textos e imágenes de la aplicación, ver su historial y restaurarlos (RF-140, PI-115)",
    "sensible": false
  },
  {
    "codigo": "docs.documentos_ver",
    "modulo": "docs",
    "descripcion": "Consultar y descargar carpetas y documentos (RF-16, RN-24)",
    "sensible": false
  },
  {
    "codigo": "docs.documentos_crear",
    "modulo": "docs",
    "descripcion": "Crear carpetas y subir documentos",
    "sensible": false
  },
  {
    "codigo": "docs.documentos_modificar",
    "modulo": "docs",
    "descripcion": "Editar, renombrar, mover y versionar documentos (PI-92)",
    "sensible": false
  },
  {
    "codigo": "docs.documentos_dar_baja",
    "modulo": "docs",
    "descripcion": "Enviar a la papelera y restaurar durante una semana (PI-93)",
    "sensible": false
  },
  {
    "codigo": "docs.documentos_eliminar",
    "modulo": "docs",
    "descripcion": "Eliminar definitivamente o vaciar la papelera antes de plazo (P-08)",
    "sensible": false
  },
  {
    "codigo": "docs.mi_zona_usar",
    "modulo": "docs",
    "descripcion": "Subir y consultar sus propios archivos en la parte pública de su zona de documentos (RF-150, RN-28)",
    "sensible": false
  },
  {
    "codigo": "notif.mis_avisos_ver",
    "modulo": "notif",
    "descripcion": "Consultar y marcar como leídos sus propios avisos (PI-77)",
    "sensible": false
  },
  {
    "codigo": "terceros.clientes_ver",
    "modulo": "terceros",
    "descripcion": "Consultar clientes (RF-17)",
    "sensible": false
  },
  {
    "codigo": "terceros.clientes_crear",
    "modulo": "terceros",
    "descripcion": "Crear clientes",
    "sensible": false
  },
  {
    "codigo": "terceros.clientes_modificar",
    "modulo": "terceros",
    "descripcion": "Modificar clientes",
    "sensible": false
  },
  {
    "codigo": "terceros.clientes_dar_baja",
    "modulo": "terceros",
    "descripcion": "Dar de baja y reactivar clientes (PI-98)",
    "sensible": false
  },
  {
    "codigo": "terceros.clientes_eliminar",
    "modulo": "terceros",
    "descripcion": "Eliminar definitivamente clientes (PI-98, P-08)",
    "sensible": false
  },
  {
    "codigo": "terceros.clientes_condiciones_modificar",
    "modulo": "terceros",
    "descripcion": "Cambiar el periodo de facturación y el vencimiento de un cliente (PI-103, P-17)",
    "sensible": false
  },
  {
    "codigo": "terceros.proveedores_ver",
    "modulo": "terceros",
    "descripcion": "Consultar proveedores",
    "sensible": false
  },
  {
    "codigo": "terceros.proveedores_crear",
    "modulo": "terceros",
    "descripcion": "Crear proveedores",
    "sensible": false
  },
  {
    "codigo": "terceros.proveedores_modificar",
    "modulo": "terceros",
    "descripcion": "Modificar proveedores",
    "sensible": false
  },
  {
    "codigo": "terceros.proveedores_dar_baja",
    "modulo": "terceros",
    "descripcion": "Dar de baja y reactivar proveedores (PI-98)",
    "sensible": false
  },
  {
    "codigo": "terceros.proveedores_eliminar",
    "modulo": "terceros",
    "descripcion": "Eliminar definitivamente proveedores (PI-98, P-08)",
    "sensible": false
  },
  {
    "codigo": "terceros.solicitudes_ver",
    "modulo": "terceros",
    "descripcion": "Consultar las solicitudes de colaboración, incluido el correo de remitentes no registrados (RF-98, RN-13, RN-21)",
    "sensible": false
  },
  {
    "codigo": "terceros.solicitudes_resolver",
    "modulo": "terceros",
    "descripcion": "Responder al solicitante y aceptar o rechazar solicitudes de colaboración (RF-98, RN-13, PI-89)",
    "sensible": false
  },
  {
    "codigo": "rrhh.empleados_ver",
    "modulo": "rrhh",
    "descripcion": "Consultar fichas de empleado, contratos y nóminas archivados (RF-118, PI-101)",
    "sensible": true
  },
  {
    "codigo": "rrhh.empleados_crear",
    "modulo": "rrhh",
    "descripcion": "Crear fichas de empleado, contratos y nóminas archivados",
    "sensible": true
  },
  {
    "codigo": "rrhh.empleados_modificar",
    "modulo": "rrhh",
    "descripcion": "Modificar fichas de empleado, contratos y nóminas archivados",
    "sensible": true
  },
  {
    "codigo": "rrhh.empleados_dar_baja",
    "modulo": "rrhh",
    "descripcion": "Dar de baja y reactivar fichas de empleado, contratos y nóminas archivados (PI-98)",
    "sensible": true
  },
  {
    "codigo": "rrhh.empleados_eliminar",
    "modulo": "rrhh",
    "descripcion": "Eliminar definitivamente fichas de empleado, contratos y nóminas archivados (PI-98, P-08)",
    "sensible": true
  },
  {
    "codigo": "rrhh.horarios_ver",
    "modulo": "rrhh",
    "descripcion": "Consultar horarios y calendario de vacaciones",
    "sensible": false
  },
  {
    "codigo": "rrhh.horarios_gestionar",
    "modulo": "rrhh",
    "descripcion": "Crear y cambiar horarios",
    "sensible": false
  },
  {
    "codigo": "rrhh.ausencias_ver",
    "modulo": "rrhh",
    "descripcion": "Consultar ausencias y sus motivos",
    "sensible": true
  },
  {
    "codigo": "rrhh.ausencias_gestionar",
    "modulo": "rrhh",
    "descripcion": "Registrar y aprobar vacaciones y ausencias",
    "sensible": true
  },
  {
    "codigo": "rrhh.mi_ficha_ver",
    "modulo": "rrhh",
    "descripcion": "Consultar su propia ficha, horario y vacaciones",
    "sensible": false
  },
  {
    "codigo": "rrhh.mis_ausencias_solicitar",
    "modulo": "rrhh",
    "descripcion": "Pedir sus propias vacaciones y permisos, que aprueba administración",
    "sensible": false
  },
  {
    "codigo": "correo.mi_buzon_usar",
    "modulo": "correo",
    "descripcion": "Usar su buzón: correo con otros trabajadores y con colaboradores validados (RF-95, RF-96, RF-100, RN-19)",
    "sensible": false
  },
  {
    "codigo": "correo.buzon_departamento_usar",
    "modulo": "correo",
    "descripcion": "Leer y enviar desde el buzón de su departamento (RF-93)",
    "sensible": false
  },
  {
    "codigo": "correo.externo_usar",
    "modulo": "correo",
    "descripcion": "Escribir a contactos del círculo de confianza que no son colaboradores (RF-96, RN-20)",
    "sensible": false
  },
  {
    "codigo": "correo.cuentas_gestionar",
    "modulo": "correo",
    "descripcion": "Crear y dar de baja buzones internos y externos (PI-87)",
    "sensible": false
  },
  {
    "codigo": "correo.contactos_confianza_gestionar",
    "modulo": "correo",
    "descripcion": "Administrar el círculo de confianza (PI-87, PI-89)",
    "sensible": false
  },
  {
    "codigo": "correo.reglas_gestionar",
    "modulo": "correo",
    "descripcion": "Configurar filtros y reglas contra el spam (RF-99, PI-88)",
    "sensible": false
  },
  {
    "codigo": "correo.programa_enviar",
    "modulo": "correo",
    "descripcion": "Enviar desde su propio programa de correo por SMTP (RNF-17, RF-95)",
    "sensible": false
  },
  {
    "codigo": "catalogo.articulos_ver",
    "modulo": "catalogo",
    "descripcion": "Consultar artículos y sus proveedores",
    "sensible": false
  },
  {
    "codigo": "catalogo.articulos_crear",
    "modulo": "catalogo",
    "descripcion": "Crear artículos y sus proveedores",
    "sensible": false
  },
  {
    "codigo": "catalogo.articulos_modificar",
    "modulo": "catalogo",
    "descripcion": "Modificar artículos y sus proveedores",
    "sensible": false
  },
  {
    "codigo": "catalogo.articulos_dar_baja",
    "modulo": "catalogo",
    "descripcion": "Dar de baja y reactivar artículos y sus proveedores (PI-98)",
    "sensible": false
  },
  {
    "codigo": "catalogo.articulos_eliminar",
    "modulo": "catalogo",
    "descripcion": "Eliminar definitivamente artículos y sus proveedores (PI-98, P-08)",
    "sensible": false
  },
  {
    "codigo": "catalogo.impuestos_gestionar",
    "modulo": "catalogo",
    "descripcion": "Mantener los tipos de impuesto",
    "sensible": false
  },
  {
    "codigo": "almacen.existencias_ver",
    "modulo": "almacen",
    "descripcion": "Consultar existencias, ubicaciones y movimientos",
    "sensible": false
  },
  {
    "codigo": "almacen.movimientos_crear",
    "modulo": "almacen",
    "descripcion": "Registrar entradas, salidas y ajustes",
    "sensible": false
  },
  {
    "codigo": "almacen.ubicaciones_gestionar",
    "modulo": "almacen",
    "descripcion": "Crear y cambiar almacenes y ubicaciones",
    "sensible": false
  },
  {
    "codigo": "almacen.alertas_gestionar",
    "modulo": "almacen",
    "descripcion": "Configurar y atender alertas de existencias mínimas",
    "sensible": false
  },
  {
    "codigo": "pedidos.pedidos_ver",
    "modulo": "pedidos",
    "descripcion": "Consultar pedidos comerciales (RF-18, RN-22)",
    "sensible": false
  },
  {
    "codigo": "pedidos.pedidos_crear",
    "modulo": "pedidos",
    "descripcion": "Crear pedidos comerciales",
    "sensible": false
  },
  {
    "codigo": "pedidos.pedidos_modificar",
    "modulo": "pedidos",
    "descripcion": "Modificar pedidos comerciales",
    "sensible": false
  },
  {
    "codigo": "pedidos.pedidos_dar_baja",
    "modulo": "pedidos",
    "descripcion": "Dar de baja y reactivar pedidos comerciales (PI-98)",
    "sensible": false
  },
  {
    "codigo": "pedidos.pedidos_eliminar",
    "modulo": "pedidos",
    "descripcion": "Eliminar definitivamente pedidos comerciales (PI-98, P-08)",
    "sensible": false
  },
  {
    "codigo": "pedidos.mis_pedidos_ver",
    "modulo": "pedidos",
    "descripcion": "Consultar sus propios pedidos (RF-26, RF-70)",
    "sensible": false
  },
  {
    "codigo": "compras.pedidos_ver",
    "modulo": "compras",
    "descripcion": "Consultar pedidos de compra",
    "sensible": false
  },
  {
    "codigo": "compras.pedidos_crear",
    "modulo": "compras",
    "descripcion": "Crear pedidos de compra",
    "sensible": false
  },
  {
    "codigo": "compras.pedidos_modificar",
    "modulo": "compras",
    "descripcion": "Modificar pedidos de compra",
    "sensible": false
  },
  {
    "codigo": "compras.pedidos_dar_baja",
    "modulo": "compras",
    "descripcion": "Dar de baja y reactivar pedidos de compra (PI-98)",
    "sensible": false
  },
  {
    "codigo": "compras.pedidos_eliminar",
    "modulo": "compras",
    "descripcion": "Eliminar definitivamente pedidos de compra (PI-98, P-08)",
    "sensible": false
  },
  {
    "codigo": "compras.facturas_ver",
    "modulo": "compras",
    "descripcion": "Consultar facturas de proveedor",
    "sensible": false
  },
  {
    "codigo": "compras.facturas_gestionar",
    "modulo": "compras",
    "descripcion": "Registrar y corregir facturas de proveedor",
    "sensible": false
  },
  {
    "codigo": "compras.pagos_ver",
    "modulo": "compras",
    "descripcion": "Consultar pagos a proveedores",
    "sensible": true
  },
  {
    "codigo": "compras.pagos_registrar",
    "modulo": "compras",
    "descripcion": "Registrar pagos a proveedores",
    "sensible": true
  },
  {
    "codigo": "puntos.puntos_ver",
    "modulo": "puntos",
    "descripcion": "Consultar puntos de recogida y horarios",
    "sensible": false
  },
  {
    "codigo": "puntos.puntos_crear",
    "modulo": "puntos",
    "descripcion": "Dar de alta un comercio colaborador como punto (RN-13)",
    "sensible": false
  },
  {
    "codigo": "puntos.puntos_modificar",
    "modulo": "puntos",
    "descripcion": "Modificar datos y horarios de un punto",
    "sensible": false
  },
  {
    "codigo": "puntos.puntos_dar_baja",
    "modulo": "puntos",
    "descripcion": "Dar de baja y reactivar un punto",
    "sensible": false
  },
  {
    "codigo": "puntos.puntos_eliminar",
    "modulo": "puntos",
    "descripcion": "Eliminar definitivamente un punto (P-08)",
    "sensible": false
  },
  {
    "codigo": "puntos.mi_punto_gestionar",
    "modulo": "puntos",
    "descripcion": "Ver y registrar los paquetes de su punto: código, destinatario y estado (P-14)",
    "sensible": false
  },
  {
    "codigo": "envios.envios_ver",
    "modulo": "envios",
    "descripcion": "Consultar envíos y paquetes",
    "sensible": false
  },
  {
    "codigo": "envios.envios_crear",
    "modulo": "envios",
    "descripcion": "Crear envíos y paquetes",
    "sensible": false
  },
  {
    "codigo": "envios.envios_modificar",
    "modulo": "envios",
    "descripcion": "Modificar envíos y paquetes",
    "sensible": false
  },
  {
    "codigo": "envios.envios_dar_baja",
    "modulo": "envios",
    "descripcion": "Dar de baja y reactivar envíos y paquetes (PI-98)",
    "sensible": false
  },
  {
    "codigo": "envios.envios_eliminar",
    "modulo": "envios",
    "descripcion": "Eliminar definitivamente envíos y paquetes (PI-98, P-08)",
    "sensible": false
  },
  {
    "codigo": "envios.tarifas_gestionar",
    "modulo": "envios",
    "descripcion": "Mantener tipos de paquete y tarifas",
    "sensible": false
  },
  {
    "codigo": "envios.devoluciones_gestionar",
    "modulo": "envios",
    "descripcion": "Tramitar devoluciones y cancelaciones (RN-07, RN-08, RN-10)",
    "sensible": false
  },
  {
    "codigo": "envios.incidencias_gestionar",
    "modulo": "envios",
    "descripcion": "Registrar y resolver incidencias",
    "sensible": false
  },
  {
    "codigo": "envios.mis_envios_ver",
    "modulo": "envios",
    "descripcion": "Consultar sus propios envíos y su historial (RF-26, RF-70)",
    "sensible": false
  },
  {
    "codigo": "envios.mis_envios_cancelar_devolver",
    "modulo": "envios",
    "descripcion": "Cancelar o devolver sus propios envíos (PI-70)",
    "sensible": false
  },
  {
    "codigo": "envios.ordenes_ver",
    "modulo": "envios",
    "descripcion": "Consultar las órdenes de envío y su historial (RF-143, RL2 §4)",
    "sensible": false
  },
  {
    "codigo": "envios.ordenes_gestionar",
    "modulo": "envios",
    "descripcion": "Cambiar el estado de las órdenes de envío: admisión, transporte, ruteo y entrega (RF-143, RF-144)",
    "sensible": false
  },
  {
    "codigo": "envios.mis_envios_contratar",
    "modulo": "envios",
    "descripcion": "Contratar y pagar sus propios envíos directos (RF-145)",
    "sensible": false
  },
  {
    "codigo": "envios.credenciales_api_gestionar",
    "modulo": "envios",
    "descripcion": "Emitir y revocar las claves de la API para empresas (RF-147, PI-123)",
    "sensible": true
  },
  {
    "codigo": "flota.vehiculos_ver",
    "modulo": "flota",
    "descripcion": "Consultar vehículos y talleres",
    "sensible": false
  },
  {
    "codigo": "flota.vehiculos_crear",
    "modulo": "flota",
    "descripcion": "Crear vehículos y talleres",
    "sensible": false
  },
  {
    "codigo": "flota.vehiculos_modificar",
    "modulo": "flota",
    "descripcion": "Modificar vehículos y talleres",
    "sensible": false
  },
  {
    "codigo": "flota.vehiculos_dar_baja",
    "modulo": "flota",
    "descripcion": "Dar de baja y reactivar vehículos y talleres (PI-98)",
    "sensible": false
  },
  {
    "codigo": "flota.vehiculos_eliminar",
    "modulo": "flota",
    "descripcion": "Eliminar definitivamente vehículos y talleres (PI-98, P-08)",
    "sensible": false
  },
  {
    "codigo": "flota.mantenimientos_gestionar",
    "modulo": "flota",
    "descripcion": "Registrar mantenimientos",
    "sensible": false
  },
  {
    "codigo": "flota.asignaciones_gestionar",
    "modulo": "flota",
    "descripcion": "Asignar vehículos a repartidores (RN-01)",
    "sensible": false
  },
  {
    "codigo": "flota.mi_vehiculo_ver",
    "modulo": "flota",
    "descripcion": "Consultar el vehículo que tiene asignado",
    "sensible": false
  },
  {
    "codigo": "reparto.rutas_ver",
    "modulo": "reparto",
    "descripcion": "Consultar rutas y paradas (RN-25)",
    "sensible": false
  },
  {
    "codigo": "reparto.rutas_crear",
    "modulo": "reparto",
    "descripcion": "Crear rutas y paradas",
    "sensible": false
  },
  {
    "codigo": "reparto.rutas_modificar",
    "modulo": "reparto",
    "descripcion": "Modificar rutas y paradas",
    "sensible": false
  },
  {
    "codigo": "reparto.rutas_dar_baja",
    "modulo": "reparto",
    "descripcion": "Dar de baja y reactivar rutas y paradas (PI-98)",
    "sensible": false
  },
  {
    "codigo": "reparto.rutas_eliminar",
    "modulo": "reparto",
    "descripcion": "Eliminar definitivamente rutas y paradas (PI-98, P-08)",
    "sensible": false
  },
  {
    "codigo": "reparto.zonas_gestionar",
    "modulo": "reparto",
    "descripcion": "Mantener las zonas de reparto",
    "sensible": false
  },
  {
    "codigo": "reparto.alertas_gestionar",
    "modulo": "reparto",
    "descripcion": "Configurar y atender alertas de desviación (RN-14)",
    "sensible": false
  },
  {
    "codigo": "reparto.posiciones_ver",
    "modulo": "reparto",
    "descripcion": "Ver la posición de los repartidores en ruta",
    "sensible": true
  },
  {
    "codigo": "reparto.pruebas_entrega_ver",
    "modulo": "reparto",
    "descripcion": "Consultar DNI y firma de las entregas y la foto de las entregas fallidas (RN-02)",
    "sensible": true
  },
  {
    "codigo": "reparto.mis_rutas_ver",
    "modulo": "reparto",
    "descripcion": "Consultar sus rutas y entregas asignadas y su historial (P-15)",
    "sensible": false
  },
  {
    "codigo": "reparto.mis_entregas_registrar",
    "modulo": "reparto",
    "descripcion": "Registrar entregas, recogidas, intentos, pausas y mensajes de sus rutas (RN-15)",
    "sensible": false
  },
  {
    "codigo": "reparto.mi_seguimiento_ver",
    "modulo": "reparto",
    "descripcion": "Ver el seguimiento de su envío cuando quedan menos de siete paradas (RN-26)",
    "sensible": false
  },
  {
    "codigo": "facturacion.albaranes_ver",
    "modulo": "facturacion",
    "descripcion": "Consultar albaranes (RF-18, P-09)",
    "sensible": false
  },
  {
    "codigo": "facturacion.albaranes_gestionar",
    "modulo": "facturacion",
    "descripcion": "Crear, corregir y anular albaranes (PI-102)",
    "sensible": false
  },
  {
    "codigo": "facturacion.facturas_ver",
    "modulo": "facturacion",
    "descripcion": "Consultar facturas emitidas",
    "sensible": false
  },
  {
    "codigo": "facturacion.facturas_emitir",
    "modulo": "facturacion",
    "descripcion": "Emitir facturas y agrupar albaranes (RN-23)",
    "sensible": false
  },
  {
    "codigo": "facturacion.facturas_rectificar",
    "modulo": "facturacion",
    "descripcion": "Anular o rectificar facturas emitidas",
    "sensible": false
  },
  {
    "codigo": "facturacion.pagos_ver",
    "modulo": "facturacion",
    "descripcion": "Consultar cobros y saldos de clientes",
    "sensible": true
  },
  {
    "codigo": "facturacion.pagos_registrar",
    "modulo": "facturacion",
    "descripcion": "Registrar cobros y aplicarlos a facturas",
    "sensible": true
  },
  {
    "codigo": "facturacion.pagos_aplazados_autorizar",
    "modulo": "facturacion",
    "descripcion": "Autorizar pagos aplazados (RN-12, PI-64, P-17)",
    "sensible": false
  },
  {
    "codigo": "facturacion.reclamaciones_gestionar",
    "modulo": "facturacion",
    "descripcion": "Registrar y seguir reclamaciones de cobro",
    "sensible": false
  },
  {
    "codigo": "facturacion.mis_facturas_ver",
    "modulo": "facturacion",
    "descripcion": "Consultar y descargar sus propias facturas (RF-26)",
    "sensible": false
  },
  {
    "codigo": "facturacion.mis_pagos_realizar",
    "modulo": "facturacion",
    "descripcion": "Pagar sus propias facturas y envíos",
    "sensible": false
  },
  {
    "codigo": "marketplace.comprar",
    "modulo": "marketplace",
    "descripcion": "Confirmar compras en el Marketplace y consultar las suyas (RF-142, RF-143, RF-144)",
    "sensible": false
  },
  {
    "codigo": "marketplace.mis_productos_proponer",
    "modulo": "marketplace",
    "descripcion": "Proponer productos propios para vender en el Marketplace y seguir su revisión (RF-146)",
    "sensible": false
  },
  {
    "codigo": "marketplace.productos_publicar",
    "modulo": "marketplace",
    "descripcion": "Revisar, publicar, rechazar y retirar los productos que proponen los clientes (RF-146)",
    "sensible": false
  }
];

/** Permisos de cada rol según la matriz (cualquier alcance: todos, su departamento o lo suyo). */
export const PERMISOS_POR_ROL: Readonly<Record<string, readonly string[]>> = {
  "ADMIN": [
    "ident.usuarios_ver",
    "ident.usuarios_crear",
    "ident.usuarios_modificar",
    "ident.usuarios_dar_baja",
    "ident.usuarios_eliminar",
    "ident.contrasenas_restablecer",
    "ident.roles_asignar",
    "ident.roles_gestionar",
    "ident.permisos_ver",
    "ident.permisos_gestionar",
    "ident.auditoria_ver",
    "ident.contenidos_gestionar",
    "docs.documentos_ver",
    "docs.documentos_crear",
    "docs.documentos_modificar",
    "docs.documentos_dar_baja",
    "docs.documentos_eliminar",
    "notif.mis_avisos_ver",
    "terceros.clientes_ver",
    "terceros.clientes_crear",
    "terceros.clientes_modificar",
    "terceros.clientes_dar_baja",
    "terceros.clientes_eliminar",
    "terceros.clientes_condiciones_modificar",
    "terceros.proveedores_ver",
    "terceros.proveedores_crear",
    "terceros.proveedores_modificar",
    "terceros.proveedores_dar_baja",
    "terceros.proveedores_eliminar",
    "terceros.solicitudes_ver",
    "terceros.solicitudes_resolver",
    "rrhh.empleados_ver",
    "rrhh.empleados_crear",
    "rrhh.empleados_modificar",
    "rrhh.empleados_dar_baja",
    "rrhh.empleados_eliminar",
    "rrhh.horarios_ver",
    "rrhh.horarios_gestionar",
    "rrhh.ausencias_ver",
    "rrhh.ausencias_gestionar",
    "rrhh.mi_ficha_ver",
    "rrhh.mis_ausencias_solicitar",
    "correo.mi_buzon_usar",
    "correo.buzon_departamento_usar",
    "correo.externo_usar",
    "correo.cuentas_gestionar",
    "correo.contactos_confianza_gestionar",
    "correo.reglas_gestionar",
    "correo.programa_enviar",
    "catalogo.articulos_ver",
    "catalogo.articulos_crear",
    "catalogo.articulos_modificar",
    "catalogo.articulos_dar_baja",
    "catalogo.articulos_eliminar",
    "catalogo.impuestos_gestionar",
    "almacen.existencias_ver",
    "almacen.movimientos_crear",
    "almacen.ubicaciones_gestionar",
    "almacen.alertas_gestionar",
    "pedidos.pedidos_ver",
    "pedidos.pedidos_crear",
    "pedidos.pedidos_modificar",
    "pedidos.pedidos_dar_baja",
    "pedidos.pedidos_eliminar",
    "compras.pedidos_ver",
    "compras.pedidos_crear",
    "compras.pedidos_modificar",
    "compras.pedidos_dar_baja",
    "compras.pedidos_eliminar",
    "compras.facturas_ver",
    "compras.facturas_gestionar",
    "compras.pagos_ver",
    "compras.pagos_registrar",
    "puntos.puntos_ver",
    "puntos.puntos_crear",
    "puntos.puntos_modificar",
    "puntos.puntos_dar_baja",
    "puntos.puntos_eliminar",
    "envios.envios_ver",
    "envios.envios_crear",
    "envios.envios_modificar",
    "envios.envios_dar_baja",
    "envios.envios_eliminar",
    "envios.tarifas_gestionar",
    "envios.devoluciones_gestionar",
    "envios.incidencias_gestionar",
    "envios.ordenes_ver",
    "envios.ordenes_gestionar",
    "envios.credenciales_api_gestionar",
    "flota.vehiculos_ver",
    "flota.vehiculos_crear",
    "flota.vehiculos_modificar",
    "flota.vehiculos_dar_baja",
    "flota.vehiculos_eliminar",
    "flota.mantenimientos_gestionar",
    "flota.asignaciones_gestionar",
    "reparto.rutas_ver",
    "reparto.rutas_crear",
    "reparto.rutas_modificar",
    "reparto.rutas_dar_baja",
    "reparto.rutas_eliminar",
    "reparto.zonas_gestionar",
    "reparto.alertas_gestionar",
    "reparto.posiciones_ver",
    "reparto.pruebas_entrega_ver",
    "facturacion.albaranes_ver",
    "facturacion.albaranes_gestionar",
    "facturacion.facturas_ver",
    "facturacion.facturas_emitir",
    "facturacion.facturas_rectificar",
    "facturacion.pagos_ver",
    "facturacion.pagos_registrar",
    "facturacion.pagos_aplazados_autorizar",
    "facturacion.reclamaciones_gestionar",
    "marketplace.productos_publicar"
  ],
  "ADMINISTRATIVO": [
    "ident.usuarios_ver",
    "docs.documentos_ver",
    "docs.documentos_crear",
    "docs.documentos_modificar",
    "docs.documentos_dar_baja",
    "notif.mis_avisos_ver",
    "terceros.clientes_ver",
    "terceros.clientes_crear",
    "terceros.clientes_modificar",
    "terceros.clientes_dar_baja",
    "terceros.proveedores_ver",
    "rrhh.mi_ficha_ver",
    "rrhh.mis_ausencias_solicitar",
    "correo.mi_buzon_usar",
    "correo.buzon_departamento_usar",
    "catalogo.articulos_ver",
    "pedidos.pedidos_ver",
    "puntos.puntos_ver",
    "envios.envios_ver",
    "facturacion.albaranes_ver",
    "facturacion.facturas_ver"
  ],
  "JEFE_DEPTO": [
    "ident.usuarios_ver",
    "ident.usuarios_crear",
    "ident.usuarios_modificar",
    "ident.roles_asignar",
    "ident.permisos_ver",
    "docs.documentos_ver",
    "docs.documentos_crear",
    "docs.documentos_modificar",
    "docs.documentos_dar_baja",
    "docs.documentos_eliminar",
    "notif.mis_avisos_ver",
    "terceros.clientes_ver",
    "terceros.clientes_crear",
    "terceros.clientes_modificar",
    "terceros.clientes_dar_baja",
    "terceros.clientes_eliminar",
    "terceros.clientes_condiciones_modificar",
    "terceros.proveedores_ver",
    "terceros.proveedores_crear",
    "terceros.proveedores_modificar",
    "terceros.proveedores_dar_baja",
    "terceros.proveedores_eliminar",
    "terceros.solicitudes_ver",
    "terceros.solicitudes_resolver",
    "rrhh.horarios_ver",
    "rrhh.horarios_gestionar",
    "rrhh.mi_ficha_ver",
    "rrhh.mis_ausencias_solicitar",
    "correo.mi_buzon_usar",
    "correo.buzon_departamento_usar",
    "correo.externo_usar",
    "correo.contactos_confianza_gestionar",
    "correo.programa_enviar",
    "catalogo.articulos_ver",
    "catalogo.articulos_crear",
    "catalogo.articulos_modificar",
    "catalogo.articulos_dar_baja",
    "catalogo.articulos_eliminar",
    "catalogo.impuestos_gestionar",
    "almacen.existencias_ver",
    "almacen.movimientos_crear",
    "almacen.ubicaciones_gestionar",
    "almacen.alertas_gestionar",
    "pedidos.pedidos_ver",
    "pedidos.pedidos_crear",
    "pedidos.pedidos_modificar",
    "pedidos.pedidos_dar_baja",
    "pedidos.pedidos_eliminar",
    "compras.pedidos_ver",
    "compras.pedidos_crear",
    "compras.pedidos_modificar",
    "compras.pedidos_dar_baja",
    "compras.pedidos_eliminar",
    "compras.facturas_ver",
    "compras.facturas_gestionar",
    "compras.pagos_ver",
    "compras.pagos_registrar",
    "puntos.puntos_ver",
    "puntos.puntos_modificar",
    "puntos.puntos_eliminar",
    "envios.envios_ver",
    "envios.envios_crear",
    "envios.envios_modificar",
    "envios.envios_dar_baja",
    "envios.envios_eliminar",
    "envios.tarifas_gestionar",
    "envios.devoluciones_gestionar",
    "envios.incidencias_gestionar",
    "envios.ordenes_ver",
    "envios.ordenes_gestionar",
    "envios.credenciales_api_gestionar",
    "flota.vehiculos_ver",
    "flota.vehiculos_crear",
    "flota.vehiculos_modificar",
    "flota.vehiculos_dar_baja",
    "flota.vehiculos_eliminar",
    "flota.mantenimientos_gestionar",
    "flota.asignaciones_gestionar",
    "reparto.rutas_ver",
    "reparto.rutas_crear",
    "reparto.rutas_modificar",
    "reparto.rutas_dar_baja",
    "reparto.rutas_eliminar",
    "reparto.zonas_gestionar",
    "reparto.alertas_gestionar",
    "reparto.posiciones_ver",
    "reparto.pruebas_entrega_ver",
    "facturacion.albaranes_ver",
    "facturacion.albaranes_gestionar",
    "facturacion.facturas_ver",
    "facturacion.facturas_emitir",
    "facturacion.facturas_rectificar",
    "facturacion.pagos_ver",
    "facturacion.pagos_registrar",
    "facturacion.pagos_aplazados_autorizar",
    "facturacion.reclamaciones_gestionar"
  ],
  "COMPRAS": [
    "docs.documentos_ver",
    "docs.documentos_crear",
    "docs.documentos_modificar",
    "docs.documentos_dar_baja",
    "notif.mis_avisos_ver",
    "terceros.proveedores_ver",
    "terceros.proveedores_crear",
    "terceros.proveedores_modificar",
    "terceros.proveedores_dar_baja",
    "rrhh.mi_ficha_ver",
    "rrhh.mis_ausencias_solicitar",
    "correo.mi_buzon_usar",
    "correo.buzon_departamento_usar",
    "catalogo.articulos_ver",
    "catalogo.articulos_crear",
    "catalogo.articulos_modificar",
    "catalogo.articulos_dar_baja",
    "almacen.existencias_ver",
    "pedidos.pedidos_ver",
    "compras.pedidos_ver",
    "compras.pedidos_crear",
    "compras.pedidos_modificar",
    "compras.pedidos_dar_baja",
    "compras.facturas_ver"
  ],
  "VENTAS": [
    "docs.documentos_ver",
    "docs.documentos_crear",
    "docs.documentos_modificar",
    "docs.documentos_dar_baja",
    "notif.mis_avisos_ver",
    "terceros.clientes_ver",
    "terceros.clientes_crear",
    "terceros.clientes_modificar",
    "terceros.clientes_dar_baja",
    "rrhh.mi_ficha_ver",
    "rrhh.mis_ausencias_solicitar",
    "correo.mi_buzon_usar",
    "correo.buzon_departamento_usar",
    "catalogo.articulos_ver",
    "almacen.existencias_ver",
    "pedidos.pedidos_ver",
    "pedidos.pedidos_crear",
    "pedidos.pedidos_modificar",
    "pedidos.pedidos_dar_baja",
    "puntos.puntos_ver",
    "envios.envios_ver",
    "facturacion.albaranes_ver"
  ],
  "CONTABILIDAD": [
    "docs.documentos_ver",
    "docs.documentos_crear",
    "docs.documentos_modificar",
    "docs.documentos_dar_baja",
    "notif.mis_avisos_ver",
    "terceros.clientes_ver",
    "terceros.proveedores_ver",
    "rrhh.mi_ficha_ver",
    "rrhh.mis_ausencias_solicitar",
    "correo.mi_buzon_usar",
    "correo.buzon_departamento_usar",
    "catalogo.articulos_ver",
    "catalogo.impuestos_gestionar",
    "almacen.existencias_ver",
    "pedidos.pedidos_ver",
    "compras.pedidos_ver",
    "compras.facturas_ver",
    "compras.facturas_gestionar",
    "compras.pagos_ver",
    "compras.pagos_registrar",
    "envios.envios_ver",
    "facturacion.albaranes_ver",
    "facturacion.albaranes_gestionar",
    "facturacion.facturas_ver",
    "facturacion.facturas_emitir",
    "facturacion.facturas_rectificar",
    "facturacion.pagos_ver",
    "facturacion.pagos_registrar",
    "facturacion.reclamaciones_gestionar"
  ],
  "LOGISTICA": [
    "docs.documentos_ver",
    "docs.documentos_crear",
    "docs.documentos_modificar",
    "docs.documentos_dar_baja",
    "notif.mis_avisos_ver",
    "terceros.clientes_ver",
    "rrhh.mi_ficha_ver",
    "rrhh.mis_ausencias_solicitar",
    "correo.mi_buzon_usar",
    "correo.buzon_departamento_usar",
    "catalogo.articulos_ver",
    "almacen.existencias_ver",
    "pedidos.pedidos_ver",
    "puntos.puntos_ver",
    "puntos.puntos_modificar",
    "envios.envios_ver",
    "envios.envios_crear",
    "envios.envios_modificar",
    "envios.envios_dar_baja",
    "envios.devoluciones_gestionar",
    "envios.incidencias_gestionar",
    "envios.ordenes_ver",
    "envios.ordenes_gestionar",
    "flota.vehiculos_ver",
    "flota.vehiculos_crear",
    "flota.vehiculos_modificar",
    "flota.vehiculos_dar_baja",
    "flota.mantenimientos_gestionar",
    "flota.asignaciones_gestionar",
    "reparto.rutas_ver",
    "reparto.rutas_crear",
    "reparto.rutas_modificar",
    "reparto.rutas_dar_baja",
    "reparto.alertas_gestionar",
    "reparto.posiciones_ver"
  ],
  "ALMACEN": [
    "docs.documentos_ver",
    "docs.documentos_crear",
    "docs.documentos_modificar",
    "docs.documentos_dar_baja",
    "notif.mis_avisos_ver",
    "terceros.proveedores_ver",
    "rrhh.mi_ficha_ver",
    "rrhh.mis_ausencias_solicitar",
    "correo.mi_buzon_usar",
    "correo.buzon_departamento_usar",
    "catalogo.articulos_ver",
    "almacen.existencias_ver",
    "almacen.movimientos_crear",
    "almacen.alertas_gestionar",
    "pedidos.pedidos_ver",
    "compras.pedidos_ver",
    "puntos.puntos_ver",
    "envios.envios_ver",
    "envios.incidencias_gestionar",
    "envios.ordenes_ver",
    "envios.ordenes_gestionar",
    "facturacion.albaranes_ver"
  ],
  "REPARTIDOR": [
    "notif.mis_avisos_ver",
    "rrhh.mi_ficha_ver",
    "rrhh.mis_ausencias_solicitar",
    "correo.mi_buzon_usar",
    "flota.mi_vehiculo_ver",
    "reparto.mis_rutas_ver",
    "reparto.mis_entregas_registrar"
  ],
  "CLIENTE": [
    "docs.mi_zona_usar",
    "notif.mis_avisos_ver",
    "pedidos.mis_pedidos_ver",
    "envios.mis_envios_ver",
    "envios.mis_envios_cancelar_devolver",
    "envios.mis_envios_contratar",
    "reparto.mi_seguimiento_ver",
    "facturacion.mis_facturas_ver",
    "facturacion.mis_pagos_realizar",
    "marketplace.comprar",
    "marketplace.mis_productos_proponer"
  ],
  "COMERCIO": [
    "notif.mis_avisos_ver",
    "puntos.mi_punto_gestionar"
  ]
};
