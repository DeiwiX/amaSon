//! Contrato OpenAPI generado desde el código (ADR-0003).

use utoipa::openapi::security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::almacen;
use crate::catalogo;
use crate::contenidos;
use crate::correo;
use crate::docs;
use crate::envios;
use crate::envios_api_empresas;
use crate::envios_particulares;
use crate::error::Problema;
use crate::estado::InfoModulo;
use crate::eventos;
use crate::ident;
use crate::marketplace;
use crate::marketplace_vendedores;
use crate::notif;
use crate::pedidos;
use crate::puntos;
use crate::rrhh;
use crate::rutas::{self, RespuestaSalud};
use crate::terceros;

/// Declara las dos formas de enviar la sesión (ADR-0009).
struct Seguridad;

impl Modify for Seguridad {
    fn modify(&self, doc: &mut utoipa::openapi::OpenApi) {
        let componentes = doc.components.get_or_insert_with(Default::default);
        componentes.add_security_scheme(
            "sesion_cookie",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::with_description(
                ident::COOKIE_SESION,
                "Sesión web: cookie HttpOnly que fija POST /api/v1/ident/sesion.",
            ))),
        );
        componentes.add_security_scheme(
            "token_bearer",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .description(Some(
                        "Sesión de la aplicación: token devuelto al iniciar o renovar la sesión.",
                    ))
                    .build(),
            ),
        );
        componentes.add_security_scheme(
            "clave_api",
            SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::with_description(
                "X-Api-Key",
                "API de Logística para empresas [PROPUESTA · RL2]: clave que emite Logística \
                 (POST /api/v1/envios/credenciales-api). Solo en la red local (RNF-18).",
            ))),
        );
    }
}

/// Documento OpenAPI de la API v1. Cada módulo añade aquí sus rutas y esquemas.
///
/// Incluye las rutas de todos los módulos compilados; en un servidor concreto solo responden las
/// de los módulos activos.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "API de amaSón",
        description = "API REST del ERP de amaSón. Errores en formato RFC 9457 (Problema).",
        version = "1.0.0"
    ),
    paths(
        rutas::salud,
        rutas::modulos,
        eventos::abrir_canal,
        ident::iniciar_sesion,
        ident::sesion_actual,
        ident::cerrar_sesion,
        ident::renovar_sesion,
        ident::cambiar_contrasena,
        ident::crear_usuario,
        ident::restablecer_contrasena,
        ident::listar_usuarios,
        ident::modificar_usuario,
        ident::eliminar_usuario,
        ident::dar_de_baja_usuario,
        ident::reactivar_usuario,
        ident::asignar_rol,
        ident::retirar_rol,
        ident::listar_roles,
        ident::crear_rol,
        ident::modificar_rol,
        ident::dar_de_baja_rol,
        ident::reactivar_rol,
        ident::listar_permisos_de_rol,
        ident::conceder_permiso,
        ident::retirar_permiso,
        ident::listar_departamentos,
        ident::listar_permisos,
        ident::consultar_auditoria,
        ident::listar_parametros,
        ident::cambiar_parametro,
        docs::listar_carpetas,
        docs::crear_carpeta,
        docs::consultar_carpeta,
        docs::modificar_carpeta,
        docs::enviar_carpeta_a_papelera,
        docs::restaurar_carpeta,
        docs::eliminar_carpeta,
        docs::listar_documentos,
        docs::subir_documento,
        docs::consultar_documento,
        docs::descargar_documento,
        docs::subir_version,
        docs::modificar_documento,
        docs::enviar_documento_a_papelera,
        docs::restaurar_documento,
        docs::eliminar_documento,
        docs::vincular_documento,
        docs::desvincular_documento,
        docs::consultar_papelera,
        docs::vaciar_papelera,
        terceros::listar_clientes,
        terceros::crear_cliente,
        terceros::consultar_cliente,
        terceros::modificar_cliente,
        terceros::dar_de_baja_cliente,
        terceros::reactivar_cliente,
        terceros::listar_proveedores,
        terceros::crear_proveedor,
        terceros::consultar_proveedor,
        terceros::modificar_proveedor,
        terceros::dar_de_baja_proveedor,
        terceros::reactivar_proveedor,
        terceros::listar_solicitudes,
        terceros::consultar_solicitud,
        terceros::responder_solicitud,
        terceros::aprobar_solicitud,
        terceros::rechazar_solicitud,
        puntos::listar_puntos,
        puntos::crear_punto,
        puntos::consultar_punto,
        puntos::modificar_punto,
        puntos::dar_de_baja_punto,
        puntos::reactivar_punto,
        puntos::activar_punto,
        puntos::desactivar_punto,
        puntos::vincular_cuenta,
        puntos::desvincular_cuenta,
        puntos::eliminar_punto,
        puntos::mi_punto,
        puntos::puntos_disponibles,
        contenidos::obtener_contenidos,
        contenidos::obtener_imagen,
        contenidos::registrar_fallos,
        contenidos::listar_pantallas,
        contenidos::listar_textos,
        contenidos::listar_imagenes,
        contenidos::modificar_texto,
        contenidos::sustituir_imagen,
        contenidos::cambiar_texto_alternativo,
        contenidos::consultar_historial,
        contenidos::obtener_imagen_de_version,
        contenidos::restaurar_version,
        correo::recibir_correo_externo,
        correo::consultar_buzon,
        correo::buscar_destinatarios,
        correo::listar_mensajes,
        correo::enviar_mensaje,
        correo::leer_mensaje,
        correo::consultar_hilo,
        correo::marcar_mensaje,
        correo::enviar_a_papelera,
        correo::restaurar_mensaje,
        correo::mover_mensaje,
        correo::totales_por_carpeta,
        correo::crear_borrador,
        correo::modificar_borrador,
        correo::enviar_borrador,
        correo::listar_reglas,
        correo::crear_regla,
        correo::modificar_regla,
        correo::borrar_regla,
        correo::listar_buzones,
        correo::crear_buzon,
        correo::cambiar_estado_buzon,
        correo::adjuntar,
        correo::quitar_adjunto,
        correo::descargar_adjunto,
        notif::listar_avisos,
        notif::consultar_resumen,
        notif::consultar_aviso,
        notif::marcar_leido,
        notif::marcar_todos_leidos,
        notif::confirmar_aviso,
        catalogo::listar_articulos,
        catalogo::crear_articulo,
        catalogo::consultar_articulo,
        catalogo::modificar_articulo,
        catalogo::dar_de_baja_articulo,
        catalogo::reactivar_articulo,
        catalogo::eliminar_articulo,
        catalogo::anadir_proveedor_de_articulo,
        catalogo::modificar_proveedor_de_articulo,
        catalogo::quitar_proveedor_de_articulo,
        catalogo::listar_impuestos,
        catalogo::crear_impuesto,
        catalogo::modificar_impuesto,
        pedidos::listar_pedidos,
        pedidos::crear_pedido,
        pedidos::consultar_pedido,
        pedidos::modificar_pedido,
        pedidos::cambiar_estado_pedido,
        pedidos::cancelar_pedido,
        pedidos::reactivar_pedido,
        pedidos::eliminar_pedido,
        pedidos::listar_mis_pedidos,
        pedidos::consultar_mi_pedido,
        marketplace::listar_escaparate,
        marketplace::consultar_articulo,
        marketplace::comprar,
        marketplace::listar_mis_compras,
        marketplace_vendedores::solicitar_alta_vendedor,
        marketplace_vendedores::listar_vendedores,
        marketplace_vendedores::consultar_vendedor,
        marketplace_vendedores::resolver_vendedor,
        marketplace_vendedores::mis_ofertas,
        marketplace_vendedores::publicar_oferta,
        marketplace_vendedores::retirar_oferta,
        marketplace_vendedores::mis_ventas,
        marketplace_vendedores::ofertas_de_articulo,
        marketplace_vendedores::comprar_ofertas,
        marketplace_vendedores::valorar_compra,
        almacen::listar_almacenes,
        almacen::crear_almacen,
        almacen::consultar_almacen,
        almacen::modificar_almacen,
        almacen::dar_de_baja_almacen,
        almacen::reactivar_almacen,
        almacen::crear_ubicacion,
        almacen::modificar_ubicacion,
        almacen::eliminar_ubicacion,
        almacen::listar_existencias,
        almacen::listar_movimientos,
        almacen::registrar_movimiento,
        almacen::listar_alertas,
        almacen::atender_alerta,
        almacen::fijar_umbral,
        envios::listar_ordenes,
        envios::consultar_orden,
        envios::cambiar_estado_orden,
        envios::seguimiento_publico,
        envios_particulares::tipos_paquete,
        envios_particulares::cotizar,
        envios_particulares::contratar_envio,
        envios_particulares::mis_envios,
        envios_particulares::mi_envio,
        envios_particulares::pagar_mi_envio,
        envios_particulares::listar_envios,
        envios_particulares::consultar_envio,
        envios_particulares::cambiar_estado_envio,
        envios_particulares::listar_tarifas,
        envios_particulares::crear_tarifa,
        envios_particulares::cerrar_tarifa,
        envios_api_empresas::listar_credenciales,
        envios_api_empresas::emitir_credencial,
        envios_api_empresas::revocar_credencial,
        envios_api_empresas::contratar_envio_externo,
        envios_api_empresas::listar_envios_externo,
        envios_api_empresas::consultar_envio_externo,
        envios_particulares::seguimiento_envio,
        rrhh::listar_empleados,
        rrhh::crear_empleado,
        rrhh::consultar_empleado,
        rrhh::modificar_empleado,
        rrhh::dar_de_baja_empleado,
        rrhh::reactivar_empleado,
        rrhh::eliminar_empleado,
        rrhh::consultar_horario,
        rrhh::cambiar_horario,
        rrhh::listar_horarios,
        rrhh::calendario,
        rrhh::listar_ausencias,
        rrhh::registrar_ausencia,
        rrhh::anular_ausencia,
        rrhh::aprobar_ausencia,
        rrhh::rechazar_ausencia,
        rrhh::listar_documentos,
        rrhh::archivar_documento,
        rrhh::descargar_documento,
        rrhh::mi_ficha,
        rrhh::solicitar_ausencia,
        rrhh::retirar_solicitud
    ),
    components(schemas(RespuestaSalud, InfoModulo, Problema, contenidos::ImagenContenido, eventos::MensajeEvento)),
    modifiers(&Seguridad),
    tags(
        (name = "nucleo", description = "Estado del servidor y de los módulos, y canal de eventos en tiempo real (WebSocket)"),
        (name = "ident", description = "Sesión, contraseñas, usuarios, roles, permisos, auditoría y parámetros (propuesta, ADR-0010)"),
        (name = "docs", description = "Gestión documental: carpetas por departamento, documentos con versiones, vínculos, búsqueda y papelera (propuesta, ADR-0010)"),
        (name = "terceros", description = "Clientes, proveedores y solicitudes de colaboración (propuesta, ADR-0010)"),
        (name = "contenidos", description = "Textos e imágenes de la aplicación guardados en la base de datos: lectura pública y gestión con historial (RF-139, RF-140, RN-27; propuesta, ADR-0010)"),
        (name = "puntos", description = "Puntos físicos de recogida: comercios colaboradores y sus horarios (propuesta, ADR-0010)"),
        (name = "correo", description = "Correo corporativo y mensajería interna: el buzón de cada trabajador (propuesta, ADR-0010)"),
        (name = "notif", description = "Avisos del propio ERP a cada usuario: cambios de estado, cancelaciones, cambios de ruta y alertas (propuesta, ADR-0010)"),
        (name = "catalogo", description = "Catálogo de artículos: fichas, proveedores de cada artículo y tipos de impuesto (propuesta, ADR-0010)"),
        (name = "pedidos", description = "Pedidos comerciales desde la gestión y pedidos propios del panel del cliente (propuesta, ADR-0010)"),
        (name = "almacen", description = "Almacenes y ubicaciones, existencias, movimientos y alertas de existencias bajas (propuesta, ADR-0010)"),
        (name = "envios", description = "Órdenes de envío de Logística, envíos directos (cotizar, contratar, bandeja), tarifas, API para empresas con clave y seguimiento público [PROPUESTA · RL2] (propuesta, ADR-0010)"),
        (name = "marketplace", description = "Escaparate público, compras del cliente y vendedores externos (ofertas, comisiones y valoraciones) en el Marketplace [PROPUESTA · RL2] (propuesta, ADR-0010)"),
        (name = "rrhh", description = "Recursos humanos: fichas de empleado, horarios, vacaciones y ausencias, y contratos y nóminas archivados [PROVISIONAL · PI-112] (propuesta, ADR-0010)")
    )
)]
pub struct DocApi;

/// Devuelve el contrato en JSON legible, tal como se guarda en `backend/openapi/openapi.json`.
pub fn json() -> String {
    let mut texto = DocApi::openapi()
        .to_pretty_json()
        .unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"));
    texto.push('\n');
    texto
}
