//! Bases de la flota: de dónde salen los vehículos y sus rutas fijas (hoja del cliente, 21 dic
//! 2026; PI-24, PI-34; ADR-0027).
//!
//! Se ven y se gestionan con los mismos permisos que los vehículos y los talleres. El código de
//! una base no cambia una vez creada: los vehículos y las rutas la citan por él. Una base con
//! vehículos o rutas de alta no se da de baja, y una base que algún vehículo o ruta cita no se
//! elimina (la base de datos también lo impide). `MLG` es la base por defecto: no se da de baja
//! ni se elimina.

use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use terceros::clientes::DatosDireccion;
use terceros::interfaz::Direccion;

use crate::dominio::{self, Estado};
use crate::permiso;
use crate::repositorio::{self as repo, FilaBase};
use crate::servicio::{Contexto, ServicioFlota, denegar, opcional, sin_permiso};

const ENTIDAD: &str = "flota_base";

/// Datos de una base tal como llegan. En una modificación, lo que va a `None` no se toca;
/// `direccion: Some(None)` la quita.
#[derive(Debug, Clone, Default)]
pub struct DatosBaseEntrada<'a> {
    pub codigo: Option<&'a str>,
    pub nombre: Option<&'a str>,
    pub direccion: Option<Option<DatosDireccion<'a>>>,
}

/// Base tal como se muestra.
#[derive(Debug, Clone)]
pub struct Base {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub direccion: Option<Direccion>,
    /// Vehículos de alta que salen de ella.
    pub vehiculos: u64,
    /// Rutas fijas de alta que salen de ella.
    pub rutas: u64,
    pub estado: String,
    pub fecha_alta: chrono::NaiveDate,
    pub fecha_baja: Option<chrono::NaiveDate>,
    pub motivo_baja: Option<String>,
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("base".into())
}

async fn base(conexion: &mut sqlx::MySqlConnection, f: FilaBase) -> Resultado<Base> {
    let direccion = match f.direccion_id {
        Some(id) => terceros::interfaz::direccion(conexion, id).await?,
        None => None,
    };
    Ok(Base {
        id: f.id,
        codigo: f.codigo,
        nombre: f.nombre,
        direccion,
        vehiculos: u64::try_from(f.vehiculos).unwrap_or(0),
        rutas: u64::try_from(f.rutas).unwrap_or(0),
        estado: f.estado,
        fecha_alta: f.fecha_alta,
        fecha_baja: f.fecha_baja,
        motivo_baja: f.motivo_baja,
    })
}

fn nombre(valor: Option<&str>) -> Resultado<String> {
    opcional("nombre", valor, 100)?
        .ok_or_else(|| ErrorNucleo::validacion("nombre", "es obligatorio"))
}

impl ServicioFlota {
    /// Bases, de alta o de baja (permiso `flota.vehiculos_ver`).
    pub async fn listar_bases(
        &self,
        actor: &Sujeto,
        estado: Option<Estado>,
    ) -> Resultado<Vec<Base>> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::VEHICULOS_VER)? {
            return Ok(Vec::new());
        }
        let filas = repo::listar_bases(&mut conexion, estado.map(Estado::como_texto)).await?;
        let mut bases = Vec::with_capacity(filas.len());
        for f in filas {
            bases.push(base(&mut conexion, f).await?);
        }
        Ok(bases)
    }

    /// Una base (permiso `flota.vehiculos_ver`).
    pub async fn consultar_base(&self, actor: &Sujeto, id: u64) -> Resultado<Base> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_VER) {
            return Err(sin_permiso(permiso::VEHICULOS_VER));
        }
        let fila = repo::base_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        base(&mut conexion, fila).await
    }

    /// Da de alta una base (permiso `flota.vehiculos_crear`). Devuelve su identificador.
    pub async fn crear_base(&self, actor: &Sujeto, datos: &DatosBaseEntrada<'_>) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_CREAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "codigo": datos.codigo }),
                permiso::VEHICULOS_CREAR,
            )
            .await);
        }
        let codigo = dominio::base(
            datos
                .codigo
                .ok_or_else(|| ErrorNucleo::validacion("codigo", "es obligatorio"))?,
        )
        .map_err(|_| {
            ErrorNucleo::validacion(
                "codigo",
                "debe tener de 2 a 10 letras o cifras, sin espacios",
            )
        })?;
        let nombre = nombre(datos.nombre)?;
        if repo::codigo_base_usado(&mut tx, &codigo).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "ya existe una base con el código {codigo}"
            )));
        }
        let direccion = match &datos.direccion {
            Some(Some(d)) => {
                Some(terceros::interfaz::crear_direccion(&mut tx, d, actor.usuario_id).await?)
            }
            _ => None,
        };
        let id = repo::crear_base(
            &mut tx,
            &codigo,
            &nombre,
            direccion.as_ref().map(|(id, _)| *id),
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Alta, ENTIDAD, id).con_despues(json!({
                "codigo": codigo,
                "nombre": nombre,
                "direccion": direccion.as_ref().map(|(_, d)| format!("{}, {} {}", d.linea1, d.codigo_postal, d.localidad)),
            })),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Modifica el nombre o la dirección de una base de alta (permiso `flota.vehiculos_modificar`).
    /// El código no cambia: si se manda otro, es un error.
    pub async fn modificar_base(
        &self,
        actor: &Sujeto,
        id: u64,
        cambios: &DatosBaseEntrada<'_>,
    ) -> Resultado<()> {
        if cambios.codigo.is_none() && cambios.nombre.is_none() && cambios.direccion.is_none() {
            return Err(ErrorNucleo::validacion(
                "cambios",
                "no hay nada que cambiar",
            ));
        }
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
        let fila = repo::base_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        if fila.estado == Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "la base está de baja: reactívala antes de modificarla".into(),
            ));
        }
        if let Some(c) = cambios.codigo
            && !c.trim().eq_ignore_ascii_case(&fila.codigo)
        {
            return Err(ErrorNucleo::validacion(
                "codigo",
                "el código de una base no se cambia: los vehículos y las rutas la citan por él",
            ));
        }
        let nombre = match cambios.nombre {
            Some(n) => nombre(Some(n))?,
            None => fila.nombre.clone(),
        };
        let direccion_id = match &cambios.direccion {
            None => fila.direccion_id,
            Some(None) => None,
            Some(Some(d)) => match fila.direccion_id {
                Some(dir) => {
                    terceros::interfaz::modificar_direccion(&mut tx, dir, d, actor.usuario_id)
                        .await?;
                    Some(dir)
                }
                None => Some(
                    terceros::interfaz::crear_direccion(&mut tx, d, actor.usuario_id)
                        .await?
                        .0,
                ),
            },
        };
        repo::modificar_base(&mut tx, id, &nombre, direccion_id, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Modificacion, ENTIDAD, id)
                .con_antes(json!({ "nombre": fila.nombre, "direccion_id": fila.direccion_id }))
                .con_despues(json!({ "nombre": nombre, "direccion_id": direccion_id })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja (`baja = true`) o reactiva una base (permiso `flota.vehiculos_dar_baja`). No se
    /// da de baja la base por defecto ni una base con vehículos o rutas de alta.
    pub async fn cambiar_estado_base(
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
        let fila = repo::base_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let de_baja = fila.estado == Estado::Baja.como_texto();
        if baja == de_baja {
            return Err(ErrorNucleo::Conflicto(if baja {
                "la base ya está de baja".into()
            } else {
                "la base no está de baja".into()
            }));
        }
        if baja && fila.codigo == dominio::BASE_DEFECTO {
            return Err(ErrorNucleo::Conflicto(format!(
                "{} es la base por defecto de los vehículos: no se puede dar de baja",
                fila.codigo
            )));
        }
        if baja && (fila.vehiculos > 0 || fila.rutas > 0) {
            return Err(ErrorNucleo::Conflicto(format!(
                "de la base {} salen {} vehículos y {} rutas fijas de alta: pásalos a otra base o \
                 dalos de baja antes",
                fila.codigo, fila.vehiculos, fila.rutas
            )));
        }
        repo::cambiar_estado_base(&mut tx, id, baja, motivo.as_deref(), actor.usuario_id).await?;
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

    /// Elimina definitivamente una base de baja que ningún vehículo ni ruta cita (permiso
    /// `flota.vehiculos_eliminar`; RNF-08).
    pub async fn eliminar_base(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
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
        let fila = repo::base_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        if fila.estado != Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede eliminar una base dada de baja".into(),
            ));
        }
        let (vehiculos, rutas) = repo::usos_de_base(&mut tx, &fila.codigo).await?;
        if vehiculos > 0 || rutas > 0 {
            return Err(ErrorNucleo::Conflicto(format!(
                "la base {} figura en {vehiculos} vehículos y {rutas} rutas fijas (también de \
                 baja): no se puede eliminar",
                fila.codigo
            )));
        }
        if !repo::eliminar_base(&mut tx, id).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "la base {} tiene registros asociados: no se puede eliminar",
                fila.codigo
            )));
        }
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Eliminacion, ENTIDAD, id)
                .con_antes(json!({ "codigo": fila.codigo, "nombre": fila.nombre })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
