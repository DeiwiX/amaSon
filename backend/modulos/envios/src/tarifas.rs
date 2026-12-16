//! Mantenimiento de las tarifas de envío (RF-24, RL2 §3) **[PROVISIONAL · PI-15]**.
//!
//! Logística da de alta tramos por tipo de paquete, modalidad y peso, con fecha de entrada en
//! vigor, y cierra los que dejan de valer (permiso `envios.tarifas_gestionar`). Un tramo nunca se
//! borra ni se cambia su precio: se cierra y se da de alta otro, para que los envíos ya
//! contratados conserven el precio con el que se cotizaron (RNF-08). Los tramos del mismo tipo y
//! modalidad no pueden solaparse en peso mientras estén vigentes.

use chrono::{NaiveDate, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::CODIGO;
use crate::permiso;
use crate::repositorio::{self as repo, DatosTramo, FilaTramoTarifa};
use crate::servicio::{
    DEPARTAMENTO_ENVIOS, ServicioEnvios, denegar_en, permitido, prohibido, tiene_permiso,
};

const ENTIDAD_TARIFA: &str = "envios_tarifa";
/// Modalidades de la tabla de tarifas.
pub const MODALIDADES: [&str; 3] = ["domicilio", "punto_recogida", "devolucion"];

/// Tramo de tarifa.
pub type TramoTarifa = FilaTramoTarifa;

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

/// Comprueba un tramo nuevo (reglas puras).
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
    if !(0..=10_000_000).contains(&t.precio_cent) {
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

impl ServicioEnvios {
    /// Tramos de tarifa; con `solo_vigentes`, los que valen hoy o más adelante.
    pub async fn listar_tarifas(
        &self,
        actor: &Sujeto,
        solo_vigentes: bool,
    ) -> Resultado<Vec<TramoTarifa>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !tiene_permiso(&matriz, actor, permiso::TARIFAS_GESTIONAR) {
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
        let tipo = repo::tipo_paquete_por_codigo(&mut tx, t.tipo_paquete, hoy)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::validacion("tipo_paquete", "no es un tipo de paquete de alta")
            })?;
        if let Some(max) = tipo.peso_max_g
            && t.peso_hasta_g.is_none_or(|h| h > max)
        {
            return Err(ErrorNucleo::validacion(
                "peso_hasta_g",
                format!("el tipo admite como mucho {max} g"),
            ));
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
        let mut pasado = tramo("domicilio", 0, None, 1);
        pasado.vigente_desde = hoy.pred_opt();
        assert!(validar_tramo(&pasado, hoy).is_err());
    }
}
