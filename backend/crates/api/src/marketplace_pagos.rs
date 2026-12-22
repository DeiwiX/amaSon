//! Pago de una compra del Marketplace en el entorno de pruebas de Redsys (RF-124, PI-59)
//! **[PROVISIONAL · PI-112]**. No mueve dinero y ningún dato de tarjeta pasa por amaSón.
//!
//! La aplicación prepara el pago y abre `…/pasarela` en otra ventana, que manda al cliente a
//! Redsys. Al terminar, Redsys lo devuelve a `/pagos/vuelta` con el resultado firmado y ahí se
//! crea el pedido; mientras, la aplicación pregunta por el estado. Así funciona igual en la web, en
//! el escritorio y en el móvil, y la compra no se pierde si el cliente cierra la aplicación.
//! Las reglas están en [`marketplace::pagos`] y la firma en [`marketplace::redsys`].

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, handler::Handler, middleware};
use marketplace::redsys;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};
use crate::marketplace::{
    CompraConfirmadaApi, PeticionCompra, leer_compra, nueva_compra, servicio,
};
use crate::red_local::solo_red_local;

/// Rutas del pago, relativas a `/api/v1/marketplace`. Las dos que abre el navegador no llevan
/// sesión y solo responden en la red local (RNF-18).
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let lecturas = middleware::from_fn_with_state(limites.marketplace.clone(), limitar);
    let compras = middleware::from_fn_with_state(limites.marketplace_compras.clone(), limitar);
    let navegador = Router::new()
        .route(
            "/pagos/{referencia}/pasarela",
            get(abrir_pasarela.layer(lecturas.clone())),
        )
        .route(
            "/pagos/vuelta",
            get(vuelta_de_redsys.layer(lecturas.clone())),
        )
        .route_layer(middleware::from_fn(solo_red_local));
    Router::new()
        .merge(navegador)
        .route("/pasarela", get(consultar_pasarela.layer(lecturas.clone())))
        .route("/pagos", post(iniciar_pago.layer(compras)))
        .route("/pagos/{referencia}", get(consultar_pago.layer(lecturas)))
}

/// Pasarela de pago disponible.
#[derive(Debug, Serialize, ToSchema)]
pub struct PasarelaApi {
    /// Si la tarjeta se paga en el entorno de pruebas de Redsys (parámetro
    /// `marketplace.redsys_pruebas`). Si no, el pago es simulado con `POST /marketplace/compras`.
    pub redsys: bool,
}

/// Pago preparado.
#[derive(Debug, Serialize, ToSchema)]
pub struct PagoIniciadoApi {
    #[schema(example = "4821K7QPX2MD")]
    pub referencia: String,
    /// Página que hay que abrir en el navegador para pagar, relativa a `/api/v1`.
    #[schema(example = "/marketplace/pagos/4821K7QPX2MD/pasarela")]
    pub url: String,
}

/// Cómo va un pago.
#[derive(Debug, Serialize, ToSchema)]
pub struct PagoMarketplaceApi {
    /// `pendiente`, `pagado`, `denegado` o `sin_pedido` (Redsys aceptó el pago, pero la compra ya
    /// no se pudo registrar).
    #[schema(example = "pagado")]
    pub estado: String,
    /// Por qué no hay pedido, si está `sin_pedido`.
    pub motivo: Option<String>,
    /// La compra, si está `pagado`.
    pub compra: Option<CompraConfirmadaApi>,
}

/// Dice si el pago con tarjeta pasa por el entorno de pruebas de Redsys (PI-59).
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/pasarela",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Pasarela disponible", body = PasarelaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP; `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn consultar_pasarela(
    State(estado): State<EstadoApp>,
    _actual: SesionActual,
) -> Result<Json<PasarelaApi>, ErrorApi> {
    Ok(Json(PasarelaApi {
        redsys: servicio(&estado).redsys_activo().await?,
    }))
}

/// Prepara el pago de una compra en el entorno de pruebas de Redsys (permiso
/// `marketplace.comprar`; RF-124, PI-59) **[PROVISIONAL · PI-112]**. Comprueba la compra igual que
/// `POST /marketplace/compras`, pero no crea el pedido ni reserva unidades hasta que se paga.
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/pagos",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionCompra,
    responses(
        (status = 201, description = "Pago preparado: hay que abrir `url` en el navegador", body = PagoIniciadoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Redsys está desactivado, la cuenta no tiene ficha de cliente o falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Carrito, existencias o dirección no válidos; `campo` dice cuál", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP; comparte cupo con las compras", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn iniciar_pago(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionCompra>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (lineas, direccion_entrega_id) = leer_compra(&peticion)?;
    let guardada = serde_json::to_string(&peticion)
        .map_err(|e| ErrorApi(ErrorNucleo::Interno(format!("compra en JSON: {e}"))))?;
    let referencia = servicio(&estado)
        .iniciar_pago(
            &actual.sesion.sujeto,
            &nueva_compra(&peticion, &lineas, direccion_entrega_id),
            &guardada,
        )
        .await?;
    let cuerpo = PagoIniciadoApi {
        url: format!("/marketplace/pagos/{referencia}/pasarela"),
        referencia,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Estado de un pago propio (permiso `marketplace.comprar`; PI-59).
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/pagos/{referencia}",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("referencia" = String, Path, description = "Referencia del pago")),
    responses(
        (status = 200, description = "Estado del pago", body = PagoMarketplaceApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es tuyo", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP; comparte cupo con las lecturas del Marketplace", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn consultar_pago(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(referencia): Path<String>,
) -> Result<Json<PagoMarketplaceApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pago = servicio(&estado)
        .mi_pago(&actual.sesion.sujeto, &referencia)
        .await?;
    let compra = pago
        .resultado
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| ErrorApi(ErrorNucleo::Interno(format!("compra guardada: {e}"))))?;
    Ok(Json(PagoMarketplaceApi {
        estado: pago.estado,
        motivo: pago.motivo,
        compra,
    }))
}

/// Página que lleva al cliente a la pasarela de pruebas de Redsys (PI-59). No necesita sesión: la
/// abre el navegador con la referencia del pago, y no enseña nada de la compra.
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/pagos/{referencia}/pasarela",
    tag = "marketplace",
    params(("referencia" = String, Path, description = "Referencia del pago")),
    responses(
        (status = 200, description = "Página que envía el pago a Redsys, o el resultado si ya ha terminado", body = String, content_type = "text/html"),
        (status = 403, description = "Acceso desde fuera de la red local", body = crate::error::Problema),
        (status = 404, description = "No existe ese pago", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn abrir_pasarela(
    State(estado): State<EstadoApp>,
    Path(referencia): Path<String>,
    cabeceras: HeaderMap,
) -> Result<Html<String>, ErrorApi> {
    let pago = servicio(&estado).pago(&referencia).await?;
    if pago.estado != "pendiente" {
        return Ok(pagina_resultado(&pago.estado));
    }
    // La vuelta es a la misma dirección por la que este navegador ha llegado al servidor.
    let servidor = cabeceras
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| ErrorApi(ErrorNucleo::validacion("Host", "falta")))?;
    let peticion = redsys::preparar(
        &pago.referencia,
        pago.importe_cent,
        &format!("http://{servidor}/api/v1/marketplace/pagos/vuelta"),
    )?;
    // Los valores son Base64 de URL: no hay nada que escapar en el HTML.
    Ok(pagina(
        "Pago de prueba con Redsys",
        &format!(
            "<p>Te llevamos a la página de pruebas de Redsys. No se cobra dinero real.</p>\
             <form method=\"post\" action=\"{url}\">\
             <input type=\"hidden\" name=\"Ds_SignatureVersion\" value=\"{version}\">\
             <input type=\"hidden\" name=\"Ds_MerchantParameters\" value=\"{parametros}\">\
             <input type=\"hidden\" name=\"Ds_Signature\" value=\"{firma}\">\
             <button>Continuar</button></form>\
             <script>document.forms[0].submit()</script>",
            url = redsys::URL,
            version = redsys::VERSION_FIRMA,
            parametros = peticion.parametros,
            firma = peticion.firma,
        ),
    ))
}

/// Lo que añade Redsys a la dirección de vuelta. Si el cliente cancela puede no añadir nada.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct VueltaRedsys {
    #[serde(rename = "Ds_SignatureVersion")]
    pub version: Option<String>,
    #[serde(rename = "Ds_MerchantParameters")]
    pub parametros: Option<String>,
    #[serde(rename = "Ds_Signature")]
    pub firma: Option<String>,
}

/// Vuelta de la pasarela de pruebas de Redsys (PI-59). No necesita sesión: la autentica la firma de
/// Redsys. Si el pago está aceptado, registra la compra; repetirla no hace nada.
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/pagos/vuelta",
    tag = "marketplace",
    params(VueltaRedsys),
    responses(
        (status = 200, description = "Página con el resultado del pago", body = String, content_type = "text/html"),
        (status = 403, description = "Acceso desde fuera de la red local", body = crate::error::Problema),
        (status = 404, description = "No existe ese pago", body = crate::error::Problema),
        (status = 422, description = "La respuesta no está firmada por Redsys o no corresponde al pago", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn vuelta_de_redsys(
    State(estado): State<EstadoApp>,
    Consulta(v): Consulta<VueltaRedsys>,
) -> Result<Html<String>, ErrorApi> {
    let (Some(version), Some(parametros), Some(firma)) = (&v.version, &v.parametros, &v.firma)
    else {
        return Ok(pagina_resultado("pendiente"));
    };
    let respuesta = redsys::leer_respuesta(version, parametros, firma)?;
    let servicio = servicio(&estado);
    let pago = servicio.pago(&respuesta.referencia).await?;
    let peticion: PeticionCompra = serde_json::from_str(&pago.peticion)
        .map_err(|e| ErrorApi(ErrorNucleo::Interno(format!("compra guardada: {e}"))))?;
    let (lineas, direccion_entrega_id) = leer_compra(&peticion)?;
    let resultado = servicio
        .completar_pago(
            &respuesta,
            &nueva_compra(&peticion, &lineas, direccion_entrega_id),
            &crate::docs::almacen(),
        )
        .await?;
    Ok(pagina_resultado(&resultado))
}

/// **[PROVISIONAL · RF-139]** Textos en el código: estas páginas se abren fuera de la aplicación.
fn pagina_resultado(estado: &str) -> Html<String> {
    let (titulo, texto) = match estado {
        "pagado" => (
            "Pago de prueba aceptado",
            "Tu compra está confirmada. Ya puedes cerrar esta ventana y volver a amaSón.",
        ),
        "sin_pedido" => (
            "No hemos podido crear tu pedido",
            "El pago de prueba se aceptó, pero la compra ya no se puede servir. No se ha cobrado \
             dinero real. Cierra esta ventana y mira el motivo en amaSón.",
        ),
        _ => (
            "El pago no se ha completado",
            "No se ha creado ningún pedido. Cierra esta ventana y vuelve a intentarlo en amaSón.",
        ),
    };
    pagina(titulo, &format!("<p>{texto}</p>"))
}

fn pagina(titulo: &str, contenido: &str) -> Html<String> {
    Html(format!(
        "<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{titulo} · amaSón</title><style>:root{{color-scheme:light dark}}\
         body{{font:1.1rem/1.5 system-ui,sans-serif;max-width:32rem;margin:15vh auto;padding:0 1rem;text-align:center}}\
         button{{font:inherit;padding:.6rem 1.4rem}}</style></head>\
         <body><main><h1>{titulo}</h1>{contenido}</main></body></html>"
    ))
}
