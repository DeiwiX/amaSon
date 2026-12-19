//! Tipos de paquete y tarifas de envío por tramos (RF-23, RF-24, PI-15).
//!
//! PI-15 (respuesta de Logística, 17 dic 2026): todo configurable. Logística mantiene los tipos
//! de paquete (tamaño y peso máximos) y, para cada tipo y modalidad, tramos de peso con su precio
//! y su fecha de entrada en vigor (permiso `envios.tarifas_gestionar`). Rescatado de la PR 100.
//!
//! Reglas:
//! - Un tramo nunca se borra ni cambia de precio: se cierra y se da de alta otro, para que los
//!   envíos ya contratados conserven el precio con el que se cotizaron (RNF-08).
//! - Los tramos vigentes del mismo tipo y modalidad no se solapan en peso.
//! - Un tipo de paquete se da de baja con motivo y se puede reactivar (PI-98); de baja no se
//!   ofrece al cotizar ni admite tramos nuevos.
//!
//! - Los extras (seguro, entrega urgente… «y otros conceptos que defina Logística», PI-15) son un
//!   catálogo que mantiene Logística, cada uno con un precio fijo que se suma al del tramo al
//!   cotizar y contratar (QA-32). Como los tramos, su precio no cambia: se da de baja y se crea
//!   otro; el envío guarda el precio con el que se contrató.

use chrono::{NaiveDate, Utc};
use ident::interfaz;
use ident::permisos::{Alcance, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::CODIGO;
use crate::permiso;
use crate::repositorio::{self as repo, DatosTipoPaquete, DatosTramo};
use crate::servicio::{DEPARTAMENTO_ENVIOS, ServicioEnvios, denegar_en, permitido, prohibido};

pub use crate::repositorio::{
    FilaExtra as Extra, FilaTipoPaquete as TipoPaquete, FilaTramoTarifa as TramoTarifa,
};

const ENTIDAD_TARIFA: &str = "envios_tarifa";
const ENTIDAD_TIPO: &str = "envios_tipo_paquete";
const ENTIDAD_EXTRA: &str = "envios_extra";

/// Como mucho, extras distintos en un envío.
const MAXIMO_EXTRAS: usize = 10;

/// Modalidades de la tabla de tarifas.
pub const MODALIDADES: [&str; 3] = ["domicilio", "punto_recogida", "devolucion"];

/// Precio máximo de un tramo: 100 000 €.
const PRECIO_MAXIMO_CENT: i64 = 10_000_000;

/// Tramo nuevo.
#[derive(Debug, Clone)]
pub struct NuevoTramo<'a> {
    pub tipo_paquete: &'a str,
    pub modalidad: &'a str,
    pub peso_desde_g: u32,
    pub peso_hasta_g: Option<u32>,
    pub precio_cent: i64,
    /// Por defecto, hoy.
    pub vigente_desde: Option<NaiveDate>,
}

/// Tipo de paquete nuevo.
#[derive(Debug, Clone)]
pub struct NuevoTipoPaquete<'a> {
    pub codigo: &'a str,
    pub nombre: &'a str,
    pub peso_max_g: Option<u32>,
    pub largo_max_mm: Option<u32>,
    pub ancho_max_mm: Option<u32>,
    pub alto_max_mm: Option<u32>,
}

/// Comprueba un tramo nuevo (reglas puras) y devuelve su fecha de entrada en vigor.
pub fn validar_tramo(t: &NuevoTramo<'_>, hoy: NaiveDate) -> Resultado<NaiveDate> {
    if !MODALIDADES.contains(&t.modalidad) {
        return Err(ErrorNucleo::validacion(
            "modalidad",
            "debe ser domicilio, punto_recogida o devolucion",
        ));
    }
    if let Some(h) = t.peso_hasta_g
        && h <= t.peso_desde_g
    {
        return Err(ErrorNucleo::validacion(
            "peso_hasta_g",
            "debe ser mayor que el peso desde",
        ));
    }
    if !(0..=PRECIO_MAXIMO_CENT).contains(&t.precio_cent) {
        return Err(ErrorNucleo::validacion(
            "precio_cent",
            "debe estar entre 0 y 100 000 €",
        ));
    }
    let desde = t.vigente_desde.unwrap_or(hoy);
    if desde < hoy {
        return Err(ErrorNucleo::validacion(
            "vigente_desde",
            "no puede ser anterior a hoy: las tarifas pasadas no se cambian",
        ));
    }
    Ok(desde)
}

/// Comprueba un tipo de paquete nuevo (reglas puras) y devuelve su código normalizado.
pub fn validar_tipo(t: &NuevoTipoPaquete<'_>) -> Resultado<String> {
    let codigo = t.codigo.trim().to_uppercase();
    if codigo.is_empty()
        || codigo.len() > 20
        || !codigo
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(ErrorNucleo::validacion(
            "codigo",
            "de 1 a 20 caracteres: letras sin tilde, números y guion bajo",
        ));
    }
    let nombre = t.nombre.trim();
    if nombre.is_empty() || nombre.chars().count() > 60 {
        return Err(ErrorNucleo::validacion(
            "nombre",
            "es obligatorio y admite hasta 60 caracteres",
        ));
    }
    for (campo, valor) in [
        ("peso_max_g", t.peso_max_g),
        ("largo_max_mm", t.largo_max_mm),
        ("ancho_max_mm", t.ancho_max_mm),
        ("alto_max_mm", t.alto_max_mm),
    ] {
        if valor == Some(0) {
            return Err(ErrorNucleo::validacion(campo, "debe ser mayor que cero"));
        }
    }
    Ok(codigo)
}

/// Extra nuevo.
#[derive(Debug, Clone)]
pub struct NuevoExtra<'a> {
    pub codigo: &'a str,
    pub nombre: &'a str,
    pub precio_cent: i64,
}

/// Comprueba un extra nuevo (reglas puras) y devuelve su código normalizado.
pub fn validar_extra(x: &NuevoExtra<'_>) -> Resultado<String> {
    let codigo = validar_tipo(&NuevoTipoPaquete {
        codigo: x.codigo,
        nombre: x.nombre,
        peso_max_g: None,
        largo_max_mm: None,
        ancho_max_mm: None,
        alto_max_mm: None,
    })?;
    if !(0..=PRECIO_MAXIMO_CENT).contains(&x.precio_cent) {
        return Err(ErrorNucleo::validacion(
            "precio_cent",
            "debe estar entre 0 y 100 000 €",
        ));
    }
    Ok(codigo)
}

/// Extras que pide un envío: códigos de alta, sin repetir, en la moneda del tramo. Lista vacía si
/// no pide ninguno.
pub async fn extras_pedidos(
    conexion: &mut MySqlConnection,
    codigos: &[String],
    moneda: &str,
) -> Resultado<Vec<Extra>> {
    if codigos.len() > MAXIMO_EXTRAS {
        return Err(ErrorNucleo::validacion(
            "extras",
            format!("como mucho {MAXIMO_EXTRAS} extras"),
        ));
    }
    let mut elegidos: Vec<Extra> = Vec::new();
    for c in codigos {
        let codigo = c.trim().to_uppercase();
        if elegidos.iter().any(|x| x.codigo == codigo) {
            continue;
        }
        let extra = repo::extra_por_codigo(conexion, &codigo)
            .await?
            .filter(|x| x.estado == "alta")
            .ok_or_else(|| {
                ErrorNucleo::validacion("extras", format!("{codigo} no es un extra disponible"))
            })?;
        if extra.moneda != moneda {
            return Err(ErrorNucleo::validacion(
                "extras",
                format!("{codigo} no está en la moneda de la tarifa ({moneda})"),
            ));
        }
        elegidos.push(extra);
    }
    Ok(elegidos)
}

/// Tramo que se aplica a un paquete de un tipo, modalidad y peso en una fecha.
pub async fn tramo_aplicable(
    conexion: &mut MySqlConnection,
    tipo_paquete_id: u64,
    modalidad: &str,
    peso_g: u32,
    dia: NaiveDate,
) -> Resultado<Option<TramoTarifa>> {
    repo::tramo_aplicable(conexion, tipo_paquete_id, modalidad, peso_g, dia).await
}

impl ServicioEnvios {
    /// Tipos de paquete; con `solo_alta`, los que se pueden usar. Es público: se ofrece al
    /// cotizar un envío sin sesión (RF-145).
    pub async fn listar_tipos_paquete(&self, solo_alta: bool) -> Resultado<Vec<TipoPaquete>> {
        let mut conexion = self.pool.acquire().await?;
        repo::listar_tipos_paquete(&mut conexion, solo_alta).await
    }

    /// Da de alta un tipo de paquete.
    pub async fn crear_tipo_paquete(
        &self,
        actor: &Sujeto,
        t: &NuevoTipoPaquete<'_>,
    ) -> Resultado<TipoPaquete> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::TARIFAS_GESTIONAR) {
            return Err(denegar_en(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_TIPO,
                None,
                json!({ "codigo": t.codigo }),
                permiso::TARIFAS_GESTIONAR,
            )
            .await);
        }
        let codigo = validar_tipo(t)?;
        if repo::tipo_paquete_por_codigo(&mut tx, &codigo)
            .await?
            .is_some()
        {
            return Err(ErrorNucleo::Conflicto(
                "ya hay un tipo de paquete con ese código".into(),
            ));
        }
        let datos = DatosTipoPaquete {
            codigo: &codigo,
            nombre: t.nombre.trim(),
            peso_max_g: t.peso_max_g,
            largo_max_mm: t.largo_max_mm,
            ancho_max_mm: t.ancho_max_mm,
            alto_max_mm: t.alto_max_mm,
        };
        let id = repo::crear_tipo_paquete(&mut tx, &datos, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_TIPO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "codigo": codigo,
                    "nombre": datos.nombre,
                    "peso_max_g": t.peso_max_g,
                    "largo_max_mm": t.largo_max_mm,
                    "ancho_max_mm": t.ancho_max_mm,
                    "alto_max_mm": t.alto_max_mm,
                })),
        )
        .await?;
        let fila = repo::tipo_paquete_por_codigo(&mut tx, &codigo)
            .await?
            .ok_or_else(|| ErrorNucleo::Interno("tipo de paquete recién creado".into()))?;
        tx.commit().await?;
        Ok(fila)
    }

    /// Da de baja (con motivo) o reactiva un tipo de paquete (PI-98).
    pub async fn cambiar_alta_tipo_paquete(
        &self,
        actor: &Sujeto,
        codigo: &str,
        alta: bool,
        motivo: Option<&str>,
    ) -> Resultado<TipoPaquete> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::TARIFAS_GESTIONAR) {
            return Err(denegar_en(
                tx,
                actor,
                if alta {
                    Accion::Modificacion
                } else {
                    Accion::Baja
                },
                ENTIDAD_TIPO,
                None,
                json!({ "codigo": codigo }),
                permiso::TARIFAS_GESTIONAR,
            )
            .await);
        }
        let tipo = repo::tipo_paquete_por_codigo(&mut tx, codigo.trim())
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("tipo de paquete".into()))?;
        let motivo = motivo.map(str::trim).filter(|m| !m.is_empty());
        if alta == (tipo.estado == "alta") {
            return Err(ErrorNucleo::Conflicto(if alta {
                "ese tipo de paquete ya está de alta".into()
            } else {
                "ese tipo de paquete ya está de baja".into()
            }));
        }
        if !alta && motivo.is_none_or(|m| m.chars().count() > 255) {
            return Err(ErrorNucleo::validacion(
                "motivo",
                "la baja necesita un motivo de hasta 255 caracteres",
            ));
        }
        repo::cambiar_alta_tipo_paquete(&mut tx, tipo.id, alta, motivo, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(
                CODIGO,
                if alta {
                    Accion::Modificacion
                } else {
                    Accion::Baja
                },
                ENTIDAD_TIPO,
            )
            .con_usuario(actor.usuario_id)
            .con_entidad_id(tipo.id)
            .con_departamento(departamento)
            .con_antes(json!({ "estado": tipo.estado }))
            .con_despues(json!({
                "estado": if alta { "alta" } else { "baja" },
                "motivo": motivo,
            })),
        )
        .await?;
        let fila = repo::tipo_paquete_por_codigo(&mut tx, &tipo.codigo)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("tipo de paquete".into()))?;
        tx.commit().await?;
        Ok(fila)
    }

    /// Extras; con `solo_alta`, los que se pueden contratar. Es público: se ofrecen al cotizar.
    pub async fn listar_extras(&self, solo_alta: bool) -> Resultado<Vec<Extra>> {
        let mut conexion = self.pool.acquire().await?;
        repo::listar_extras(&mut conexion, solo_alta).await
    }

    /// Da de alta un extra (permiso `envios.tarifas_gestionar`; RF-24, PI-15).
    pub async fn crear_extra(&self, actor: &Sujeto, x: &NuevoExtra<'_>) -> Resultado<Extra> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::TARIFAS_GESTIONAR) {
            return Err(denegar_en(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_EXTRA,
                None,
                json!({ "codigo": x.codigo }),
                permiso::TARIFAS_GESTIONAR,
            )
            .await);
        }
        let codigo = validar_extra(x)?;
        if repo::extra_por_codigo(&mut tx, &codigo).await?.is_some() {
            return Err(ErrorNucleo::Conflicto(
                "ya hay un extra con ese código".into(),
            ));
        }
        let nombre = x.nombre.trim();
        let id =
            repo::crear_extra(&mut tx, &codigo, nombre, x.precio_cent, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_EXTRA)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "codigo": codigo,
                    "nombre": nombre,
                    "precio_cent": x.precio_cent,
                })),
        )
        .await?;
        let fila = repo::extra_por_codigo(&mut tx, &codigo)
            .await?
            .ok_or_else(|| ErrorNucleo::Interno("extra recién creado".into()))?;
        tx.commit().await?;
        Ok(fila)
    }

    /// Da de baja (con motivo) o reactiva un extra (PI-98).
    pub async fn cambiar_alta_extra(
        &self,
        actor: &Sujeto,
        codigo: &str,
        alta: bool,
        motivo: Option<&str>,
    ) -> Resultado<Extra> {
        let accion = if alta {
            Accion::Modificacion
        } else {
            Accion::Baja
        };
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::TARIFAS_GESTIONAR) {
            return Err(denegar_en(
                tx,
                actor,
                accion,
                ENTIDAD_EXTRA,
                None,
                json!({ "codigo": codigo }),
                permiso::TARIFAS_GESTIONAR,
            )
            .await);
        }
        let extra = repo::extra_por_codigo(&mut tx, &codigo.trim().to_uppercase())
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("extra".into()))?;
        if alta == (extra.estado == "alta") {
            return Err(ErrorNucleo::Conflicto(if alta {
                "ese extra ya está de alta".into()
            } else {
                "ese extra ya está de baja".into()
            }));
        }
        let motivo = motivo.map(str::trim).filter(|m| !m.is_empty());
        if !alta && motivo.is_none_or(|m| m.chars().count() > 255) {
            return Err(ErrorNucleo::validacion(
                "motivo",
                "la baja necesita un motivo de hasta 255 caracteres",
            ));
        }
        repo::cambiar_alta_extra(&mut tx, extra.id, alta, motivo, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, ENTIDAD_EXTRA)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(extra.id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": extra.estado }))
                .con_despues(json!({
                    "estado": if alta { "alta" } else { "baja" },
                    "motivo": motivo,
                })),
        )
        .await?;
        let fila = repo::extra_por_codigo(&mut tx, &extra.codigo)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("extra".into()))?;
        tx.commit().await?;
        Ok(fila)
    }

    /// Tramos de tarifa; con `solo_vigentes`, los que valen hoy o más adelante.
    pub async fn listar_tarifas(
        &self,
        actor: &Sujeto,
        solo_vigentes: bool,
    ) -> Resultado<Vec<TramoTarifa>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        // Consultar basta con tener el permiso con cualquier ámbito: las tarifas son de
        // Logística, pero no tienen datos de nadie. Cambiarlas exige que el ámbito cubra
        // Logística (el jefe de otro departamento solo las ve).
        if matriz.alcance(actor, permiso::TARIFAS_GESTIONAR) == Alcance::Ninguno {
            return Err(prohibido(permiso::TARIFAS_GESTIONAR));
        }
        repo::listar_tramos(&mut conexion, solo_vigentes, Utc::now().date_naive()).await
    }

    /// Da de alta un tramo de tarifa.
    pub async fn crear_tarifa(&self, actor: &Sujeto, t: &NuevoTramo<'_>) -> Resultado<TramoTarifa> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::TARIFAS_GESTIONAR) {
            return Err(denegar_en(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_TARIFA,
                None,
                json!({ "tipo_paquete": t.tipo_paquete }),
                permiso::TARIFAS_GESTIONAR,
            )
            .await);
        }
        let hoy = Utc::now().date_naive();
        let desde = validar_tramo(t, hoy)?;
        let tipo = repo::tipo_paquete_por_codigo(&mut tx, t.tipo_paquete.trim())
            .await?
            .filter(|tipo| tipo.estado == "alta")
            .ok_or_else(|| {
                ErrorNucleo::validacion("tipo_paquete", "no es un tipo de paquete de alta")
            })?;
        if let Some(max) = tipo.peso_max_g {
            if t.peso_desde_g >= max {
                return Err(ErrorNucleo::validacion(
                    "peso_desde_g",
                    format!("el tipo admite como mucho {max} g"),
                ));
            }
            if t.peso_hasta_g.is_some_and(|h| h > max) {
                return Err(ErrorNucleo::validacion(
                    "peso_hasta_g",
                    format!("el tipo admite como mucho {max} g"),
                ));
            }
        }
        let datos = DatosTramo {
            tipo_paquete_id: tipo.id,
            modalidad: t.modalidad,
            peso_desde_g: t.peso_desde_g,
            peso_hasta_g: t.peso_hasta_g,
            precio_cent: t.precio_cent,
            moneda: "EUR",
            vigente_desde: desde,
        };
        if repo::tramo_solapado(&mut tx, &datos).await? {
            return Err(ErrorNucleo::Conflicto(
                "se solapa con un tramo vigente: ciérralo antes".into(),
            ));
        }
        let id = repo::crear_tramo(&mut tx, &datos, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_TARIFA)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "tipo_paquete": tipo.codigo,
                    "modalidad": t.modalidad,
                    "peso_desde_g": t.peso_desde_g,
                    "peso_hasta_g": t.peso_hasta_g,
                    "precio_cent": t.precio_cent,
                    "vigente_desde": desde.to_string(),
                })),
        )
        .await?;
        let fila = repo::tramo_por_id(&mut tx, id)
            .await?
            .ok_or_else(|| ErrorNucleo::Interno("tramo recién creado".into()))?;
        tx.commit().await?;
        Ok(fila)
    }

    /// Cierra un tramo: deja de valer después de `hasta` (por defecto, hoy).
    pub async fn cerrar_tarifa(
        &self,
        actor: &Sujeto,
        id: u64,
        hasta: Option<NaiveDate>,
    ) -> Resultado<TramoTarifa> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::TARIFAS_GESTIONAR) {
            return Err(denegar_en(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_TARIFA,
                Some(id),
                json!({ "cambio": "cerrar" }),
                permiso::TARIFAS_GESTIONAR,
            )
            .await);
        }
        let hoy = Utc::now().date_naive();
        let hasta = hasta.unwrap_or(hoy);
        let tramo = repo::tramo_por_id(&mut tx, id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("tarifa".into()))?;
        if tramo.vigente_hasta.is_some_and(|h| h < hoy) {
            return Err(ErrorNucleo::Conflicto("esa tarifa ya está cerrada".into()));
        }
        if hasta < hoy || hasta < tramo.vigente_desde {
            return Err(ErrorNucleo::validacion(
                "vigente_hasta",
                "no puede ser anterior a hoy ni a la entrada en vigor",
            ));
        }
        repo::cerrar_tramo(&mut tx, id, hasta, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_TARIFA)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(json!({ "vigente_hasta": tramo.vigente_hasta.map(|f| f.to_string()) }))
                .con_despues(json!({ "vigente_hasta": hasta.to_string() })),
        )
        .await?;
        let fila = repo::tramo_por_id(&mut tx, id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("tarifa".into()))?;
        tx.commit().await?;
        Ok(fila)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tramo(modalidad: &str, desde: u32, hasta: Option<u32>, precio: i64) -> NuevoTramo<'_> {
        NuevoTramo {
            tipo_paquete: "PAQ_PEQ",
            modalidad,
            peso_desde_g: desde,
            peso_hasta_g: hasta,
            precio_cent: precio,
            vigente_desde: None,
        }
    }

    #[test]
    fn valida_los_tramos() {
        let hoy = NaiveDate::from_ymd_opt(2026, 12, 16).expect("fecha");
        assert_eq!(
            validar_tramo(&tramo("domicilio", 0, Some(2000), 595), hoy).ok(),
            Some(hoy)
        );
        assert!(validar_tramo(&tramo("avion", 0, None, 1), hoy).is_err());
        assert!(validar_tramo(&tramo("domicilio", 2000, Some(2000), 1), hoy).is_err());
        assert!(validar_tramo(&tramo("domicilio", 0, None, -1), hoy).is_err());
        assert!(validar_tramo(&tramo("domicilio", 0, None, PRECIO_MAXIMO_CENT + 1), hoy).is_err());
        let mut pasado = tramo("domicilio", 0, None, 1);
        pasado.vigente_desde = hoy.pred_opt();
        assert!(validar_tramo(&pasado, hoy).is_err());
    }

    #[test]
    fn valida_los_tipos_de_paquete() {
        let tipo = |codigo, nombre, peso| NuevoTipoPaquete {
            codigo,
            nombre,
            peso_max_g: peso,
            largo_max_mm: None,
            ancho_max_mm: None,
            alto_max_mm: None,
        };
        assert_eq!(
            validar_tipo(&tipo(" paq_xl ", "Paquete XL", Some(40_000))).ok(),
            Some("PAQ_XL".to_string())
        );
        assert!(validar_tipo(&tipo("", "Sin código", None)).is_err());
        assert!(validar_tipo(&tipo("PAQ-XL", "Guion", None)).is_err());
        assert!(validar_tipo(&tipo("CAJA", " ", None)).is_err());
        assert!(validar_tipo(&tipo("CAJA", "Caja", Some(0))).is_err());
    }
}
