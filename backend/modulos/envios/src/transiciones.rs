//! Lo que pasa al crear una orden y al cambiarla de estado, sea quien sea quien lo provoque: una
//! persona desde el panel, el repartidor desde su aplicación o el sistema (reparto automático y
//! simulador, ADR-0023). Todo va por aquí para que las comprobaciones, el historial, la
//! trazabilidad de los paquetes, la auditoría y los avisos sean siempre los mismos.

use chrono::NaiveDate;
use ident::interfaz as ident_interfaz;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado, parametros};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, EstadoOrden, OrigenCambio, Recorrido, TipoOrden};
use crate::interfaz::estado_de_texto;
use crate::repositorio::{self as repo, DatosEnvio, FilaOrden};
use crate::servicio::{DEPARTAMENTO_ENVIOS, ENTIDAD_ORDEN};
use crate::{CODIGO, avisos};

/// Parámetro con el peso de una unidad sin peso en el catálogo (RN-01).
pub const PARAMETRO_PESO_DEFECTO: &str = "envios.peso_defecto_g";
/// Peso por unidad si el parámetro no está o no es un número.
const PESO_DEFECTO_G: u32 = 1000;
/// Quien manda la mercancía cuando sale de un almacén propio.
const REMITENTE_AMASON: &str = "amaSón";

/// Peso de una unidad sin peso conocido, del parámetro `envios.peso_defecto_g`.
pub(crate) async fn peso_defecto(conexion: &mut MySqlConnection) -> Resultado<u32> {
    Ok(parametros::por_clave(conexion, PARAMETRO_PESO_DEFECTO)
        .await?
        .and_then(|p| p.valor.trim().parse::<u32>().ok())
        .filter(|p| *p > 0)
        .unwrap_or(PESO_DEFECTO_G))
}

/// Datos para crear el envío y los paquetes de una orden recién creada.
pub(crate) struct EnvioDeOrden<'a> {
    pub orden_id: u64,
    pub orden_codigo: &'a str,
    pub tipo: TipoOrden,
    pub pedido_id: Option<u64>,
    pub remitente: Option<&'a str>,
    pub destinatario: &'a str,
    pub direccion_destino_id: Option<u64>,
    pub punto_destino_id: Option<u64>,
    pub plazo_entrega: NaiveDate,
    /// Almacén donde está la mercancía al crearla (solo si sale de uno propio).
    pub almacen_id: Option<u64>,
    /// Peso total en gramos; sin él, unidades × peso por defecto.
    pub peso_g: Option<u32>,
    /// Tipo de paquete que ha elegido el cliente (envío directo, RF-145): un solo paquete de
    /// ese tipo. Sin él, se reparte por peso en los tipos de alta (RN-01).
    pub tipo_paquete_id: Option<u64>,
    pub unidades: u32,
    pub creado_por: u64,
}

/// Crea el envío de una orden (código de seguimiento = número de la orden, PI-14) y sus paquetes:
/// uno del tipo más pequeño que admite el peso o varios si pesa más que el mayor (RN-01). El
/// código de cada paquete es el de la orden seguido de `-1`, `-2`…
pub(crate) async fn crear_envio_de_orden(
    conexion: &mut MySqlConnection,
    datos: &EnvioDeOrden<'_>,
) -> Resultado<u64> {
    let estado = EstadoOrden::Recibida.como_texto();
    let etiqueta = match datos.tipo {
        TipoOrden::Entrega => "comercial",
        TipoOrden::Devolucion => "devolucion",
        TipoOrden::Directo => "particular",
    };
    let envio_id = repo::crear_envio(
        conexion,
        &DatosEnvio {
            orden_id: datos.orden_id,
            codigo_seguimiento: datos.orden_codigo,
            etiqueta,
            pedido_id: datos.pedido_id,
            remitente_nombre: datos.remitente.unwrap_or(REMITENTE_AMASON),
            destinatario_nombre: datos.destinatario,
            direccion_destino_id: datos.direccion_destino_id,
            punto_destino_id: datos.punto_destino_id,
            estado,
            fecha_estimada: datos.plazo_entrega,
        },
        Some(datos.creado_por),
    )
    .await?;
    let peso = match datos.peso_g {
        Some(p) => p,
        None => datos.unidades.saturating_mul(peso_defecto(conexion).await?),
    };
    let paquetes = match datos.tipo_paquete_id {
        Some(tipo_id) => vec![(tipo_id, peso)],
        None => dominio::repartir_en_paquetes(peso, &repo::tipos_paquete(conexion).await?)?,
    };
    for (i, (tipo_id, peso_g)) in paquetes.into_iter().enumerate() {
        let codigo_qr = format!("{}-{}", datos.orden_codigo, i + 1);
        repo::crear_paquete(
            conexion,
            envio_id,
            &codigo_qr,
            tipo_id,
            peso_g,
            estado,
            datos.almacen_id,
            Some(datos.creado_por),
        )
        .await?;
    }
    repo::sincronizar_envio(
        conexion,
        datos.orden_id,
        estado,
        OrigenCambio::Sistema.como_texto(),
        Some(datos.creado_por),
        None,
    )
    .await?;
    Ok(envio_id)
}

/// Resultado de un cambio de estado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CambioAplicado {
    pub orden_id: u64,
    pub anterior: EstadoOrden,
    pub estado: EstadoOrden,
    /// Se canceló con la mercancía ya en la furgoneta (RN-10, RF-74): hay que anular su parada.
    pub cancelada_en_reparto: bool,
    /// Usuario avisado del cambio (el cliente de un envío directo, RF-145): quien llama lo
    /// anuncia por el bus de eventos tras confirmar (`notif::interfaz::anunciar`).
    pub avisado: Option<u64>,
}

/// Pasa una orden ya bloqueada (`fila`) a `destino`: comprueba que su recorrido lo permite y
/// que la devolución está pagada antes de recogerla (RF-57), y apunta el cambio en la orden, su
/// historial, el envío y los paquetes (RF-25), la cancelación si la hay (RN-10), la auditoría
/// (RF-106) y el aviso para el Marketplace (PI-122). No comprueba permisos.
///
/// Cancelar exige saber quién cancela (`usuario_id`).
pub(crate) async fn aplicar_cambio(
    conexion: &mut MySqlConnection,
    fila: &FilaOrden,
    destino: EstadoOrden,
    nota: Option<&str>,
    usuario_id: Option<u64>,
    origen: OrigenCambio,
) -> Resultado<CambioAplicado> {
    let nota = dominio::validar_nota(nota, destino)?;
    let anterior = estado_de_texto(&fila.estado)?;
    let tipo = TipoOrden::desde_texto(&fila.tipo)
        .ok_or_else(|| ErrorNucleo::Interno(format!("tipo de orden: {}", fila.tipo)))?;
    let recorrido = Recorrido::de_tipo(
        tipo,
        dominio::Origen::desde_texto(&fila.origen)
            .ok_or_else(|| ErrorNucleo::Interno(format!("origen de orden: {}", fila.origen)))?,
        fila.punto_destino_id.is_some(),
    );
    if !recorrido.permite(anterior, destino) {
        return Err(ErrorNucleo::Conflicto(format!(
            "una orden {} no puede pasar a {}",
            anterior.nombre().to_lowercase(),
            destino.nombre().to_lowercase()
        )));
    }
    // RF-57: la vuelta se paga antes de recoger. Hoy se marca pagada sin cobro real al crearla
    // (**[PROVISIONAL] PI-112**, RN-03), así que esto solo salta si algún día queda pendiente.
    // Un envío directo tampoco se recoge sin pagar (RF-145, pago simulado).
    if destino == EstadoOrden::Recogida && fila.pago_vuelta == "pendiente" {
        return Err(ErrorNucleo::Conflicto(if tipo == TipoOrden::Directo {
            "el envío no se recoge hasta que el cliente lo pague".into()
        } else {
            "la devolución no se recoge hasta que esté pagado el envío de vuelta".into()
        }));
    }
    let cancelada_en_reparto =
        destino == EstadoOrden::Cancelada && dominio::cancelacion_durante_reparto(anterior);
    if destino == EstadoOrden::Cancelada {
        let solicitada_por = usuario_id.ok_or_else(|| {
            ErrorNucleo::validacion("usuario", "hay que saber quién cancela la orden")
        })?;
        let envio = repo::envio_de_orden(conexion, fila.id).await?;
        repo::apuntar_cancelacion(
            conexion,
            envio.map(|e| e.0),
            fila.pedido_id,
            solicitada_por,
            anterior.como_texto(),
            cancelada_en_reparto,
            nota.as_deref(),
        )
        .await?;
    }
    // Existencias reservadas por la compra [PROVISIONAL · PI-120, HU-19]: se descuentan cuando
    // la entrega sale del almacén y se liberan si se cancela antes. Una orden que no sale del
    // almacén (vendedor) o un pedido sin reservas no cambia nada.
    // Un envío directo (RF-145) no tiene pedido ni reservas.
    if let (TipoOrden::Entrega, Some(pedido_id)) = (tipo, fila.pedido_id) {
        if destino == EstadoOrden::EnTransito
            && fila.origen == dominio::Origen::AlmacenPropio.como_texto()
        {
            almacen::interfaz::consumir_reservas_de_pedido(conexion, pedido_id, usuario_id).await?;
        } else if destino == EstadoOrden::Cancelada {
            almacen::interfaz::liberar_reservas_de_pedido(conexion, pedido_id).await?;
        }
    }
    repo::cambiar_estado(conexion, fila.id, destino.como_texto(), usuario_id).await?;
    repo::apuntar_evento(
        conexion,
        fila.id,
        destino.como_texto(),
        usuario_id,
        origen.como_texto(),
        nota.as_deref(),
    )
    .await?;
    repo::sincronizar_envio(
        conexion,
        fila.id,
        destino.como_texto(),
        origen.como_texto(),
        usuario_id,
        nota.as_deref(),
    )
    .await?;
    // Entrega en un punto de recogida (RF-64, PI-45): los paquetes quedan en el punto desde que
    // llegan y salen de él al recogerlos el cliente o al volver al almacén.
    if let Some(punto_id) = fila.punto_destino_id {
        if destino == EstadoOrden::EnPunto {
            repo::paquetes_en_punto(conexion, fila.id, punto_id).await?;
        } else if anterior == EstadoOrden::EnPunto && destino != EstadoOrden::Incidencia {
            repo::paquetes_fuera_de_punto(conexion, fila.id).await?;
        }
    }
    let departamento = ident_interfaz::id_de_departamento(conexion, DEPARTAMENTO_ENVIOS).await?;
    let mut apunte = Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_ORDEN)
        .con_entidad_id(fila.id)
        .con_departamento(departamento)
        .con_antes(json!({ "estado": anterior.como_texto() }))
        .con_despues(json!({
            "estado": destino.como_texto(),
            "nota": nota,
            "origen": origen.como_texto(),
            "durante_reparto": cancelada_en_reparto,
        }));
    if let Some(u) = usuario_id {
        apunte = apunte.con_usuario(u);
    }
    auditoria::registrar(conexion, &apunte).await?;

    // Aviso para el Marketplace (HU-20, [PROVISIONAL] PI-122): él decide si avisa al comprador.
    avisos::apuntar(
        conexion,
        avisos::ORDEN_ESTADO_CAMBIADO,
        &avisos::DatosAviso {
            tipo,
            orden_id: fila.id,
            orden_codigo: &fila.codigo,
            pedido_id: fila.pedido_id,
            pedido_codigo: &fila.pedido_codigo,
            cliente_usuario_id: fila.cliente_usuario_id,
            recorrido,
            estado: destino,
            anterior: Some(anterior),
            plazo_entrega: fila.plazo_entrega,
            nota: nota.as_deref(),
        },
    )
    .await?;
    // Al cliente de un envío directo lo avisa Logística, porque no pasa por el Marketplace.
    let avisado = if tipo == TipoOrden::Directo {
        crate::directos::avisar_cambio(conexion, fila, destino).await?
    } else {
        None
    };
    Ok(CambioAplicado {
        avisado,
        orden_id: fila.id,
        anterior,
        estado: destino,
        cancelada_en_reparto,
    })
}
