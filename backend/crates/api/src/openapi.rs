//! Contrato OpenAPI generado desde el código (ADR-0003).

use utoipa::openapi::security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::almacen;
use crate::catalogo;
use crate::correo;
use crate::error::Problema;
use crate::estado::InfoModulo;
use crate::ident;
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
        almacen::fijar_umbral
    ),
    components(schemas(RespuestaSalud, InfoModulo, Problema)),
    modifiers(&Seguridad),
    tags(
        (name = "nucleo", description = "Estado del servidor y de los módulos"),
        (name = "ident", description = "Sesión, contraseñas, usuarios, roles, permisos, auditoría y parámetros (propuesta, ADR-0010)"),
        (name = "terceros", description = "Clientes, proveedores y solicitudes de colaboración (propuesta, ADR-0010)"),
        (name = "correo", description = "Correo corporativo y mensajería interna: el buzón de cada trabajador (propuesta, ADR-0010)"),
        (name = "catalogo", description = "Catálogo de artículos: fichas, proveedores de cada artículo y tipos de impuesto (propuesta, ADR-0010)"),
        (name = "almacen", description = "Almacenes y ubicaciones, existencias, movimientos y alertas de existencias bajas (propuesta, ADR-0010)")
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
