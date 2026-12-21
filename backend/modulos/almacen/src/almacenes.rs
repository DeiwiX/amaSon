//! Almacenes y sus ubicaciones (PI-17, PI-18).
//!
//! - Los consulta quien tiene `almacen.existencias_ver`; los crea y cambia quien tiene
//!   `almacen.ubicaciones_gestionar` (matriz de permisos), sobre el departamento de almacén.
//! - Hoy hay un solo almacén, el centro logístico, pero el modelo admite varios.
//! - La dirección se guarda con `terceros` (su interfaz pública comprueba el formato, PI-97).
//! - Un almacén con existencias no se da de baja (RNF-08): antes hay que sacarlas o moverlas.
//! - Una ubicación que aparece en algún movimiento no se borra; se puede cambiar su uso.

use chrono::NaiveDate;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::Accion;
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use terceros::clientes::DatosDireccion;
use terceros::interfaz::{self as terceros_if, Direccion};

use crate::dominio::{self, EstadoFicha, TipoUbicacion};
use crate::permiso;
use crate::repositorio::{self as repo, FilaAlmacen, FilaUbicacion};
use crate::servicio::{
    DEPARTAMENTO_ALMACEN, Pagina, ServicioAlmacen, apuntar, denegar, permitido, prohibido,
    texto_largo, validar_paginacion,
};

const ENTIDAD_ALMACEN: &str = "almacen_almacen";
const ENTIDAD_UBICACION: &str = "almacen_ubicacion";

/// Almacén tal como se muestra en los listados.
#[derive(Debug, Clone, PartialEq)]
pub struct ResumenAlmacen {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub estado: String,
}

/// Ubicación de un almacén.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ubicacion {
    pub id: u64,
    /// Pasillo-estante-hueco.
    pub codigo: String,
    pub tipo: String,
    pub capacidad: Option<u32>,
}

impl From<FilaUbicacion> for Ubicacion {
    fn from(f: FilaUbicacion) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            tipo: f.tipo,
            capacidad: f.capacidad,
        }
    }
}

/// Ficha completa de un almacén.
#[derive(Debug, Clone, PartialEq)]
pub struct Almacen {
    pub resumen: ResumenAlmacen,
    pub direccion: Option<Direccion>,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
    /// Unidades guardadas, sumando todos los artículos.
    pub unidades: u64,
    pub ubicaciones: Vec<Ubicacion>,
}

fn resumen(f: &FilaAlmacen) -> ResumenAlmacen {
    ResumenAlmacen {
        id: f.id,
        codigo: f.codigo.clone(),
        nombre: f.nombre.clone(),
        estado: f.estado.clone(),
    }
}

/// Datos para dar de alta un almacén.
#[derive(Debug, Clone)]
pub struct NuevoAlmacen<'a> {
    /// Hasta 20 letras sin tilde, cifras, guiones, puntos o guiones bajos.
    pub codigo: &'a str,
    pub nombre: &'a str,
    pub direccion: DatosDireccion<'a>,
}

/// Cambios en un almacén. Lo que va a `None` no se toca. El código no cambia.
#[derive(Debug, Clone, Default)]
pub struct CambiosAlmacen<'a> {
    pub nombre: Option<&'a str>,
    pub direccion: Option<DatosDireccion<'a>>,
}

/// Datos para crear una ubicación.
#[derive(Debug, Clone)]
pub struct NuevaUbicacion<'a> {
    /// Pasillo-estante-hueco, hasta 30 caracteres.
    pub codigo: &'a str,
    pub tipo: TipoUbicacion,
    /// Unidades o bultos que caben.
    pub capacidad: Option<u32>,
}

/// Cambios en una ubicación. `capacidad: Some(None)` la borra. El código no cambia.
#[derive(Debug, Clone, Default)]
pub struct CambiosUbicacion {
    pub tipo: Option<TipoUbicacion>,
    pub capacidad: Option<Option<u32>>,
}

fn direccion_para_auditoria(d: &Direccion) -> serde_json::Value {
    json!({
        "linea1": d.linea1,
        "linea2": d.linea2,
        "codigo_postal": d.codigo_postal,
        "localidad": d.localidad,
        "provincia": d.provincia,
        "pais": d.pais,
    })
}

impl ServicioAlmacen {
    fn puede(matriz: &ident::permisos::MatrizPermisos, actor: &Sujeto, permiso: &str) -> bool {
        permitido(matriz, actor, permiso, DEPARTAMENTO_ALMACEN)
    }

    /// Lista los almacenes por código (permiso `almacen.existencias_ver`).
    pub async fn listar_almacenes(
        &self,
        actor: &Sujeto,
        estado: Option<EstadoFicha>,
        pagina: u32,
        tam: u32,
        orden: Option<&str>,
    ) -> Resultado<Pagina<ResumenAlmacen>> {
        let orden = Orden::analizar(orden, repo::ORDEN_ALMACENES)?;
        validar_paginacion(pagina, tam)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !Self::puede(&matriz, actor, permiso::EXISTENCIAS_VER) {
            return Err(prohibido(permiso::EXISTENCIAS_VER));
        }
        let (filas, total) = repo::listar_almacenes(
            &mut conexion,
            estado.map(EstadoFicha::como_texto),
            tam,
            u64::from(pagina - 1) * u64::from(tam),
            &orden,
        )
        .await?;
        Ok(Pagina {
            datos: filas.iter().map(resumen).collect(),
            pagina,
            tam,
            total,
        })
    }

    /// Devuelve un almacén con su dirección, sus ubicaciones y las unidades que guarda
    /// (permiso `almacen.existencias_ver`).
    pub async fn consultar_almacen(&self, actor: &Sujeto, almacen_id: u64) -> Resultado<Almacen> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !Self::puede(&matriz, actor, permiso::EXISTENCIAS_VER) {
            return Err(prohibido(permiso::EXISTENCIAS_VER));
        }
        let fila = repo::almacen_por_id(&mut conexion, almacen_id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("almacén".into()))?;
        let direccion = terceros_if::direccion(&mut conexion, fila.direccion_id).await?;
        let unidades = repo::unidades_en_almacen(&mut conexion, almacen_id).await?;
        let ubicaciones = repo::ubicaciones_de(&mut conexion, almacen_id).await?;
        Ok(Almacen {
            resumen: resumen(&fila),
            direccion,
            fecha_alta: fila.fecha_alta,
            fecha_baja: fila.fecha_baja,
            motivo_baja: fila.motivo_baja,
            unidades,
            ubicaciones: ubicaciones.into_iter().map(Into::into).collect(),
        })
    }

    /// Da de alta un almacén (permiso `almacen.ubicaciones_gestionar`).
    pub async fn crear_almacen(&self, actor: &Sujeto, datos: &NuevoAlmacen<'_>) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !Self::puede(&matriz, actor, permiso::UBICACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_ALMACEN,
                None,
                json!({ "cambio": "alta" }),
                permiso::UBICACIONES_GESTIONAR,
            )
            .await);
        }
        let codigo = dominio::codigo("codigo", datos.codigo, 20)?;
        let nombre = dominio::texto("nombre", datos.nombre, 100)?;
        if repo::codigo_de_almacen_usado(&mut tx, &codigo).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "ya existe un almacén con el código {codigo}"
            )));
        }
        let (direccion_id, direccion) =
            terceros_if::crear_direccion(&mut tx, &datos.direccion, actor.usuario_id).await?;
        let id =
            repo::crear_almacen(&mut tx, &codigo, &nombre, direccion_id, actor.usuario_id).await?;
        apuntar(
            &mut tx,
            actor,
            Accion::Alta,
            ENTIDAD_ALMACEN,
            id,
            None,
            Some(json!({
                "codigo": codigo,
                "nombre": nombre,
                "direccion": direccion_para_auditoria(&direccion),
            })),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Cambia el nombre o la dirección de un almacén (permiso `almacen.ubicaciones_gestionar`).
    pub async fn modificar_almacen(
        &self,
        actor: &Sujeto,
        almacen_id: u64,
        cambios: &CambiosAlmacen<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !Self::puede(&matriz, actor, permiso::UBICACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_ALMACEN,
                Some(almacen_id),
                json!({ "cambio": "modificar" }),
                permiso::UBICACIONES_GESTIONAR,
            )
            .await);
        }
        if cambios.nombre.is_none() && cambios.direccion.is_none() {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::almacen_por_id(&mut tx, almacen_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("almacén".into()))?;
        let mut antes = json!({});
        let mut despues = json!({});
        if let Some(n) = cambios.nombre {
            let nombre = dominio::texto("nombre", n, 100)?;
            repo::renombrar_almacen(&mut tx, almacen_id, &nombre, actor.usuario_id).await?;
            antes["nombre"] = json!(actual.nombre);
            despues["nombre"] = json!(nombre);
        }
        if let Some(d) = &cambios.direccion {
            let previa = terceros_if::direccion(&mut tx, actual.direccion_id).await?;
            let nueva =
                terceros_if::modificar_direccion(&mut tx, actual.direccion_id, d, actor.usuario_id)
                    .await?;
            repo::tocar_almacen(&mut tx, almacen_id, actor.usuario_id).await?;
            antes["direccion"] = previa
                .as_ref()
                .map(direccion_para_auditoria)
                .unwrap_or_default();
            despues["direccion"] = direccion_para_auditoria(&nueva);
        }
        apuntar(
            &mut tx,
            actor,
            Accion::Modificacion,
            ENTIDAD_ALMACEN,
            almacen_id,
            Some(antes),
            Some(despues),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja un almacén vacío (permiso `almacen.ubicaciones_gestionar`; PI-98).
    pub async fn dar_de_baja_almacen(
        &self,
        actor: &Sujeto,
        almacen_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        self.cambiar_estado(actor, almacen_id, true, motivo).await
    }

    /// Reactiva un almacén dado de baja (permiso `almacen.ubicaciones_gestionar`).
    pub async fn reactivar_almacen(&self, actor: &Sujeto, almacen_id: u64) -> Resultado<()> {
        self.cambiar_estado(actor, almacen_id, false, None).await
    }

    async fn cambiar_estado(
        &self,
        actor: &Sujeto,
        almacen_id: u64,
        baja: bool,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let accion = if baja { Accion::Baja } else { Accion::Alta };
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !Self::puede(&matriz, actor, permiso::UBICACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD_ALMACEN,
                Some(almacen_id),
                json!({ "cambio": if baja { "baja" } else { "reactivar" } }),
                permiso::UBICACIONES_GESTIONAR,
            )
            .await);
        }
        let motivo = texto_largo("motivo", motivo, 255)?;
        let actual = repo::almacen_por_id(&mut tx, almacen_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("almacén".into()))?;
        let de_baja = actual.estado == EstadoFicha::Baja.como_texto();
        if baja && de_baja {
            return Err(ErrorNucleo::Conflicto("el almacén ya está de baja".into()));
        }
        if !baja && !de_baja {
            return Err(ErrorNucleo::Conflicto("el almacén no está de baja".into()));
        }
        if baja {
            let unidades = repo::unidades_en_almacen(&mut tx, almacen_id).await?;
            if unidades > 0 {
                return Err(ErrorNucleo::Conflicto(format!(
                    "el almacén guarda {unidades} unidades: sácalas antes de darlo de baja"
                )));
            }
        }
        repo::cambiar_estado_almacen(
            &mut tx,
            almacen_id,
            baja,
            motivo.as_deref(),
            actor.usuario_id,
        )
        .await?;
        apuntar(
            &mut tx,
            actor,
            accion,
            ENTIDAD_ALMACEN,
            almacen_id,
            Some(json!({ "estado": actual.estado })),
            Some(json!({
                "estado": if baja { "baja" } else { "alta" },
                "motivo": motivo,
            })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Crea una ubicación en un almacén (permiso `almacen.ubicaciones_gestionar`; PI-18).
    pub async fn crear_ubicacion(
        &self,
        actor: &Sujeto,
        almacen_id: u64,
        datos: &NuevaUbicacion<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !Self::puede(&matriz, actor, permiso::UBICACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_UBICACION,
                None,
                json!({ "cambio": "alta", "almacen_id": almacen_id }),
                permiso::UBICACIONES_GESTIONAR,
            )
            .await);
        }
        let codigo = dominio::codigo("codigo", datos.codigo, 30)?;
        repo::almacen_por_id(&mut tx, almacen_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("almacén".into()))?;
        if repo::codigo_de_ubicacion_usado(&mut tx, almacen_id, &codigo).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "el almacén ya tiene la ubicación {codigo}"
            )));
        }
        let id = repo::crear_ubicacion(
            &mut tx,
            almacen_id,
            &codigo,
            datos.tipo.como_texto(),
            datos.capacidad,
            actor.usuario_id,
        )
        .await?;
        apuntar(
            &mut tx,
            actor,
            Accion::Alta,
            ENTIDAD_UBICACION,
            id,
            None,
            Some(json!({
                "almacen_id": almacen_id,
                "codigo": codigo,
                "tipo": datos.tipo.como_texto(),
                "capacidad": datos.capacidad,
            })),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Cambia el uso o la capacidad de una ubicación (permiso `almacen.ubicaciones_gestionar`).
    pub async fn modificar_ubicacion(
        &self,
        actor: &Sujeto,
        almacen_id: u64,
        ubicacion_id: u64,
        cambios: &CambiosUbicacion,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !Self::puede(&matriz, actor, permiso::UBICACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_UBICACION,
                Some(ubicacion_id),
                json!({ "cambio": "modificar" }),
                permiso::UBICACIONES_GESTIONAR,
            )
            .await);
        }
        if cambios.tipo.is_none() && cambios.capacidad.is_none() {
            return Err(ErrorNucleo::validacion(
                "tipo",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::ubicacion(&mut tx, almacen_id, ubicacion_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("ubicación".into()))?;
        let tipo = cambios
            .tipo
            .map(TipoUbicacion::como_texto)
            .unwrap_or(actual.tipo.as_str())
            .to_string();
        let capacidad = cambios.capacidad.unwrap_or(actual.capacidad);
        repo::modificar_ubicacion(&mut tx, ubicacion_id, &tipo, capacidad, actor.usuario_id)
            .await?;
        apuntar(
            &mut tx,
            actor,
            Accion::Modificacion,
            ENTIDAD_UBICACION,
            ubicacion_id,
            Some(json!({ "tipo": actual.tipo, "capacidad": actual.capacidad })),
            Some(json!({ "tipo": tipo, "capacidad": capacidad })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Borra una ubicación que ningún movimiento cita (permiso `almacen.ubicaciones_gestionar`).
    pub async fn eliminar_ubicacion(
        &self,
        actor: &Sujeto,
        almacen_id: u64,
        ubicacion_id: u64,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !Self::puede(&matriz, actor, permiso::UBICACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD_UBICACION,
                Some(ubicacion_id),
                json!({ "cambio": "eliminar" }),
                permiso::UBICACIONES_GESTIONAR,
            )
            .await);
        }
        let actual = repo::ubicacion(&mut tx, almacen_id, ubicacion_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("ubicación".into()))?;
        if !repo::eliminar_ubicacion(&mut tx, ubicacion_id).await? {
            return Err(ErrorNucleo::Conflicto(
                "la ubicación aparece en movimientos: no se puede borrar; cambia su uso".into(),
            ));
        }
        apuntar(
            &mut tx,
            actor,
            Accion::Eliminacion,
            ENTIDAD_UBICACION,
            ubicacion_id,
            Some(json!({
                "almacen_id": almacen_id,
                "codigo": actual.codigo,
                "tipo": actual.tipo,
                "capacidad": actual.capacidad,
            })),
            None,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
