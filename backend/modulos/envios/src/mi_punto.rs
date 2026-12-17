//! «Mi punto»: los paquetes de un punto de recogida, como los ve y gestiona su comercio (RF-64,
//! P-14, PI-45, PI-46, PI-48).
//!
//! El comercio, con el permiso `puntos.mi_punto_gestionar` y la cuenta vinculada a su punto:
//! - ve los paquetes que van a su punto, los que esperan en él y los recogidos estos días, con
//!   solo el número, el nombre de quien recoge, el estado y los bultos (P-14: sin teléfono,
//!   dirección ni contenido);
//! - registra que un paquete ha llegado (pasa a «en el punto de recogida» y empieza a contar el
//!   plazo de custodia, PI-45);
//! - registra la entrega al cliente con su nombre, su DNI o NIE y su firma (PI-48).
//!
//! **[PROVISIONAL] PI-112:** el DNI y la firma de quien recoge tienen la validación normativa
//! pendiente; se guardan aparte (`envios_entrega_punto`) y no salen en la auditoría.
//! **[PROPUESTA]** Pasado el plazo de custodia el paquete sale como «plazo vencido»; la vuelta al
//! almacén (PI-46) la tramita Logística desde su bandeja con una incidencia.

use chrono::{DateTime, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::Accion;
use nucleo::{ErrorNucleo, Resultado};
use puntos::interfaz::PuntoDeEntrega;
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, EstadoOrden, OrigenCambio};
use crate::interfaz::estado_de_texto;
use crate::repositorio::{self as repo, FilaPaqueteDePunto};
use crate::servicio::{ServicioEnvios, denegar, prohibido};
use crate::transiciones;

/// Permiso del comercio sobre su punto (lo declara el módulo `puntos`).
pub const PERMISO: &str = puntos::permiso::MI_PUNTO_GESTIONAR;

/// Días que siguen saliendo en la lista los paquetes ya recogidos.
pub const DIAS_HISTORIAL: u32 = 7;

/// Paquete (orden) de un punto como lo ve el comercio (P-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaqueteDePunto {
    /// `ENV-2026-000123`: lo que dice la etiqueta.
    pub codigo: String,
    /// Nombre de quien lo recoge.
    pub destinatario: String,
    pub estado: EstadoOrden,
    /// Bultos de la orden.
    pub bultos: u32,
    /// Cuándo llegó al punto.
    pub llegada_en: Option<DateTime<Utc>>,
    /// Hasta cuándo lo guarda el punto (PI-45), si ya llegó.
    pub vence_en: Option<DateTime<Utc>>,
    /// Sigue en el punto y ya pasó el plazo de custodia: vuelve al almacén (PI-46).
    pub plazo_vencido: bool,
    /// Cuándo lo recogió el cliente.
    pub recogido_en: Option<DateTime<Utc>>,
}

/// Paquetes del punto del comercio.
#[derive(Debug, Clone)]
pub struct PaquetesDeMiPunto {
    pub punto_codigo: String,
    pub nombre_comercio: String,
    pub dias_custodia: u8,
    pub capacidad_maxima: u32,
    /// Órdenes que van de camino o esperan en el punto.
    pub ocupacion: u64,
    pub paquetes: Vec<PaqueteDePunto>,
}

fn paquete(f: FilaPaqueteDePunto, dias: u8, ahora: DateTime<Utc>) -> Resultado<PaqueteDePunto> {
    let estado = estado_de_texto(&f.estado)?;
    let llegada = f.llegada_en.filter(|_| {
        matches!(
            estado,
            EstadoOrden::EnPunto | EstadoOrden::Entregada | EstadoOrden::Incidencia
        )
    });
    let vence = llegada.map(|l| dominio::vence_custodia(l, dias));
    Ok(PaqueteDePunto {
        codigo: f.codigo,
        destinatario: f.destinatario,
        estado,
        bultos: u32::try_from(f.bultos).unwrap_or(0),
        llegada_en: llegada,
        plazo_vencido: estado == EstadoOrden::EnPunto && vence.is_some_and(|v| v <= ahora),
        vence_en: vence,
        recogido_en: f.recogida_en,
    })
}

/// Punto de la cuenta del comercio; 404 si no tiene ninguno vinculado.
async fn mi_punto(conexion: &mut MySqlConnection, actor: &Sujeto) -> Resultado<PuntoDeEntrega> {
    puntos::interfaz::punto_de_usuario(conexion, actor.usuario_id)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("punto de recogida de tu cuenta".into()))
}

/// Un paquete del punto por su código, ya con la fila bloqueada; 404 si no va a ese punto (no se
/// dice si existe, P-14).
async fn orden_del_punto(
    conexion: &mut MySqlConnection,
    punto: &PuntoDeEntrega,
    codigo: &str,
) -> Resultado<repo::FilaOrden> {
    let codigo = codigo.trim().to_ascii_uppercase();
    repo::orden_por_codigo(conexion, &codigo)
        .await?
        .filter(|f| f.punto_destino_id == Some(punto.id))
        .ok_or_else(|| ErrorNucleo::NoEncontrado("paquete de tu punto".into()))
}

/// El paquete tal y como queda tras un cambio.
async fn paquete_actual(
    conexion: &mut MySqlConnection,
    punto: &PuntoDeEntrega,
    orden_id: u64,
) -> Resultado<PaqueteDePunto> {
    let fila = repo::paquetes_de_punto(conexion, punto.id, DIAS_HISTORIAL)
        .await?
        .into_iter()
        .find(|f| f.id == orden_id)
        .ok_or_else(|| ErrorNucleo::Interno(format!("orden {orden_id} fuera de su punto")))?;
    paquete(fila, punto.dias_custodia, Utc::now())
}

impl ServicioEnvios {
    /// Paquetes del punto de la cuenta: los que vienen, los que esperan (con su plazo de
    /// custodia) y los recogidos en los últimos [`DIAS_HISTORIAL`] días.
    ///
    /// Errores: 403 sin `puntos.mi_punto_gestionar` y 404 si la cuenta no tiene punto.
    pub async fn paquetes_de_mi_punto(&self, actor: &Sujeto) -> Resultado<PaquetesDeMiPunto> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, PERMISO, None) {
            return Err(prohibido(PERMISO));
        }
        let punto = mi_punto(&mut conexion, actor).await?;
        let ahora = Utc::now();
        let paquetes = repo::paquetes_de_punto(&mut conexion, punto.id, DIAS_HISTORIAL)
            .await?
            .into_iter()
            .map(|f| paquete(f, punto.dias_custodia, ahora))
            .collect::<Resultado<Vec<_>>>()?;
        let ocupacion = repo::ocupacion_de_punto(&mut conexion, punto.id).await?;
        Ok(PaquetesDeMiPunto {
            punto_codigo: punto.codigo,
            nombre_comercio: punto.nombre_comercio,
            dias_custodia: punto.dias_custodia,
            capacidad_maxima: punto.capacidad_maxima,
            ocupacion,
            paquetes,
        })
    }

    /// El comercio registra que un paquete ha llegado a su punto: pasa a «en el punto de
    /// recogida» y empieza a contar la custodia (PI-45). Si el repartidor ya lo dio por
    /// entregado, no hay nada que hacer (409).
    ///
    /// Errores: 403 sin permiso (apuntado), 404 si no va a su punto y 409 si todavía no ha salido
    /// a reparto o ya está en el punto.
    pub async fn registrar_llegada_a_mi_punto(
        &self,
        actor: &Sujeto,
        codigo: &str,
    ) -> Resultado<PaqueteDePunto> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, PERMISO, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                None,
                json!({ "codigo": codigo, "cambio": "llegada_punto" }),
                PERMISO,
            )
            .await);
        }
        let punto = mi_punto(&mut tx, actor).await?;
        let fila = orden_del_punto(&mut tx, &punto, codigo).await?;
        match estado_de_texto(&fila.estado)? {
            EstadoOrden::EnReparto | EstadoOrden::Incidencia => {}
            EstadoOrden::EnPunto => {
                return Err(ErrorNucleo::Conflicto(
                    "ese paquete ya está en tu punto".into(),
                ));
            }
            _ => {
                return Err(ErrorNucleo::Conflicto(
                    "ese paquete todavía no ha salido a reparto hacia tu punto".into(),
                ));
            }
        }
        transiciones::aplicar_cambio(
            &mut tx,
            &fila,
            EstadoOrden::EnPunto,
            None,
            Some(actor.usuario_id),
            OrigenCambio::PuntoRecogida,
        )
        .await?;
        let paquete = paquete_actual(&mut tx, &punto, fila.id).await?;
        tx.commit().await?;
        Ok(paquete)
    }

    /// El comercio entrega un paquete al cliente: guarda quién lo recoge (nombre, DNI o NIE y
    /// firma, PI-48) y la orden pasa a «entregada».
    ///
    /// Errores: 403 sin permiso (apuntado), 422 si faltan datos de quien recoge o el documento no
    /// es válido, 404 si no va a su punto y 409 si no está en el punto.
    pub async fn entregar_en_mi_punto(
        &self,
        actor: &Sujeto,
        codigo: &str,
        nombre: &str,
        documento: &str,
        firma: &str,
    ) -> Resultado<PaqueteDePunto> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, PERMISO, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                None,
                json!({ "codigo": codigo, "cambio": "entrega_punto" }),
                PERMISO,
            )
            .await);
        }
        let recogida = dominio::validar_recogida_en_punto(nombre, documento, firma)?;
        let punto = mi_punto(&mut tx, actor).await?;
        let fila = orden_del_punto(&mut tx, &punto, codigo).await?;
        if estado_de_texto(&fila.estado)? != EstadoOrden::EnPunto {
            return Err(ErrorNucleo::Conflicto(
                "solo se entrega un paquete que está en tu punto".into(),
            ));
        }
        repo::apuntar_entrega_en_punto(&mut tx, fila.id, punto.id, &recogida, actor.usuario_id)
            .await?;
        transiciones::aplicar_cambio(
            &mut tx,
            &fila,
            EstadoOrden::Entregada,
            None,
            Some(actor.usuario_id),
            OrigenCambio::PuntoRecogida,
        )
        .await?;
        let paquete = paquete_actual(&mut tx, &punto, fila.id).await?;
        tx.commit().await?;
        Ok(paquete)
    }
}
