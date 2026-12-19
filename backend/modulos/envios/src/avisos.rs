//! Avisos de Logística al Marketplace (RF-144, RL2 §4, §7.4) **[PROVISIONAL · PI-122]**.
//!
//! RL2 pide que los dos bloques se hablen de forma desacoplada, como si fueran sistemas
//! separados. Por eso Logística no avisa al comprador: cada vez que admite una orden o cambia su
//! estado, guarda un aviso en `envios_aviso` **en la misma transacción** que el cambio (si el
//! cambio se deshace, el aviso también; si se confirma, el aviso no se pierde, RNF-08). Después,
//! el servidor lo manda por HTTP al Marketplace, firmado y en orden (crate `api`,
//! `avisos_logistica`), y es el Marketplace quien decide qué hacer con él (avisar al comprador).
//!
//! Esquema del aviso, versión 1 (propuesta hasta cerrar PI-122):
//!
//! ```json
//! { "id": "42", "tipo": "orden.estado_cambiado", "version": 1,
//!   "momento": "2026-12-16T10:00:00.000Z",
//!   "datos": { "orden_codigo": "ENV-2026-000001", "tipo_orden": "entrega", "pedido_id": "7",
//!              "pedido_codigo": "PED-2026-000007", "cliente_usuario_id": "15",
//!              "recorrido": "desde_almacen", "estado": "en_reparto",
//!              "estado_nombre": "En reparto", "anterior": "en_transito",
//!              "plazo_entrega": "2026-12-18", "nota": null } }
//! ```
//!
//! `tipo_orden` es `entrega` o `devolucion` (RN-07); una devolución usa el recorrido
//! `devolucion`. `cliente_usuario_id` es el dato que dio el Marketplace al crear la orden para saber a quién
//! avisar; Logística solo lo devuelve. `nota` es la nota que Logística escribió con el cambio
//! (por ejemplo, el detalle de una incidencia), o `null`: PI-122 (3ª reunión, 17 dic 2026) pide
//! devolver cada cambio «con su fecha y su nota» (QA-33). La fecha es `momento`.

use chrono::{DateTime, Utc};
use nucleo::Resultado;
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::dominio::{EstadoOrden, Recorrido, TipoOrden};
use crate::repositorio as repo;

/// Versión del esquema de los avisos.
pub const VERSION: u32 = 1;

/// Se ha admitido una orden nueva.
pub const ORDEN_ADMITIDA: &str = "orden.admitida";
/// Una orden ha cambiado de estado (también al abrir una incidencia o al entregarla).
pub const ORDEN_ESTADO_CAMBIADO: &str = "orden.estado_cambiado";

/// Lo que cuenta un aviso de una orden.
#[derive(Debug, Clone)]
pub(crate) struct DatosAviso<'a> {
    pub orden_id: u64,
    pub orden_codigo: &'a str,
    pub tipo: TipoOrden,
    /// Vacío en un envío directo (RF-145): no es del Marketplace y no se le avisa.
    pub pedido_id: Option<u64>,
    pub pedido_codigo: &'a str,
    pub cliente_usuario_id: Option<u64>,
    pub recorrido: Recorrido,
    pub estado: EstadoOrden,
    pub anterior: Option<EstadoOrden>,
    pub plazo_entrega: chrono::NaiveDate,
    /// Nota del cambio, si la hay (PI-122).
    pub nota: Option<&'a str>,
}

/// Guarda un aviso pendiente de enviar, dentro de la transacción del cambio que lo provoca.
/// Las órdenes sin pedido (envíos directos, RF-145) no son del Marketplace: no se le avisa y
/// devuelve `None`; a su cliente lo avisa [`crate::directos`].
pub(crate) async fn apuntar(
    conexion: &mut MySqlConnection,
    tipo: &str,
    d: &DatosAviso<'_>,
) -> Resultado<Option<u64>> {
    let Some(pedido_id) = d.pedido_id else {
        return Ok(None);
    };
    let contenido = json!({
        "orden_codigo": d.orden_codigo,
        "tipo_orden": d.tipo.como_texto(),
        "pedido_id": pedido_id.to_string(),
        "pedido_codigo": d.pedido_codigo,
        "cliente_usuario_id": d.cliente_usuario_id.map(|u| u.to_string()),
        "recorrido": d.recorrido.como_texto(),
        "estado": d.estado.como_texto(),
        "estado_nombre": d.estado.nombre(),
        "anterior": d.anterior.map(EstadoOrden::como_texto),
        "plazo_entrega": d.plazo_entrega.to_string(),
        "nota": d.nota,
    });
    repo::apuntar_aviso(conexion, tipo, d.orden_id, &contenido.to_string())
        .await
        .map(Some)
}

/// Aviso pendiente de enviar, ya con el cuerpo que se manda.
#[derive(Debug, Clone)]
pub struct AvisoPendiente {
    pub id: u64,
    pub tipo: String,
    pub intentos: u32,
    /// Cuerpo JSON del aviso (esquema arriba).
    pub cuerpo: String,
}

fn cuerpo(id: u64, tipo: &str, creado_en: DateTime<Utc>, contenido: &str) -> Resultado<String> {
    let datos: Value = serde_json::from_str(contenido)
        .map_err(|e| nucleo::ErrorNucleo::Interno(format!("aviso {id} sin JSON válido: {e}")))?;
    Ok(json!({
        "id": id.to_string(),
        "tipo": tipo,
        "version": VERSION,
        "momento": creado_en.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        "datos": datos,
    })
    .to_string())
}

/// Los avisos pendientes que ya toca intentar, del más antiguo al más nuevo, hasta `limite`.
///
/// Se mandan en orden: si el más antiguo aún no toca (espera tras un fallo), tampoco salen los
/// siguientes, para que el Marketplace no reciba un estado más nuevo antes que uno más viejo.
pub async fn pendientes(
    conexion: &mut MySqlConnection,
    limite: u32,
) -> Resultado<Vec<AvisoPendiente>> {
    repo::avisos_pendientes(conexion, limite)
        .await?
        .into_iter()
        .map(|f| {
            Ok(AvisoPendiente {
                cuerpo: cuerpo(f.id, &f.tipo, f.creado_en, &f.contenido)?,
                id: f.id,
                tipo: f.tipo,
                intentos: f.intentos,
            })
        })
        .collect()
}

/// Marca un aviso como entregado.
pub async fn marcar_entregado(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    repo::marcar_aviso_entregado(conexion, id).await
}

/// Segundos de espera antes del siguiente intento tras `intentos` fallos: 5, 10, 20... hasta
/// diez minutos. Los avisos no se abandonan nunca (RNF-08).
pub fn espera_tras_fallos(intentos: u32) -> u64 {
    5u64.saturating_mul(1u64 << intentos.min(7)).min(600)
}

/// Apunta un envío fallido y cuándo se reintenta.
pub async fn marcar_fallo(
    conexion: &mut MySqlConnection,
    id: u64,
    intentos: u32,
    error: &str,
) -> Resultado<()> {
    let error: String = error.chars().take(255).collect();
    repo::marcar_aviso_fallido(conexion, id, espera_tras_fallos(intentos), &error).await
}

/// Cuántos avisos quedan sin entregar (para la consola y las pruebas).
pub async fn sin_entregar(conexion: &mut MySqlConnection) -> Resultado<u64> {
    repo::avisos_sin_entregar(conexion).await
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_espera_crece_y_tiene_tope() {
        assert_eq!(espera_tras_fallos(0), 5);
        assert_eq!(espera_tras_fallos(1), 10);
        assert_eq!(espera_tras_fallos(3), 40);
        assert_eq!(espera_tras_fallos(20), 600);
    }

    #[test]
    fn el_cuerpo_lleva_id_tipo_version_y_datos() {
        let momento = DateTime::parse_from_rfc3339("2026-12-16T10:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        let c = cuerpo(
            42,
            ORDEN_ESTADO_CAMBIADO,
            momento,
            r#"{"estado":"en_reparto"}"#,
        )
        .expect("cuerpo");
        let v: Value = serde_json::from_str(&c).expect("JSON");
        assert_eq!(v["id"], "42");
        assert_eq!(v["tipo"], "orden.estado_cambiado");
        assert_eq!(v["version"], 1);
        assert_eq!(v["momento"], "2026-12-16T10:00:00.000Z");
        assert_eq!(v["datos"]["estado"], "en_reparto");
        assert!(cuerpo(1, ORDEN_ADMITIDA, momento, "no es json").is_err());
    }
}
