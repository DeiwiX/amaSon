//! Rutas fijas: la línea que cubre cada camión, con los puntos de entrega por los que pasa en
//! orden (hoja del cliente, 21 dic 2026; ADR-0027). Una ruta pasa por varios puntos y un punto
//! puede estar en varias rutas (N:M). No es la ruta del día que planifica el sistema
//! (`reparto_ruta`, ADR-0023).
//!
//! Se ven y se gestionan con los mismos permisos que los vehículos. Una ruta sale de una base de
//! alta; un vehículo solo cubre rutas de su base. No se da de baja una ruta que cubre un vehículo
//! de alta, y no se elimina una ruta que algún vehículo o servicio cita.

use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::dominio::{self, Estado};
use crate::permiso;
use crate::repositorio::{self as repo, DatosRutaFija, FilaRutaFija};
use crate::servicio::{Contexto, ServicioFlota, denegar, opcional, sin_permiso};
use crate::vehiculos::comprobar_base;

const ENTIDAD: &str = "flota_ruta_fija";

/// Máximo de puntos en una ruta fija.
pub const MAX_PUNTOS: usize = 100;

/// Datos de una ruta fija tal como llegan. En una modificación, lo que va a `None` no se toca;
/// `puntos: Some(lista)` sustituye los puntos por los de la lista, en ese orden.
#[derive(Debug, Clone, Default)]
pub struct DatosRutaFijaEntrada<'a> {
    pub codigo: Option<&'a str>,
    pub nombre: Option<&'a str>,
    pub base: Option<&'a str>,
    pub descripcion: Option<&'a str>,
    pub puntos: Option<Vec<u64>>,
}

/// Filtros del listado de rutas fijas.
#[derive(Debug, Clone, Default)]
pub struct FiltroRutasFijas<'a> {
    pub estado: Option<Estado>,
    pub base: Option<&'a str>,
    /// Solo las rutas que pasan por este punto.
    pub punto_id: Option<u64>,
}

/// Punto de una ruta fija, en su orden.
#[derive(Debug, Clone)]
pub struct PuntoDeRuta {
    pub orden: u16,
    pub punto_id: u64,
    pub codigo: String,
    pub nombre: String,
    pub localidad: String,
}

/// Vehículo que cubre la ruta.
#[derive(Debug, Clone)]
pub struct VehiculoDeRuta {
    pub id: u64,
    pub matricula: String,
    pub estado: String,
}

/// Ruta fija tal como se muestra.
#[derive(Debug, Clone)]
pub struct RutaFija {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub base: String,
    pub descripcion: Option<String>,
    pub puntos: Vec<PuntoDeRuta>,
    pub vehiculos: Vec<VehiculoDeRuta>,
    pub estado: String,
    pub fecha_alta: chrono::NaiveDate,
    pub fecha_baja: Option<chrono::NaiveDate>,
    pub motivo_baja: Option<String>,
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("ruta fija".into())
}

/// Código de la ruta: en mayúsculas, de 2 a 20 letras, cifras o guiones, empezando por letra o
/// cifra (`MLG-R01`). Es único.
pub fn codigo_ruta(valor: &str) -> Resultado<String> {
    let v = valor.trim().to_uppercase();
    let valido = (2..=20).contains(&v.len())
        && v.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if valido {
        Ok(v)
    } else {
        Err(ErrorNucleo::validacion(
            "codigo",
            "debe tener de 2 a 20 letras, cifras o guiones, sin espacios (por ejemplo MLG-R01)",
        ))
    }
}

/// Comprueba la lista de puntos: sin repetidos, que existan y estén de alta y activos.
async fn comprobar_puntos(conexion: &mut MySqlConnection, puntos: &[u64]) -> Resultado<()> {
    if puntos.len() > MAX_PUNTOS {
        return Err(ErrorNucleo::validacion(
            "puntos",
            format!("una ruta admite hasta {MAX_PUNTOS} puntos"),
        ));
    }
    let mut vistos = std::collections::HashSet::new();
    for id in puntos {
        let Some(p) = puntos::interfaz::punto_por_id(conexion, *id).await? else {
            return Err(ErrorNucleo::validacion(
                "puntos",
                format!("no existe el punto de entrega {id}"),
            ));
        };
        if !vistos.insert(*id) {
            return Err(ErrorNucleo::validacion(
                "puntos",
                format!("el punto {} está dos veces en la ruta", p.codigo),
            ));
        }
        if !p.admite_envios {
            return Err(ErrorNucleo::validacion(
                "puntos",
                format!(
                    "el punto {} ({}) no está de alta o está desactivado",
                    p.codigo, p.nombre_comercio
                ),
            ));
        }
    }
    Ok(())
}

async fn ruta_fija(conexion: &mut MySqlConnection, f: FilaRutaFija) -> Resultado<RutaFija> {
    let mut puntos = Vec::new();
    for (punto_id, orden) in repo::puntos_de_ruta_fija(conexion, f.id).await? {
        let (codigo, nombre, localidad) =
            match puntos::interfaz::punto_por_id(conexion, punto_id).await? {
                Some(p) => (p.codigo, p.nombre_comercio, p.direccion.localidad),
                None => (String::new(), String::new(), String::new()),
            };
        puntos.push(PuntoDeRuta {
            orden,
            punto_id,
            codigo,
            nombre,
            localidad,
        });
    }
    let vehiculos = repo::vehiculos_de_ruta_fija(conexion, f.id)
        .await?
        .into_iter()
        .map(|(id, matricula, estado)| VehiculoDeRuta {
            id,
            matricula,
            estado,
        })
        .collect();
    Ok(RutaFija {
        id: f.id,
        codigo: f.codigo,
        nombre: f.nombre,
        base: f.base,
        descripcion: f.descripcion,
        puntos,
        vehiculos,
        estado: f.estado,
        fecha_alta: f.fecha_alta,
        fecha_baja: f.fecha_baja,
        motivo_baja: f.motivo_baja,
    })
}

fn para_auditoria(d: &DatosRutaFija<'_>, puntos: &[u64]) -> Value {
    json!({
        "codigo": d.codigo,
        "nombre": d.nombre,
        "base": d.base,
        "descripcion": d.descripcion,
        "puntos": puntos,
    })
}

impl ServicioFlota {
    /// Rutas fijas (permiso `flota.vehiculos_ver`).
    pub async fn listar_rutas_fijas(
        &self,
        actor: &Sujeto,
        filtro: &FiltroRutasFijas<'_>,
    ) -> Resultado<Vec<RutaFija>> {
        let base = filtro.base.map(dominio::base).transpose()?;
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::VEHICULOS_VER)? {
            return Ok(Vec::new());
        }
        let filas = repo::listar_rutas_fijas(
            &mut conexion,
            filtro.estado.map(Estado::como_texto),
            base.as_deref(),
            filtro.punto_id,
        )
        .await?;
        let mut rutas = Vec::with_capacity(filas.len());
        for f in filas {
            rutas.push(ruta_fija(&mut conexion, f).await?);
        }
        Ok(rutas)
    }

    /// Una ruta fija con sus puntos y sus vehículos (permiso `flota.vehiculos_ver`).
    pub async fn consultar_ruta_fija(&self, actor: &Sujeto, id: u64) -> Resultado<RutaFija> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_VER) {
            return Err(sin_permiso(permiso::VEHICULOS_VER));
        }
        let fila = repo::ruta_fija_por_id(&mut conexion, id)
            .await?
            .ok_or_else(no_encontrada)?;
        ruta_fija(&mut conexion, fila).await
    }

    /// Da de alta una ruta fija con sus puntos (permiso `flota.vehiculos_crear`). Devuelve su
    /// identificador.
    pub async fn crear_ruta_fija(
        &self,
        actor: &Sujeto,
        datos: &DatosRutaFijaEntrada<'_>,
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
                json!({ "codigo": datos.codigo }),
                permiso::VEHICULOS_CREAR,
            )
            .await);
        }
        let codigo = codigo_ruta(
            datos
                .codigo
                .ok_or_else(|| ErrorNucleo::validacion("codigo", "es obligatorio"))?,
        )?;
        let nombre = opcional("nombre", datos.nombre, 100)?
            .ok_or_else(|| ErrorNucleo::validacion("nombre", "es obligatorio"))?;
        let base = dominio::base(datos.base.unwrap_or(dominio::BASE_DEFECTO))?;
        comprobar_base(&mut tx, &base).await?;
        let descripcion = opcional("descripcion", datos.descripcion, 255)?;
        let puntos = datos.puntos.clone().unwrap_or_default();
        comprobar_puntos(&mut tx, &puntos).await?;
        if repo::codigo_ruta_fija_usado(&mut tx, &codigo, None).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "ya existe una ruta fija con el código {codigo}"
            )));
        }
        let guardar = DatosRutaFija {
            codigo: &codigo,
            nombre: &nombre,
            base: &base,
            descripcion: descripcion.as_deref(),
        };
        let id = repo::crear_ruta_fija(&mut tx, &guardar, actor.usuario_id).await?;
        repo::fijar_puntos_de_ruta_fija(&mut tx, id, &puntos).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Alta, ENTIDAD, id)
                .con_despues(para_auditoria(&guardar, &puntos)),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Modifica una ruta fija de alta (permiso `flota.vehiculos_modificar`). Si cambia de base,
    /// ningún vehículo de otra base puede seguir cubriéndola.
    pub async fn modificar_ruta_fija(
        &self,
        actor: &Sujeto,
        id: u64,
        cambios: &DatosRutaFijaEntrada<'_>,
    ) -> Resultado<()> {
        if cambios.codigo.is_none()
            && cambios.nombre.is_none()
            && cambios.base.is_none()
            && cambios.descripcion.is_none()
            && cambios.puntos.is_none()
        {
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
        repo::bloquear_ruta_fija(&mut tx, id).await?;
        let fila = repo::ruta_fija_por_id(&mut tx, id)
            .await?
            .ok_or_else(no_encontrada)?;
        if fila.estado == Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "la ruta está de baja: reactívala antes de modificarla".into(),
            ));
        }
        let codigo = match cambios.codigo {
            Some(c) => codigo_ruta(c)?,
            None => fila.codigo.clone(),
        };
        let nombre = match cambios.nombre {
            Some(n) => opcional("nombre", Some(n), 100)?
                .ok_or_else(|| ErrorNucleo::validacion("nombre", "es obligatorio"))?,
            None => fila.nombre.clone(),
        };
        let base = match cambios.base {
            Some(b) => {
                let base = dominio::base(b)?;
                if base != fila.base {
                    comprobar_base(&mut tx, &base).await?;
                    // Los vehículos de la ruta tienen que ser de la misma base.
                    if let Some((_, matricula, _)) = repo::vehiculos_de_ruta_fija(&mut tx, id)
                        .await?
                        .into_iter()
                        .next()
                    {
                        return Err(ErrorNucleo::Conflicto(format!(
                            "la ruta la cubre el vehículo {matricula}, de la base {}: quítasela \
                             antes de cambiar la ruta de base",
                            fila.base
                        )));
                    }
                }
                base
            }
            None => fila.base.clone(),
        };
        let descripcion = match cambios.descripcion {
            Some(d) => opcional("descripcion", Some(d), 255)?,
            None => fila.descripcion.clone(),
        };
        let antes_puntos: Vec<u64> = repo::puntos_de_ruta_fija(&mut tx, id)
            .await?
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        let puntos = match &cambios.puntos {
            Some(lista) => {
                comprobar_puntos(&mut tx, lista).await?;
                lista.clone()
            }
            None => antes_puntos.clone(),
        };
        if repo::codigo_ruta_fija_usado(&mut tx, &codigo, Some(id)).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "ya existe una ruta fija con el código {codigo}"
            )));
        }
        let guardar = DatosRutaFija {
            codigo: &codigo,
            nombre: &nombre,
            base: &base,
            descripcion: descripcion.as_deref(),
        };
        let antes = para_auditoria(
            &DatosRutaFija {
                codigo: &fila.codigo,
                nombre: &fila.nombre,
                base: &fila.base,
                descripcion: fila.descripcion.as_deref(),
            },
            &antes_puntos,
        );
        repo::modificar_ruta_fija(&mut tx, id, &guardar, actor.usuario_id).await?;
        if cambios.puntos.is_some() {
            repo::fijar_puntos_de_ruta_fija(&mut tx, id, &puntos).await?;
        }
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Modificacion, ENTIDAD, id)
                .con_antes(antes)
                .con_despues(para_auditoria(&guardar, &puntos)),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja (`baja = true`) o reactiva una ruta fija (permiso `flota.vehiculos_dar_baja`).
    /// No se da de baja una ruta que cubre un vehículo de alta; para reactivarla, su base tiene
    /// que estar de alta.
    pub async fn cambiar_estado_ruta_fija(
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
        repo::bloquear_ruta_fija(&mut tx, id).await?;
        let fila = repo::ruta_fija_por_id(&mut tx, id)
            .await?
            .ok_or_else(no_encontrada)?;
        let de_baja = fila.estado == Estado::Baja.como_texto();
        if baja == de_baja {
            return Err(ErrorNucleo::Conflicto(if baja {
                "la ruta ya está de baja".into()
            } else {
                "la ruta no está de baja".into()
            }));
        }
        if baja {
            let activos: Vec<String> = repo::vehiculos_de_ruta_fija(&mut tx, id)
                .await?
                .into_iter()
                .filter(|(_, _, e)| e == Estado::Alta.como_texto())
                .map(|(_, m, _)| m)
                .collect();
            if !activos.is_empty() {
                return Err(ErrorNucleo::Conflicto(format!(
                    "la ruta la cubren vehículos de alta ({}): quítasela antes de darla de baja",
                    activos.join(", ")
                )));
            }
        } else {
            comprobar_base(&mut tx, &fila.base).await?;
        }
        repo::cambiar_estado_ruta_fija(&mut tx, id, baja, motivo.as_deref(), actor.usuario_id)
            .await?;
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

    /// Elimina definitivamente una ruta fija de baja que ningún vehículo ni servicio cita
    /// (permiso `flota.vehiculos_eliminar`; RNF-08). Sus puntos se van con ella.
    pub async fn eliminar_ruta_fija(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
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
        repo::bloquear_ruta_fija(&mut tx, id).await?;
        let fila = repo::ruta_fija_por_id(&mut tx, id)
            .await?
            .ok_or_else(no_encontrada)?;
        if fila.estado != Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede eliminar una ruta dada de baja".into(),
            ));
        }
        let vehiculos = repo::vehiculos_de_ruta_fija(&mut tx, id).await?;
        if !vehiculos.is_empty() {
            return Err(ErrorNucleo::Conflicto(format!(
                "la ruta figura en {} vehículos (también de baja): no se puede eliminar",
                vehiculos.len()
            )));
        }
        let puntos: Vec<u64> = repo::puntos_de_ruta_fija(&mut tx, id)
            .await?
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        if !repo::eliminar_ruta_fija(&mut tx, id).await? {
            return Err(ErrorNucleo::Conflicto(
                "la ruta tiene servicios registrados: no se puede eliminar; déjala de baja".into(),
            ));
        }
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Eliminacion, ENTIDAD, id)
                .con_antes(para_auditoria(
                    &DatosRutaFija {
                        codigo: &fila.codigo,
                        nombre: &fila.nombre,
                        base: &fila.base,
                        descripcion: fila.descripcion.as_deref(),
                    },
                    &puntos,
                )),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn codigo_de_ruta() {
        assert_eq!(codigo_ruta(" mlg-r01 ").expect("válido"), "MLG-R01");
        assert!(codigo_ruta("-R01").is_err());
        assert!(codigo_ruta("R").is_err());
        assert!(codigo_ruta("MLG R01").is_err());
        assert!(codigo_ruta("ABCDEFGHIJKLMNOPQRSTU").is_err());
    }
}
