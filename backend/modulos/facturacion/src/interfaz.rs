//! Interfaz pública de facturación para otros módulos (ADR-0004).
//!
//! El Marketplace cobra aquí cada compra confirmada: el cobro y la factura se registran dentro
//! de su misma transacción (todo o nada, RNF-08). Estas funciones no comprueban permisos: las
//! llama el caso de uso del otro módulo, que ya ha comprobado los suyos.

use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::dominio::Modalidad;
use crate::emision;

pub use crate::emision::{FacturaEmitida, PedidoCobrado};
/// Almacén de ficheros de la gestión documental, para [`archivar_factura_de_pedido`].
pub use docs::almacen::Almacen;

/// Cobra con tarjeta un pedido entero y emite su factura, que sale directa y queda vinculada al
/// pedido (PI-66). Sin pasarela de pago, el cobro es ficticio y la referencia la pone la
/// aplicación **[PROVISIONAL · PI-112]**. `pagado_por` es el usuario que paga.
pub async fn cobrar_pedido_con_tarjeta(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    pagado_por: u64,
) -> Resultado<PedidoCobrado> {
    emision::cobrar_pedido(
        conexion,
        pedido_id,
        Modalidad::Tarjeta,
        None,
        Some(pagado_por),
    )
    .await
}

/// PDF de una factura, para enviarla al cliente con el aviso de su compra (PI-65, ampliación de
/// PI-86 del 17 dic 2026): nombre del fichero y contenido. Lee dentro de la transacción del
/// llamante, así que vale para una factura recién emitida en ella. No comprueba permisos.
pub async fn pdf_factura(
    conexion: &mut MySqlConnection,
    factura_id: u64,
) -> Resultado<(String, Vec<u8>)> {
    let fila = crate::repositorio::factura_con_saldo(conexion, factura_id)
        .await?
        .ok_or_else(|| nucleo::ErrorNucleo::NoEncontrado("factura".into()))?;
    let detalle = crate::facturas::detalle(conexion, fila).await?;
    crate::pdf::documento(conexion, &detalle).await
}

/// Carpeta del archivo documental donde se guardan las facturas emitidas (RF-102, RF-149). La
/// raíz «Facturación» es de Contabilidad y solo la ven los roles con `facturacion.facturas_ver`
/// y la administración ([`docs::interfaz::archivar`]).
pub const CARPETA_FACTURAS: &[&str] = &["Facturación", "Facturas"];

/// Factura de un pedido entregado, ya archivada: su PDF para mandarlo al cliente.
#[derive(Debug, Clone)]
pub struct FacturaArchivada {
    pub factura_id: u64,
    pub documento_id: u64,
    pub nombre_pdf: String,
    pub pdf: Vec<u8>,
}

/// Al entregarse un pedido: genera el PDF de su factura y lo guarda en la carpeta de facturas
/// del archivo documental (si el aviso se repite, no se duplica). `None` si el pedido no tiene
/// factura emitida (por ejemplo, un cliente que paga a periodo vencido, RN-23). No comprueba
/// permisos: lo llama el Marketplace al saber que el envío se ha entregado.
pub async fn archivar_factura_de_pedido(
    conexion: &mut MySqlConnection,
    almacen: &Almacen,
    pedido_id: u64,
) -> Resultado<Option<FacturaArchivada>> {
    let Some(factura) = crate::repositorio::factura_de_pedido(conexion, pedido_id).await? else {
        return Ok(None);
    };
    let (nombre_pdf, pdf) = pdf_factura(conexion, factura.id).await?;
    let departamento_id =
        ident::interfaz::id_de_departamento(conexion, crate::dominio::DEPARTAMENTO_CONTABILIDAD)
            .await?;
    let documento_id = docs::interfaz::archivar(
        conexion,
        almacen,
        &docs::interfaz::CarpetaArchivo {
            ruta: CARPETA_FACTURAS,
            departamento_id,
            permiso: crate::permiso::FACTURAS_VER,
        },
        &docs::interfaz::FicheroAjeno {
            modulo: crate::CODIGO,
            nombre: &nombre_pdf,
            tipo_mime: Some("application/pdf"),
            contenido: &pdf,
            subido_por: None,
            departamento_id,
        },
    )
    .await?;
    Ok(Some(FacturaArchivada {
        factura_id: factura.id,
        documento_id,
        nombre_pdf,
        pdf,
    }))
}
