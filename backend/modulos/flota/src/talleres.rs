//! Talleres externos (PI-26: taller asignado; RF-137; PI-98).
//!
//! Se ven con el permiso de ver vehículos y se gestionan con los mismos permisos que los
//! vehículos (matriz de permisos: «vehículos y talleres»). La dirección del taller queda fuera de
//! esta primera versión: basta con el nombre y el contacto.

use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use terceros::dominio as reglas;

use crate::dominio::Estado;
use crate::permiso;
use crate::repositorio::{self as repo, DatosTaller, FilaTaller};
use crate::servicio::{Contexto, ServicioFlota, denegar, opcional};

const ENTIDAD: &str = "flota_taller";

/// Datos de un taller tal como llegan. En una modificación, lo que va a `None` no se toca y un
/// texto vacío borra el dato opcional.
#[derive(Debug, Clone, Default)]
pub struct DatosTallerEntrada<'a> {
    pub nombre: Option<&'a str>,
    pub documento_fiscal: Option<&'a str>,
    pub telefono: Option<&'a str>,
    pub email: Option<&'a str>,
}

/// Taller tal como se muestra.
pub type Taller = FilaTaller;

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("taller".into())
}

fn para_auditoria(d: &DatosTaller<'_>) -> Value {
    json!({
        "nombre": d.nombre,
        "documento_fiscal": d.documento_fiscal,
        "telefono": d.telefono,
        "email": d.email,
    })
}

/// Comprueba los datos opcionales de contacto: vacío = `None`.
fn contacto(
    documento: Option<&str>,
    telefono: Option<&str>,
    email: Option<&str>,
) -> Resultado<(Option<String>, Option<String>, Option<String>)> {
    let vacio = |t: Option<&str>| t.map(str::trim).filter(|t| !t.is_empty()).is_none();
    let documento = if vacio(documento) {
        None
    } else {
        Some(reglas::documento_fiscal(documento.unwrap_or_default())?)
    };
    let telefono = if vacio(telefono) {
        None
    } else {
        Some(reglas::telefono(telefono.unwrap_or_default())?)
    };
    let email =
        if vacio(email) {
            None
        } else {
            Some(reglas::email(email.unwrap_or_default()).map_err(|_| {
                ErrorNucleo::validacion("email", "debe ser una dirección de correo")
            })?)
        };
    Ok((documento, telefono, email))
}

impl ServicioFlota {
    /// Talleres, de alta o de baja (permiso `flota.vehiculos_ver`).
    pub async fn listar_talleres(
        &self,
        actor: &Sujeto,
        estado: Option<Estado>,
    ) -> Resultado<Vec<Taller>> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::VEHICULOS_VER)? {
            return Ok(Vec::new());
        }
        repo::listar_talleres(&mut conexion, estado.map(Estado::como_texto)).await
    }

    /// Da de alta un taller (permiso `flota.vehiculos_crear`). Devuelve su identificador.
    pub async fn crear_taller(
        &self,
        actor: &Sujeto,
        datos: &DatosTallerEntrada<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_CREAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "nombre": datos.nombre }),
                permiso::VEHICULOS_CREAR,
            )
            .await);
        }
        let nombre = reglas::texto("nombre", datos.nombre.unwrap_or_default(), 150)?;
        let (documento, telefono, email) =
            contacto(datos.documento_fiscal, datos.telefono, datos.email)?;
        if let Some(d) = &documento
            && repo::documento_taller_usado(&mut tx, d, None).await?
        {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un taller con ese documento fiscal".into(),
            ));
        }
        let guardar = DatosTaller {
            nombre: &nombre,
            documento_fiscal: documento.as_deref(),
            telefono: telefono.as_deref(),
            email: email.as_deref(),
        };
        let id = repo::crear_taller(&mut tx, &guardar, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Alta, ENTIDAD, id)
                .con_despues(para_auditoria(&guardar)),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Modifica un taller de alta (permiso `flota.vehiculos_modificar`).
    pub async fn modificar_taller(
        &self,
        actor: &Sujeto,
        id: u64,
        cambios: &DatosTallerEntrada<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                Value::Null,
                permiso::VEHICULOS_MODIFICAR,
            )
            .await);
        }
        let fila = repo::taller_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if fila.estado == Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "el taller está de baja: reactívalo antes de modificarlo".into(),
            ));
        }
        let nombre = match cambios.nombre {
            Some(n) => reglas::texto("nombre", n, 150)?,
            None => fila.nombre.clone(),
        };
        let (documento, telefono, email) = contacto(
            cambios
                .documento_fiscal
                .or(fila.documento_fiscal.as_deref()),
            cambios.telefono.or(fila.telefono.as_deref()),
            cambios.email.or(fila.email.as_deref()),
        )?;
        if let Some(d) = &documento
            && repo::documento_taller_usado(&mut tx, d, Some(id)).await?
        {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un taller con ese documento fiscal".into(),
            ));
        }
        let guardar = DatosTaller {
            nombre: &nombre,
            documento_fiscal: documento.as_deref(),
            telefono: telefono.as_deref(),
            email: email.as_deref(),
        };
        let antes = para_auditoria(&DatosTaller {
            nombre: &fila.nombre,
            documento_fiscal: fila.documento_fiscal.as_deref(),
            telefono: fila.telefono.as_deref(),
            email: fila.email.as_deref(),
        });
        repo::modificar_taller(&mut tx, id, &guardar, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Modificacion, ENTIDAD, id)
                .con_antes(antes)
                .con_despues(para_auditoria(&guardar)),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja (`baja = true`) o reactiva un taller (permiso `flota.vehiculos_dar_baja`;
    /// PI-98). Los vehículos que lo tienen asignado lo conservan.
    pub async fn cambiar_estado_taller(
        &self,
        actor: &Sujeto,
        id: u64,
        baja: bool,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let motivo = opcional("motivo", motivo, 255)?;
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let accion = if baja {
            Accion::Baja
        } else {
            Accion::Modificacion
        };
        if !ctx.puede(actor, permiso::VEHICULOS_DAR_BAJA) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(id),
                json!({ "baja": baja }),
                permiso::VEHICULOS_DAR_BAJA,
            )
            .await);
        }
        let fila = repo::taller_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let de_baja = fila.estado == Estado::Baja.como_texto();
        if baja == de_baja {
            return Err(ErrorNucleo::Conflicto(if baja {
                "el taller ya está de baja".into()
            } else {
                "el taller no está de baja".into()
            }));
        }
        repo::cambiar_estado_taller(&mut tx, id, baja, motivo.as_deref(), actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, accion, ENTIDAD, id)
                .con_antes(json!({ "estado": fila.estado }))
                .con_despues(json!({
                    "estado": if baja { "baja" } else { "alta" },
                    "motivo": motivo,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Elimina definitivamente un taller de baja que ningún vehículo ni mantenimiento cita
    /// (permiso `flota.vehiculos_eliminar`; PI-98, RNF-08).
    pub async fn eliminar_taller(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_ELIMINAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(id),
                Value::Null,
                permiso::VEHICULOS_ELIMINAR,
            )
            .await);
        }
        let fila = repo::taller_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if fila.estado != Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede eliminar un taller dado de baja".into(),
            ));
        }
        if !repo::eliminar_taller(&mut tx, id).await? {
            return Err(ErrorNucleo::Conflicto(
                "el taller figura en vehículos o mantenimientos: no se puede eliminar".into(),
            ));
        }
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Eliminacion, ENTIDAD, id)
                .con_antes(json!({ "nombre": fila.nombre })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
