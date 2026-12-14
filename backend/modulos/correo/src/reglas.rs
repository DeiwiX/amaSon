//! Reglas del filtro del correo externo (RF-99, PI-88): las gestiona quien tiene el permiso
//! `correo.reglas_gestionar` (administración, según la matriz aprobada).
//!
//! Son reglas globales: se aplican a todo el correo que llega de fuera, antes de decidir si se
//! entrega, va al spam o entra como solicitud (RF-98). Las reglas de cada buzón que prevé el
//! modelo (`correo_regla.buzon_id`) quedan para más adelante. Cada cambio se apunta en la
//! auditoría con el antes y el después.

use chrono::{DateTime, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::filtro::{self, AccionRegla, Condicion};
use crate::repositorio::{self as repo, DatosRegla, FilaRegla};
use crate::servicio::ServicioCorreo;
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "correo_regla";
/// Prioridad por defecto (columna `prioridad`).
pub const PRIORIDAD_POR_DEFECTO: i16 = 100;

/// Una regla del filtro.
#[derive(Debug, Clone)]
pub struct ReglaFiltro {
    pub id: u64,
    pub nombre: String,
    /// `None` si la condición guardada no se entiende (no se aplica).
    pub condicion: Option<Condicion>,
    /// `None` si la acción guardada no se entiende.
    pub accion: Option<AccionRegla>,
    pub prioridad: i16,
    pub activa: bool,
    pub creada_en: DateTime<Utc>,
    pub modificada_en: Option<DateTime<Utc>>,
}

impl From<FilaRegla> for ReglaFiltro {
    fn from(f: FilaRegla) -> Self {
        Self {
            id: f.id,
            nombre: f.nombre,
            condicion: Condicion::desde_json(&f.condicion),
            accion: AccionRegla::desde_texto(&f.accion),
            prioridad: f.prioridad,
            activa: f.activa,
            creada_en: f.creado_en,
            modificada_en: f.actualizado_en,
        }
    }
}

/// Regla nueva.
#[derive(Debug, Clone)]
pub struct NuevaRegla<'a> {
    pub nombre: &'a str,
    pub condicion: Condicion,
    pub accion: AccionRegla,
    /// Menor primero. Por defecto, [`PRIORIDAD_POR_DEFECTO`].
    pub prioridad: Option<i16>,
    /// Por defecto, activa.
    pub activa: Option<bool>,
}

/// Cambios en una regla. Lo que va a `None` no se toca.
#[derive(Debug, Clone, Default)]
pub struct CambiosRegla<'a> {
    pub nombre: Option<&'a str>,
    pub condicion: Option<Condicion>,
    pub accion: Option<AccionRegla>,
    pub prioridad: Option<i16>,
    pub activa: Option<bool>,
}

fn prioridad(p: i16) -> Resultado<i16> {
    if (0..=1000).contains(&p) {
        Ok(p)
    } else {
        Err(ErrorNucleo::validacion(
            "prioridad",
            "debe estar entre 0 y 1000 (menor se aplica antes)",
        ))
    }
}

fn instantanea(
    nombre: &str,
    condicion: &str,
    accion: &str,
    prioridad: i16,
    activa: bool,
) -> serde_json::Value {
    json!({
        "nombre": nombre,
        "condicion": serde_json::from_str::<serde_json::Value>(condicion).unwrap_or(serde_json::Value::Null),
        "accion": accion,
        "prioridad": prioridad,
        "activa": activa,
    })
}

impl ServicioCorreo {
    /// Comprueba `correo.reglas_gestionar`; si falta, apunta el intento y devuelve 403.
    async fn exigir_reglas(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
        actor: &Sujeto,
        accion: Accion,
    ) -> Resultado<bool> {
        let matriz = interfaz::matriz_vigente(tx).await?;
        if matriz.puede(actor, permiso::REGLAS_GESTIONAR, None) {
            return Ok(true);
        }
        auditoria::registrar(
            tx,
            &Apunte::new(CODIGO, accion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_resultado(ResultadoAccion::Denegado),
        )
        .await?;
        Ok(false)
    }

    fn prohibido() -> ErrorNucleo {
        ErrorNucleo::Prohibido {
            permiso: permiso::REGLAS_GESTIONAR.to_string(),
        }
    }

    /// Lista las reglas del filtro, por orden de aplicación (permiso `correo.reglas_gestionar`).
    pub async fn listar_reglas(&self, actor: &Sujeto) -> Resultado<Vec<ReglaFiltro>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        matriz.exigir(actor, permiso::REGLAS_GESTIONAR, None)?;
        Ok(repo::reglas_globales(&mut conexion, false)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Crea una regla y devuelve su identificador (permiso `correo.reglas_gestionar`).
    pub async fn crear_regla(&self, actor: &Sujeto, nueva: &NuevaRegla<'_>) -> Resultado<u64> {
        let nombre = filtro::nombre_de_regla(nueva.nombre)?;
        let prioridad = prioridad(nueva.prioridad.unwrap_or(PRIORIDAD_POR_DEFECTO))?;
        let condicion = nueva.condicion.a_json().to_string();
        let datos = DatosRegla {
            nombre: &nombre,
            condicion: &condicion,
            accion: nueva.accion.como_texto(),
            prioridad,
            activa: nueva.activa.unwrap_or(true),
        };
        let mut tx = self.pool.begin().await?;
        if !self.exigir_reglas(&mut tx, actor, Accion::Alta).await? {
            tx.commit().await?;
            return Err(Self::prohibido());
        }
        let id = repo::crear_regla(&mut tx, &datos, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_despues(instantanea(
                    datos.nombre,
                    datos.condicion,
                    datos.accion,
                    datos.prioridad,
                    datos.activa,
                )),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Cambia una regla (permiso `correo.reglas_gestionar`).
    pub async fn modificar_regla(
        &self,
        actor: &Sujeto,
        id: u64,
        cambios: &CambiosRegla<'_>,
    ) -> Resultado<()> {
        if cambios.nombre.is_none()
            && cambios.condicion.is_none()
            && cambios.accion.is_none()
            && cambios.prioridad.is_none()
            && cambios.activa.is_none()
        {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica al menos un dato que cambiar",
            ));
        }
        let nombre = cambios.nombre.map(filtro::nombre_de_regla).transpose()?;
        let nueva_prioridad = cambios.prioridad.map(prioridad).transpose()?;
        let mut tx = self.pool.begin().await?;
        if !self
            .exigir_reglas(&mut tx, actor, Accion::Modificacion)
            .await?
        {
            tx.commit().await?;
            return Err(Self::prohibido());
        }
        let fila = repo::regla_global_bloqueando(&mut tx, id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("regla".into()))?;
        let antes = instantanea(
            &fila.nombre,
            &fila.condicion,
            &fila.accion,
            fila.prioridad,
            fila.activa,
        );
        let condicion = match &cambios.condicion {
            Some(c) => c.a_json().to_string(),
            None => fila.condicion.clone(),
        };
        let datos = DatosRegla {
            nombre: nombre.as_deref().unwrap_or(&fila.nombre),
            condicion: &condicion,
            accion: match cambios.accion {
                Some(a) => a.como_texto(),
                None => fila.accion.as_str(),
            },
            prioridad: nueva_prioridad.unwrap_or(fila.prioridad),
            activa: cambios.activa.unwrap_or(fila.activa),
        };
        repo::modificar_regla(&mut tx, id, &datos, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_antes(antes)
                .con_despues(instantanea(
                    datos.nombre,
                    datos.condicion,
                    datos.accion,
                    datos.prioridad,
                    datos.activa,
                )),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Borra una regla (permiso `correo.reglas_gestionar`). Para dejar de aplicarla sin
    /// perderla, se desactiva con [`Self::modificar_regla`].
    pub async fn borrar_regla(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        if !self
            .exigir_reglas(&mut tx, actor, Accion::Eliminacion)
            .await?
        {
            tx.commit().await?;
            return Err(Self::prohibido());
        }
        let fila = repo::regla_global_bloqueando(&mut tx, id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("regla".into()))?;
        repo::borrar_regla(&mut tx, id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_antes(instantanea(
                    &fila.nombre,
                    &fila.condicion,
                    &fila.accion,
                    fila.prioridad,
                    fila.activa,
                )),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
