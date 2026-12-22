//! Interfaz pública de facturación para otros módulos (ADR-0004).
//!
//! El Marketplace cobra aquí cada compra confirmada: el cobro y, si procede en ese momento, la
//! factura se registran dentro de su misma transacción (RNF-08). Comprueba los permisos el caso
//! de uso del módulo que llama a estas funciones.

use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::dominio::Modalidad;
use crate::emision;

pub use crate::emision::{FacturaEmitida, PedidoCobrado};
/// Almacén de ficheros de la gestión documental, para [`archivar_factura_de_pedido`].
pub use docs::almacen::Almacen;

/// Cobra con tarjeta un pedido entero. Si el cliente tiene cobro periódico, deja el cobro a
/// cuenta (PI-66). El cobro es ficticio **[PROVISIONAL · PI-112]**: `referencia` es la de la
/// pasarela de pruebas (PI-59) y, sin ella, la pone la aplicación. `pagado_por` es quien paga.
pub async fn cobrar_pedido_con_tarjeta(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    pagado_por: u64,
    referencia: Option<&str>,
) -> Resultado<PedidoCobrado> {
    emision::cobrar_pedido(
        conexion,
        pedido_id,
        Modalidad::Tarjeta,
        referencia,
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
    let detalle = crate::facturas::detalle(conexion, fila, false).await?;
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

/// Guarda en la carpeta «Facturas» de «Mis documentos» del cliente (su zona de documentos,
/// RF-150) las facturas emitidas a su nombre que aún no estén allí, ordinarias y rectificativas.
/// La carpeta se crea con la primera factura que se guarda o, con `es_compra`, al comprar,
/// aunque todavía no haya factura (un cliente que paga a periodo vencido, RN-23). Petición del
/// Product Owner del 21 dic 2026.
///
/// Lo llama el Marketplace al confirmar cada compra (`es_compra`), dentro de su transacción, y
/// la gestión documental al abrir el cliente «Mis documentos», para recoger las que se emiten
/// después (al cerrar el periodo o a mano desde facturación). Una factura que ya está no se vuelve a guardar,
/// así que repetirlo no duplica nada. `usuario` es quien lo provoca. Devuelve cuántas ha
/// guardado. No comprueba permisos.
pub async fn archivar_facturas_en_zona_del_cliente(
    conexion: &mut MySqlConnection,
    almacen: &Almacen,
    cliente_id: u64,
    usuario: u64,
    es_compra: bool,
) -> Resultado<usize> {
    let Some(cliente) = terceros::interfaz::cliente(conexion, cliente_id).await? else {
        return Ok(0);
    };
    let zona = docs::zonas::ClienteDeZona {
        id: cliente.id,
        codigo: &cliente.codigo,
        nombre: &cliente.nombre,
    };
    if es_compra {
        docs::interfaz::carpeta_de_facturas_de_cliente(conexion, usuario, &zona).await?;
    }
    let ya_estan = docs::interfaz::nombres_en_facturas_de_cliente(conexion, cliente_id).await?;
    let mut guardadas = 0;
    for f in crate::repositorio::facturas_emitidas_de_cliente(conexion, cliente_id).await? {
        let codigo = crate::dominio::codigo_factura(&f.serie, f.numero);
        if ya_estan.contains(&format!("factura-{codigo}.pdf")) {
            continue;
        }
        let (nombre_pdf, pdf) = pdf_factura(conexion, f.id).await?;
        docs::interfaz::archivar_en_zona_de_cliente(
            conexion,
            almacen,
            usuario,
            &zona,
            &docs::interfaz::FicheroAjeno {
                modulo: crate::CODIGO,
                nombre: &nombre_pdf,
                tipo_mime: Some("application/pdf"),
                contenido: &pdf,
                subido_por: None,
                departamento_id: None,
            },
        )
        .await?;
        guardadas += 1;
    }
    Ok(guardadas)
}

/// Evento del aviso al cliente cuando recibe un pedido que no es del Marketplace.
pub const EVENTO_PEDIDO_RECIBIDO: &str = "pedidos.recibido";

/// Entidad a la que apunta ese aviso.
const ENTIDAD_PEDIDO: &str = "pedidos_pedido";

/// Un pedido que no es del Marketplace (teléfono, portal…) acaba de pasar a «Recibido» desde la
/// gestión de pedidos: se archiva su factura y se avisa al cliente, en la aplicación y por
/// correo, con la factura en PDF si la tiene (decisión del usuario del 21 dic 2026; amplía PI-65
/// como en la entrega del Marketplace).
///
/// Solo se escribe al cliente que tiene cuenta (RN-20): sin cuenta, o con una cuenta que no es
/// una dirección válida, no sale nada. Los pedidos del Marketplace no se tocan aquí: su aviso
/// sale de la entrega de su orden de envío. Devuelve el usuario avisado, para anunciarlo en el
/// bus de eventos después de confirmar (RNF-12). No comprueba permisos.
pub async fn avisar_pedido_recibido(
    conexion: &mut MySqlConnection,
    almacen: &Almacen,
    pedido_id: u64,
) -> Resultado<Option<u64>> {
    let Some(pedido) = pedidos::interfaz::pedido(conexion, pedido_id).await? else {
        return Ok(None);
    };
    if pedido.estado != "recibido" || pedido.canal == "marketplace" {
        return Ok(None);
    }
    let Some(usuario) = terceros::interfaz::cliente(conexion, pedido.cliente_id)
        .await?
        .and_then(|c| c.usuario_id)
    else {
        return Ok(None);
    };
    if !ident::interfaz::usuario_activo(conexion, usuario).await? {
        return Ok(None);
    }
    let factura = archivar_factura_de_pedido(conexion, almacen, pedido_id).await?;
    let titulo = format!("Tu pedido {}: recibido", pedido.codigo);
    let cuerpo = match &factura {
        Some(_) => format!(
            "Tu pedido {} consta como recibido.\n\nTe adjuntamos la factura de tu pedido en PDF.",
            pedido.codigo
        ),
        None => format!("Tu pedido {} consta como recibido.", pedido.codigo),
    };
    let mut aviso = notif::interfaz::NuevoAviso::new(EVENTO_PEDIDO_RECIBIDO, &titulo)
        .con_cuerpo(&cuerpo)
        .sobre(ENTIDAD_PEDIDO, pedido_id)
        .tambien_por_correo();
    if let Some(f) = &factura {
        aviso = aviso.con_adjunto(&f.nombre_pdf, "application/pdf", &f.pdf);
    }
    notif::interfaz::avisar(
        conexion,
        &notif::interfaz::Destino::Usuario(usuario),
        &aviso,
    )
    .await?;
    Ok(Some(usuario))
}
