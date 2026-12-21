//! Escaneo de bultos del repartidor (RF-21, RF-25, RF-49, RN-02; PI-49, PI-50, PI-53).
//!
//! La hoja de ruta por bultos y la lectura del QR de cada bulto, sobre las mismas acciones de la
//! ruta ([`crate::rutas`]):
//! - **Cargar** en la furgoneta y **vuelta al almacén**: solo se apuntan en `reparto_lectura`
//!   (trazabilidad); la orden no cambia. Lo no entregado entra en el almacén al cerrar la ruta.
//! - **Entregar**, **recoger** y **no entregado**: registran el intento de la parada del bulto,
//!   con la prueba de entrega (quién recibe, documento y firma) **[PROVISIONAL · PI-112]**. Un
//!   intento es de toda la parada: si lleva varios bultos, cuenta para todos.
//!
//! El estado de cada bulto se deduce de su parada, de la ruta y de sus lecturas; los nombres son
//! los de `envios_estado` (`preparado`, `en_reparto`, `recibido`…).

use std::collections::HashMap;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use docs::almacen::Almacen;
use envios::interfaz as envios_if;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::permiso;
use crate::repositorio::{self as repo, FilaParada, FilaRuta};
use crate::rutas::{AvisoFlota, DatosPrueba, vista_ruta};
use crate::servicio::{Contexto, ServicioReparto, denegar, sin_permiso};

/// Entidad de la auditoría.
pub const ENTIDAD_LECTURA: &str = "lectura";

/// Bulto de la hoja de ruta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BultoRuta {
    pub codigo_qr: String,
    /// Código de la orden de envío.
    pub envio: String,
    /// Estado deducido (`envios_estado.codigo`).
    pub estado: &'static str,
    /// `entregar` o `recoger`.
    pub accion: String,
    pub intentos: u8,
}

/// Parada de la hoja de ruta por bultos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParadaBultos {
    pub orden: u16,
    /// `entrega`, `recogida` o `recogida_devolucion`.
    pub tipo: String,
    pub destinatario: String,
    pub direccion: String,
    pub bultos: Vec<BultoRuta>,
}

/// Hoja de ruta del repartidor por bultos (RF-49).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HojaBultos {
    pub id: u64,
    pub fecha: NaiveDate,
    /// Matrícula de la furgoneta que lleva, si tiene una asignada.
    pub vehiculo: String,
    /// `planificada` o `en_curso`…
    pub estado: String,
    /// Número del servicio por base y tipo de vehículo (p. ej. `MLG-F-000001`); `None` en las
    /// rutas anteriores a la numeración.
    pub codigo_servicio: Option<String>,
    pub paradas: Vec<ParadaBultos>,
}

/// Lo que llega al leer un QR.
#[derive(Debug, Clone)]
pub struct DatosLectura<'a> {
    pub codigo_qr: &'a str,
    /// `cargar`, `entregar`, `no_entregado`, `recoger` o `devolver_almacen`.
    pub accion: &'a str,
    /// Con `no_entregado`: `ausente`, `rechazado`, `sin_firma`, `direccion_erronea` u `otro`.
    pub resultado: Option<&'a str>,
    /// Con `entregar`.
    pub receptor: Option<DatosPrueba<'a>>,
    pub observaciones: Option<&'a str>,
    /// Con `no_entregado`: foto del justificante en data URL (JPEG, PNG o WebP), opcional.
    pub justificante: Option<&'a str>,
}

/// Resultado de una lectura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lectura {
    pub codigo_qr: String,
    pub envio: String,
    pub estado: &'static str,
    pub momento: DateTime<Utc>,
    /// Número de intento, si la lectura lo es.
    pub intento: Option<u8>,
    /// Aviso para el repartidor.
    pub aviso: Option<String>,
    /// Documento del receptor, enmascarado (`DNI ****678Z`).
    pub documento: Option<String>,
    /// Correo interno para Flota si la lectura es una entrega fallida.
    pub aviso_flota: Option<AvisoFlota>,
}

/// Estado de un bulto según su parada, la ruta y su última lectura en ella.
pub fn estado_bulto(
    accion: &str,
    parada: &str,
    ruta: &str,
    ultima_lectura: Option<&str>,
) -> &'static str {
    if ultima_lectura == Some("devolver_almacen") {
        return "devuelto_almacen";
    }
    let cerrada = ruta == "finalizada";
    match (accion, parada) {
        (_, "fallida") => "problema",
        (_, "anulada") if cerrada => "devuelto_almacen",
        (_, "anulada") => "cancelado",
        ("recoger", "completada") if cerrada => "devuelto_almacen",
        ("recoger", "completada") => "en_reparto",
        ("recoger", _) => "registrado",
        (_, "completada") => "recibido",
        _ if ultima_lectura == Some("cargar") => "en_reparto",
        _ => "preparado",
    }
}

/// La ruta que toca: la que está en curso; si no, la de hoy; si no, la planificada más próxima.
fn ruta_del_dia(rutas: Vec<FilaRuta>, hoy: NaiveDate) -> Option<FilaRuta> {
    let mut rutas: Vec<FilaRuta> = rutas
        .into_iter()
        .filter(|r| r.estado != "cancelada")
        .collect();
    if let Some(i) = rutas.iter().position(|r| r.estado == "en_curso") {
        return Some(rutas.swap_remove(i));
    }
    if let Some(i) = rutas.iter().position(|r| r.fecha == hoy) {
        return Some(rutas.swap_remove(i));
    }
    rutas
        .into_iter()
        .filter(|r| r.estado == "planificada" && r.fecha >= hoy)
        .min_by_key(|r| r.fecha)
}

/// Bulto con su parada (la última de la ruta que lo lleva, si se reintentó al final, D-15).
struct BultoEnRuta {
    paquete_id: u64,
    accion: String,
    parada: FilaParada,
}

/// Bultos de una ruta, por orden de parada; cada uno en su parada más reciente.
async fn bultos_de_ruta(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
) -> Resultado<Vec<BultoEnRuta>> {
    let mut bultos: Vec<BultoEnRuta> = Vec::new();
    for parada in repo::paradas_de_ruta(conexion, ruta_id).await? {
        if parada.tipo == "almacen" {
            continue;
        }
        for (paquete_id, accion) in repo::paquetes_con_accion(conexion, parada.id).await? {
            bultos.retain(|b| b.paquete_id != paquete_id);
            bultos.push(BultoEnRuta {
                paquete_id,
                accion,
                parada: parada.clone(),
            });
        }
    }
    Ok(bultos)
}

/// Última lectura de cada paquete en la ruta.
async fn ultimas_lecturas(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
) -> Resultado<HashMap<u64, String>> {
    Ok(repo::lecturas_de_ruta(conexion, ruta_id)
        .await?
        .into_iter()
        .collect())
}

fn texto_resultado(accion: &str) -> Resultado<&'static str> {
    Ok(match accion {
        "cargar" => "cargar",
        "entregar" => "entregar",
        "no_entregado" => "no_entregado",
        "recoger" => "recoger",
        "devolver_almacen" => "devolver_almacen",
        _ => {
            return Err(ErrorNucleo::validacion(
                "accion",
                "cargar, entregar, no_entregado, recoger o devolver_almacen",
            ));
        }
    })
}

fn conflicto(texto: &str) -> ErrorNucleo {
    ErrorNucleo::Conflicto(texto.into())
}

impl ServicioReparto {
    /// Ruta del repartidor de la cuenta de hoy (o la próxima) para el escaneo de su cuenta.
    async fn ruta_de_hoy(
        &self,
        conexion: &mut MySqlConnection,
        actor: &Sujeto,
    ) -> Resultado<(u64, Option<FilaRuta>)> {
        let empleado = rrhh::interfaz::empleado_de_usuario(conexion, actor.usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::NoEncontrado("ficha de empleado enlazada a tu cuenta".into())
            })?;
        let hoy = Utc::now().date_naive();
        let rutas =
            repo::rutas_de_repartidor(conexion, empleado.id, hoy - Duration::days(7)).await?;
        Ok((empleado.id, ruta_del_dia(rutas, hoy)))
    }

    /// Hoja de ruta por bultos del repartidor de la cuenta (permiso `reparto.mis_rutas_ver`).
    /// 404 si hoy no tiene ruta.
    pub async fn hoja_bultos(&self, actor: &Sujeto) -> Resultado<HojaBultos> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede_lo_suyo(actor, permiso::MIS_RUTAS_VER) {
            return Err(sin_permiso(permiso::MIS_RUTAS_VER));
        }
        let (empleado_id, ruta) = self.ruta_de_hoy(&mut conexion, actor).await?;
        let ruta = ruta.ok_or_else(|| ErrorNucleo::NoEncontrado("ruta de hoy".into()))?;
        let vehiculo = flota::interfaz::vehiculo_de_empleado(
            &mut conexion,
            empleado_id,
            Utc::now().naive_utc(),
        )
        .await?
        .map(|v| v.matricula)
        .unwrap_or_else(|| "—".into());
        let estado_ruta = ruta.estado.clone();
        let codigo_servicio = ruta.codigo_servicio.clone();
        let (id, fecha) = (ruta.id, ruta.fecha);
        let vista = vista_ruta(&mut conexion, ruta).await?;
        let lecturas = ultimas_lecturas(&mut conexion, id).await?;
        let mut paradas: Vec<ParadaBultos> = Vec::new();
        for b in bultos_de_ruta(&mut conexion, id).await? {
            let Some(codigo_qr) =
                envios_if::codigo_qr_de_paquete(&mut conexion, b.paquete_id).await?
            else {
                continue;
            };
            let datos = vista.paradas.iter().find(|p| p.id == b.parada.id);
            let bulto = BultoRuta {
                codigo_qr,
                envio: datos
                    .and_then(|p| p.orden_codigo.clone())
                    .unwrap_or_default(),
                estado: estado_bulto(
                    &b.accion,
                    &b.parada.estado,
                    &estado_ruta,
                    lecturas.get(&b.paquete_id).map(String::as_str),
                ),
                accion: b.accion,
                intentos: repo::intentos_de_paquete(&mut conexion, b.paquete_id).await?,
            };
            match paradas.iter_mut().find(|p| p.orden == b.parada.orden) {
                Some(p) => p.bultos.push(bulto),
                None => paradas.push(ParadaBultos {
                    orden: b.parada.orden,
                    tipo: b.parada.tipo.clone(),
                    destinatario: datos
                        .and_then(|p| p.destinatario.clone())
                        .unwrap_or_default(),
                    direccion: datos.and_then(|p| p.direccion.clone()).unwrap_or_default(),
                    bultos: vec![bulto],
                }),
            }
        }
        paradas.sort_by_key(|p| p.orden);
        Ok(HojaBultos {
            id,
            fecha,
            vehiculo,
            estado: estado_ruta,
            codigo_servicio,
            paradas,
        })
    }

    /// Lectura del QR de un bulto de la ruta de hoy del repartidor de la cuenta (permiso
    /// `reparto.mis_entregas_registrar`). 404 si el bulto no existe o no va en su ruta; 409 si la
    /// acción no toca en su estado; 422 si faltan datos.
    pub async fn registrar_lectura(
        &self,
        actor: &Sujeto,
        datos: &DatosLectura<'_>,
        almacen: &Almacen,
    ) -> Resultado<Lectura> {
        let accion = texto_resultado(datos.accion.trim())?;
        let observaciones = datos.observaciones.map(str::trim).filter(|o| !o.is_empty());
        if observaciones.is_some_and(|o| o.chars().count() > 255) {
            return Err(ErrorNucleo::validacion(
                "observaciones",
                "como mucho 255 caracteres",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede_lo_suyo(actor, permiso::MIS_ENTREGAS_REGISTRAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_LECTURA,
                None,
                json!({ "codigo_qr": datos.codigo_qr, "accion": accion }),
                permiso::MIS_ENTREGAS_REGISTRAR,
            )
            .await);
        }
        let no_va = || ErrorNucleo::NoEncontrado("bulto en tu ruta de hoy".into());
        let paquete_id = envios_if::paquete_por_qr(&mut tx, datos.codigo_qr)
            .await?
            .ok_or_else(no_va)?;
        let (_, ruta) = self.ruta_de_hoy(&mut tx, actor).await?;
        let ruta = ruta.ok_or_else(no_va)?;
        let bulto = bultos_de_ruta(&mut tx, ruta.id)
            .await?
            .into_iter()
            .find(|b| b.paquete_id == paquete_id)
            .ok_or_else(no_va)?;
        let lecturas = ultimas_lecturas(&mut tx, ruta.id).await?;
        let estado = estado_bulto(
            &bulto.accion,
            &bulto.parada.estado,
            &ruta.estado,
            lecturas.get(&paquete_id).map(String::as_str),
        );
        let entrega = bulto.accion == "entregar";
        let pendiente = bulto.parada.estado == "pendiente";
        // Qué intento registrar en la parada, si la lectura lo es.
        let intento: Option<(&str, Option<&DatosPrueba<'_>>)> = match accion {
            "cargar" => {
                if !entrega {
                    return Err(conflicto(
                        "Este bulto es una recogida: no se carga en el almacén",
                    ));
                }
                if estado == "en_reparto" {
                    return Err(conflicto("Este bulto ya está cargado"));
                }
                if estado != "preparado" && estado != "devuelto_almacen" {
                    return Err(conflicto(
                        "Este bulto no se puede cargar en su estado actual",
                    ));
                }
                None
            }
            "entregar" => {
                if !entrega {
                    return Err(conflicto("Este bulto es una recogida, no una entrega"));
                }
                if !pendiente {
                    return Err(conflicto("Este bulto ya no está pendiente de entrega"));
                }
                let receptor = datos.receptor.as_ref().ok_or_else(|| {
                    ErrorNucleo::validacion(
                        "receptor",
                        "una entrega necesita quién recibe, su documento y su firma (RN-02)",
                    )
                })?;
                Some(("entregado", Some(receptor)))
            }
            "no_entregado" => {
                if !pendiente {
                    return Err(conflicto("Este bulto ya no está pendiente"));
                }
                let resultado = datos.resultado.map(str::trim).unwrap_or("");
                if resultado.is_empty() || resultado == "entregado" {
                    return Err(ErrorNucleo::validacion(
                        "resultado",
                        "ausente, rechazado, sin_firma, direccion_erronea u otro",
                    ));
                }
                Some((resultado, None))
            }
            "recoger" => {
                if entrega {
                    return Err(conflicto("Este bulto es una entrega, no una recogida"));
                }
                if !pendiente {
                    return Err(conflicto("Este bulto ya se ha recogido"));
                }
                Some(("entregado", None))
            }
            _ => {
                if estado == "devuelto_almacen" {
                    return Err(conflicto("Este bulto ya se ha devuelto al almacén"));
                }
                if estado == "recibido" {
                    return Err(conflicto("Este bulto ya está entregado"));
                }
                if estado != "en_reparto" && estado != "problema" {
                    return Err(conflicto("Este bulto no ha salido del almacén"));
                }
                None
            }
        };
        let mut aviso = None;
        let mut aviso_flota = None;
        let mut numero = None;
        if accion != "no_entregado" && datos.justificante.is_some_and(|j| !j.trim().is_empty()) {
            return Err(ErrorNucleo::validacion(
                "justificante",
                "la foto del justificante solo acompaña a una entrega fallida",
            ));
        }
        let mut documento = None;
        if let Some((resultado, prueba)) = intento {
            let antes = repo::paradas_de_ruta(&mut tx, ruta.id).await?.len();
            let hecho = self
                .intento_del_actor(
                    &mut tx,
                    &ctx,
                    actor,
                    bulto.parada.id,
                    resultado,
                    observaciones,
                    prueba,
                    datos.justificante,
                    almacen,
                )
                .await?;
            let hecho = hecho.map(|(_, a)| aviso_flota = a);
            if let Err(detalle) = hecho {
                return Err(denegar(
                    tx,
                    actor,
                    Accion::Modificacion,
                    crate::servicio::ENTIDAD_PARADA,
                    Some(bulto.parada.id),
                    detalle,
                    permiso::MIS_ENTREGAS_REGISTRAR,
                )
                .await);
            }
            numero = Some(repo::intentos_de_paquete(&mut tx, paquete_id).await?);
            let otros = repo::paquetes_de_parada(&mut tx, bulto.parada.id)
                .await?
                .len()
                - 1;
            if resultado == "entregado" {
                documento = prueba.map(|p| {
                    let tipo = p.documento_tipo.trim().to_uppercase();
                    let numero = crate::dominio::numero_documento(p.documento_numero)
                        .map(|n| crate::dominio::enmascarar_documento(&n))
                        .unwrap_or_default();
                    format!("{tipo} {numero}")
                });
                if otros > 0 {
                    aviso = Some(format!(
                        "Cuenta también para {otros} bulto{} más de esta parada",
                        if otros == 1 { "" } else { "s" }
                    ));
                }
            } else if repo::paradas_de_ruta(&mut tx, ruta.id).await?.len() > antes {
                aviso = Some("Se volverá a intentar al final de la ruta".into());
            } else if entrega {
                aviso = Some("Último intento: vuelve al almacén al terminar la ruta".into());
            }
        } else if accion == "devolver_almacen" {
            aviso = Some("Entra en el almacén al terminar la ruta".into());
        }
        let (lectura_id, momento) = repo::registrar_lectura(
            &mut tx,
            paquete_id,
            ruta.id,
            Some(bulto.parada.id),
            actor.usuario_id,
            accion,
            observaciones,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Alta,
                ENTIDAD_LECTURA,
                lectura_id,
            )
            .con_despues(json!({
                "codigo_qr": datos.codigo_qr,
                "accion": accion,
                "ruta_id": ruta.id,
            })),
        )
        .await?;
        // Estado después de la lectura, con la ruta y la parada al día.
        let ruta_ahora = repo::ruta_por_id(&mut tx, ruta.id, false)
            .await?
            .map(|r| r.estado)
            .unwrap_or(ruta.estado);
        let bulto_ahora = bultos_de_ruta(&mut tx, ruta.id)
            .await?
            .into_iter()
            .find(|b| b.paquete_id == paquete_id);
        let lecturas = ultimas_lecturas(&mut tx, ruta.id).await?;
        let estado = bulto_ahora.map_or(estado, |b| {
            estado_bulto(
                &b.accion,
                &b.parada.estado,
                &ruta_ahora,
                lecturas.get(&paquete_id).map(String::as_str),
            )
        });
        let codigo_qr = envios_if::codigo_qr_de_paquete(&mut tx, paquete_id)
            .await?
            .unwrap_or_default();
        let envio = match bulto.parada.orden_id {
            Some(orden_id) => envios_if::destino_de_orden(&mut tx, orden_id)
                .await?
                .map(|d| d.codigo)
                .unwrap_or_default(),
            None => String::new(),
        };
        tx.commit().await?;
        Ok(Lectura {
            codigo_qr,
            envio,
            estado,
            momento,
            intento: numero,
            aviso,
            documento,
            aviso_flota,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estado_de_un_bulto_de_entrega() {
        assert_eq!(
            estado_bulto("entregar", "pendiente", "planificada", None),
            "preparado"
        );
        assert_eq!(
            estado_bulto("entregar", "pendiente", "en_curso", Some("cargar")),
            "en_reparto"
        );
        assert_eq!(
            estado_bulto("entregar", "completada", "en_curso", Some("cargar")),
            "recibido"
        );
        assert_eq!(
            estado_bulto("entregar", "fallida", "en_curso", Some("cargar")),
            "problema"
        );
        assert_eq!(
            estado_bulto(
                "entregar",
                "pendiente",
                "en_curso",
                Some("devolver_almacen")
            ),
            "devuelto_almacen"
        );
        assert_eq!(
            estado_bulto("entregar", "anulada", "finalizada", None),
            "devuelto_almacen"
        );
        assert_eq!(
            estado_bulto("entregar", "anulada", "en_curso", None),
            "cancelado"
        );
    }

    #[test]
    fn estado_de_un_bulto_de_recogida() {
        assert_eq!(
            estado_bulto("recoger", "pendiente", "en_curso", None),
            "registrado"
        );
        assert_eq!(
            estado_bulto("recoger", "completada", "en_curso", None),
            "en_reparto"
        );
        assert_eq!(
            estado_bulto("recoger", "completada", "finalizada", None),
            "devuelto_almacen"
        );
        assert_eq!(
            estado_bulto("recoger", "fallida", "en_curso", None),
            "problema"
        );
    }

    fn ruta(id: u64, fecha: NaiveDate, estado: &str) -> FilaRuta {
        FilaRuta {
            codigo_servicio: None,
            id,
            fecha,
            vehiculo_id: 1,
            repartidor_id: 1,
            zona_id: None,
            estado: estado.into(),
            distancia_estimada_m: None,
            duracion_estimada_s: None,
            inicio_real: None,
            fin_real: None,
            version: 0,
        }
    }

    #[test]
    fn elige_la_ruta_en_curso_la_de_hoy_o_la_proxima() {
        let hoy = NaiveDate::from_ymd_opt(2026, 12, 18).expect("fecha");
        let ayer = hoy - Duration::days(1);
        let manana = hoy + Duration::days(1);
        let r = |v: Vec<FilaRuta>| ruta_del_dia(v, hoy).map(|r| r.id);
        assert_eq!(
            r(vec![ruta(1, hoy, "planificada"), ruta(2, ayer, "en_curso")]),
            Some(2)
        );
        assert_eq!(
            r(vec![
                ruta(1, ayer, "finalizada"),
                ruta(3, hoy, "finalizada")
            ]),
            Some(3)
        );
        assert_eq!(
            r(vec![
                ruta(4, manana + Duration::days(1), "planificada"),
                ruta(5, manana, "planificada")
            ]),
            Some(5)
        );
        assert_eq!(r(vec![ruta(6, hoy, "cancelada")]), None);
    }
}
