//! Mantenimiento de los vehículos (RF-137, aprobado el 16 dic 2026; PI-111).
//!
//! - Cada entrada en el taller (revisión, ITV, avería u otra) guarda taller, fechas de entrada y
//!   salida, kilómetros, coste y factura.
//! - Mientras una entrada no tiene salida, el vehículo está «en el taller» y no se puede
//!   asignar; al registrar la salida de la última vuelve a estar disponible.
//! - Al registrar una entrada o su salida se pueden poner los kilómetros del vehículo (solo
//!   suben) y las fechas de la próxima revisión y de la próxima ITV, de las que se avisará a
//!   Logística (ver [`crate::avisos`]).
//! - La factura del taller se archiva en la gestión documental como documento de Logística y no
//!   se borra (RNF-08): si se adjunta otra, la anterior sigue guardada allí.

use chrono::NaiveDate;
use docs::almacen::Almacen;
use docs::interfaz::{FichaDocumento, FicheroAjeno};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};

use crate::dominio::{self, Estado, Situacion, TipoMantenimiento};
use crate::repositorio::{self as repo, DatosMantenimiento, FilaMantenimiento};
use crate::servicio::{
    Contexto, Pagina, ServicioFlota, denegar, opcional, sin_permiso, validar_paginacion,
};
use crate::vehiculos::{comprobar_taller, no_encontrado as vehiculo_no_encontrado};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "flota_mantenimiento";

/// Datos de una entrada en el taller.
#[derive(Debug, Clone)]
pub struct NuevoMantenimiento<'a> {
    pub taller_id: Option<u64>,
    pub tipo: TipoMantenimiento,
    pub entrada: NaiveDate,
    /// Sin salida, el vehículo queda en el taller.
    pub salida: Option<NaiveDate>,
    pub kilometros: Option<u32>,
    pub coste_cent: Option<i64>,
    /// Por defecto, `EUR`.
    pub moneda: Option<&'a str>,
    pub descripcion: Option<&'a str>,
    pub proxima_revision: Option<NaiveDate>,
    pub proxima_itv: Option<NaiveDate>,
}

/// Cambios en una entrada (por ejemplo, registrar la salida). Lo que va a `None` no se toca;
/// `Some(None)` borra el dato opcional.
#[derive(Debug, Clone, Default)]
pub struct CambiosMantenimiento<'a> {
    pub taller_id: Option<Option<u64>>,
    pub tipo: Option<TipoMantenimiento>,
    pub entrada: Option<NaiveDate>,
    pub salida: Option<Option<NaiveDate>>,
    pub kilometros: Option<Option<u32>>,
    pub coste_cent: Option<Option<i64>>,
    pub moneda: Option<&'a str>,
    pub descripcion: Option<&'a str>,
    /// Próximas fechas del vehículo (solo se ponen, no se borran desde aquí).
    pub proxima_revision: Option<NaiveDate>,
    pub proxima_itv: Option<NaiveDate>,
}

impl CambiosMantenimiento<'_> {
    fn vacios(&self) -> bool {
        self.taller_id.is_none()
            && self.tipo.is_none()
            && self.entrada.is_none()
            && self.salida.is_none()
            && self.kilometros.is_none()
            && self.coste_cent.is_none()
            && self.moneda.is_none()
            && self.descripcion.is_none()
            && self.proxima_revision.is_none()
            && self.proxima_itv.is_none()
    }
}

/// Filtros y página del listado.
#[derive(Debug, Clone)]
pub struct FiltroListado {
    pub orden: Option<String>,
    pub vehiculo_id: Option<u64>,
    /// Solo los que siguen en el taller.
    pub abiertos: bool,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListado {
    fn default() -> Self {
        Self {
            orden: None,
            vehiculo_id: None,
            abiertos: false,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Entrada en el taller tal como se muestra.
pub type Mantenimiento = FilaMantenimiento;

/// Factura que se adjunta a una entrada en el taller.
#[derive(Debug, Clone)]
pub struct Factura<'a> {
    pub nombre: &'a str,
    pub tipo_mime: Option<&'a str>,
    pub contenido: &'a [u8],
}

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("mantenimiento".into())
}

fn para_auditoria(d: &DatosMantenimiento<'_>) -> Value {
    json!({
        "taller_id": d.taller_id,
        "tipo": d.tipo,
        "entrada": d.entrada,
        "salida": d.salida,
        "kilometros": d.kilometros,
        "coste_cent": d.coste_cent,
        "moneda": d.moneda,
        "descripcion": d.descripcion,
    })
}

impl ServicioFlota {
    /// Entradas en el taller, de la más reciente a la más antigua (permiso
    /// `flota.vehiculos_ver`).
    pub async fn listar_mantenimientos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado,
    ) -> Resultado<Pagina<Mantenimiento>> {
        let orden = Orden::analizar(filtro.orden.as_deref(), repo::ORDEN_MANTENIMIENTOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::VEHICULOS_VER)? {
            return Ok(Pagina {
                datos: Vec::new(),
                pagina: filtro.pagina,
                tam: filtro.tam,
                total: 0,
            });
        }
        let (datos, total) = repo::listar_mantenimientos(
            &mut conexion,
            &repo::FiltroMantenimientos {
                orden,
                vehiculo_id: filtro.vehiculo_id,
                abiertos: filtro.abiertos,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Registra una entrada en el taller de un vehículo de alta (permiso
    /// `flota.mantenimientos_gestionar`). Devuelve su identificador.
    pub async fn registrar_mantenimiento(
        &self,
        actor: &Sujeto,
        vehiculo_id: u64,
        datos: &NuevoMantenimiento<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::MANTENIMIENTOS_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "vehiculo_id": vehiculo_id, "tipo": datos.tipo.como_texto() }),
                permiso::MANTENIMIENTOS_GESTIONAR,
            )
            .await);
        }
        let vehiculo = repo::vehiculo_por_id(&mut tx, vehiculo_id, true)
            .await?
            .ok_or_else(vehiculo_no_encontrado)?;
        if vehiculo.estado == Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "el vehículo está de baja: reactívalo antes de registrar mantenimientos".into(),
            ));
        }
        dominio::fechas_de_taller(datos.entrada, datos.salida)?;
        let coste = dominio::coste(datos.coste_cent)?;
        let moneda = dominio::moneda(datos.moneda)?;
        let descripcion = opcional("descripcion", datos.descripcion, 2000)?;
        if let Some(t) = datos.taller_id {
            comprobar_taller(&mut tx, t).await?;
        }
        let guardar = DatosMantenimiento {
            taller_id: datos.taller_id,
            tipo: datos.tipo.como_texto(),
            entrada: datos.entrada,
            salida: datos.salida,
            kilometros: datos.kilometros,
            coste_cent: coste,
            moneda: &moneda,
            descripcion: descripcion.as_deref(),
        };
        let id =
            repo::crear_mantenimiento(&mut tx, vehiculo_id, &guardar, actor.usuario_id).await?;
        if datos.salida.is_none() && vehiculo.situacion != Situacion::EnTaller.como_texto() {
            repo::cambiar_situacion(
                &mut tx,
                vehiculo_id,
                Situacion::EnTaller.como_texto(),
                actor.usuario_id,
            )
            .await?;
        }
        repo::actualizar_tras_taller(
            &mut tx,
            vehiculo_id,
            datos.kilometros,
            datos.proxima_revision,
            datos.proxima_itv,
            actor.usuario_id,
        )
        .await?;
        let mut despues = para_auditoria(&guardar);
        despues["vehiculo_id"] = json!(vehiculo_id);
        despues["proxima_revision"] = json!(datos.proxima_revision);
        despues["proxima_itv"] = json!(datos.proxima_itv);
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Alta, ENTIDAD, id)
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Cambia una entrada en el taller, por ejemplo para registrar la salida, el coste o las
    /// próximas fechas (permiso `flota.mantenimientos_gestionar`). Pone el vehículo en el taller
    /// o disponible según queden entradas sin salida.
    pub async fn modificar_mantenimiento(
        &self,
        actor: &Sujeto,
        id: u64,
        cambios: &CambiosMantenimiento<'_>,
    ) -> Resultado<()> {
        if cambios.vacios() {
            return Err(ErrorNucleo::validacion(
                "cambios",
                "no hay nada que cambiar",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::MANTENIMIENTOS_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                Value::Null,
                permiso::MANTENIMIENTOS_GESTIONAR,
            )
            .await);
        }
        let fila = repo::mantenimiento_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let vehiculo = repo::vehiculo_por_id(&mut tx, fila.vehiculo_id, true)
            .await?
            .ok_or_else(vehiculo_no_encontrado)?;
        if vehiculo.estado == Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "el vehículo está de baja: reactívalo antes de cambiar sus mantenimientos".into(),
            ));
        }
        let taller_id = match cambios.taller_id {
            Some(Some(t)) if Some(t) != fila.taller_id => {
                comprobar_taller(&mut tx, t).await?;
                Some(t)
            }
            Some(t) => t,
            None => fila.taller_id,
        };
        let entrada = cambios.entrada.unwrap_or(fila.entrada);
        let salida = cambios.salida.unwrap_or(fila.salida);
        dominio::fechas_de_taller(entrada, salida)?;
        let coste = match cambios.coste_cent {
            Some(c) => dominio::coste(c)?,
            None => fila.coste_cent,
        };
        let moneda = match cambios.moneda {
            Some(m) => dominio::moneda(Some(m))?,
            None => fila.moneda.clone(),
        };
        let descripcion = match cambios.descripcion {
            Some(t) => opcional("descripcion", Some(t), 2000)?,
            None => fila.descripcion.clone(),
        };
        let tipo = cambios
            .tipo
            .map(TipoMantenimiento::como_texto)
            .unwrap_or(fila.tipo.as_str());
        let kilometros = cambios.kilometros.unwrap_or(fila.kilometros);
        let guardar = DatosMantenimiento {
            taller_id,
            tipo,
            entrada,
            salida,
            kilometros,
            coste_cent: coste,
            moneda: &moneda,
            descripcion: descripcion.as_deref(),
        };
        let mut antes = para_auditoria(&DatosMantenimiento {
            taller_id: fila.taller_id,
            tipo: &fila.tipo,
            entrada: fila.entrada,
            salida: fila.salida,
            kilometros: fila.kilometros,
            coste_cent: fila.coste_cent,
            moneda: &fila.moneda,
            descripcion: fila.descripcion.as_deref(),
        });
        // Las fechas que se cambian quedan con su valor anterior en el apunte (QA-46, RNF-08).
        if cambios.proxima_revision.is_some() {
            antes["proxima_revision"] = json!(vehiculo.proxima_revision);
        }
        if cambios.proxima_itv.is_some() {
            antes["proxima_itv"] = json!(vehiculo.proxima_itv);
        }
        repo::modificar_mantenimiento(&mut tx, id, &guardar, actor.usuario_id).await?;
        let otros_abiertos = repo::abiertos_de(&mut tx, fila.vehiculo_id, Some(id)).await?;
        let en_taller = salida.is_none() || otros_abiertos > 0;
        let situacion = if en_taller {
            Situacion::EnTaller
        } else {
            Situacion::Disponible
        };
        let cambia_situacion = if en_taller {
            vehiculo.situacion != Situacion::EnTaller.como_texto()
        } else {
            vehiculo.situacion == Situacion::EnTaller.como_texto()
        };
        if cambia_situacion {
            repo::cambiar_situacion(
                &mut tx,
                fila.vehiculo_id,
                situacion.como_texto(),
                actor.usuario_id,
            )
            .await?;
        }
        repo::actualizar_tras_taller(
            &mut tx,
            fila.vehiculo_id,
            kilometros,
            cambios.proxima_revision,
            cambios.proxima_itv,
            actor.usuario_id,
        )
        .await?;
        let mut despues = para_auditoria(&guardar);
        despues["proxima_revision"] = json!(cambios.proxima_revision);
        despues["proxima_itv"] = json!(cambios.proxima_itv);
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Modificacion, ENTIDAD, id)
                .con_antes(antes)
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Adjunta la factura del taller a una entrada (permiso `flota.mantenimientos_gestionar`).
    /// Devuelve el identificador del documento.
    pub async fn adjuntar_factura(
        &self,
        actor: &Sujeto,
        id: u64,
        almacen: &Almacen,
        factura: &Factura<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::MANTENIMIENTOS_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "factura": factura.nombre }),
                permiso::MANTENIMIENTOS_GESTIONAR,
            )
            .await);
        }
        let fila = repo::mantenimiento_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let documento_id = docs::interfaz::guardar_documento(
            &mut tx,
            almacen,
            &FicheroAjeno {
                modulo: CODIGO,
                nombre: factura.nombre,
                tipo_mime: factura.tipo_mime,
                contenido: factura.contenido,
                subido_por: Some(actor.usuario_id),
                departamento_id: ctx.logistica,
            },
        )
        .await?;
        repo::poner_factura(&mut tx, id, documento_id, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Modificacion, ENTIDAD, id)
                .con_antes(json!({ "documento_id": fila.documento_id }))
                .con_despues(json!({ "documento_id": documento_id, "nombre": factura.nombre })),
        )
        .await?;
        tx.commit().await?;
        Ok(documento_id)
    }

    /// Descarga la factura de una entrada en el taller (permiso `flota.vehiculos_ver`). La
    /// descarga queda en la auditoría.
    pub async fn descargar_factura(
        &self,
        actor: &Sujeto,
        id: u64,
        almacen: &Almacen,
    ) -> Resultado<(FichaDocumento, Vec<u8>)> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_VER) {
            return Err(sin_permiso(permiso::VEHICULOS_VER));
        }
        let fila = repo::mantenimiento_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let documento_id = fila
            .documento_id
            .ok_or_else(|| ErrorNucleo::NoEncontrado("factura".into()))?;
        let resultado = docs::interfaz::contenido_documento(&mut tx, almacen, documento_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Descarga, ENTIDAD, id)
                .con_despues(json!({ "documento_id": documento_id })),
        )
        .await?;
        tx.commit().await?;
        Ok(resultado)
    }
}
