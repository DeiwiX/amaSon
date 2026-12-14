//! Buzones de departamento (RF-93) y gestión de buzones (PI-87).
//!
//! Un buzón de departamento (por ejemplo `ventas@…`) lo comparten los trabajadores del
//! departamento: leen y escriben desde él con `correo.buzon_departamento_usar`, en el ámbito que
//! les da la matriz (administración, todos; el resto, el de su departamento). Lo que hacen en él
//! (leído, archivo, papelera…) lo ven todos. Al escribir desde él, el remitente es la dirección
//! del departamento y firma «Departamento (su nombre)»; queda constancia de quién lo envió en
//! `creado_por`.
//!
//! Los crea y suspende o da de baja administración (`correo.cuentas_gestionar`, PI-87). Los
//! buzones personales se crean solos (RF-95); el mismo permiso puede suspenderlos. Nada se borra
//! (RNF-08): un buzón de baja conserva su correo y deja de recibir.

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio;
use crate::repositorio as repo;
use crate::servicio::{ServicioCorreo, departamentos_accesibles, puede_usar_su_buzon};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "correo_buzon";

/// Estado de un buzón.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoBuzon {
    Activo,
    /// No envía ni recibe; se puede reactivar.
    Suspendido,
    /// No envía ni recibe; conserva su correo (RNF-08).
    Baja,
}

impl EstadoBuzon {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoBuzon::Activo => "activo",
            EstadoBuzon::Suspendido => "suspendido",
            EstadoBuzon::Baja => "baja",
        }
    }
}

/// Un buzón al que el trabajador tiene acceso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuzonAccesible {
    pub id: u64,
    pub direccion: String,
    /// `None` si es el personal.
    pub departamento: Option<DepartamentoDeBuzon>,
    pub estado: String,
    /// Correos sin leer en la bandeja de entrada.
    pub no_leidos: u64,
}

/// Departamento dueño de un buzón.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepartamentoDeBuzon {
    pub codigo: String,
    pub nombre: String,
}

impl ServicioCorreo {
    /// Buzones con los que puede trabajar el actor: el suyo (si ya existe) y los de los
    /// departamentos a los que tiene acceso, con sus no leídos.
    pub async fn mis_buzones(&self, actor: &Sujeto) -> Resultado<Vec<BuzonAccesible>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        let mut filas = Vec::new();
        if puede_usar_su_buzon(&matriz, actor)
            && let Some(propio) = repo::buzon_de_usuario(&mut conexion, actor.usuario_id).await?
        {
            filas.push(propio);
        }
        let departamentos = departamentos_accesibles(&mut conexion, &matriz, actor).await?;
        filas.extend(repo::buzones_de_departamento(&mut conexion, departamentos.as_deref()).await?);
        if filas.is_empty() && !puede_usar_su_buzon(&matriz, actor) {
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::MI_BUZON_USAR.to_string(),
            });
        }
        let todos = interfaz::departamentos(&mut conexion).await?;
        let mut buzones = Vec::with_capacity(filas.len());
        for f in filas {
            let no_leidos = repo::contar_no_leidos(&mut conexion, f.id).await?;
            buzones.push(BuzonAccesible {
                id: f.id,
                direccion: f.direccion,
                departamento: f.departamento_id.and_then(|d| {
                    todos
                        .iter()
                        .find(|x| x.id == d)
                        .map(|x| DepartamentoDeBuzon {
                            codigo: x.codigo.clone(),
                            nombre: x.nombre.clone(),
                        })
                }),
                estado: f.estado,
                no_leidos,
            });
        }
        Ok(buzones)
    }

    /// Crea el buzón de un departamento (permiso `correo.cuentas_gestionar`, RF-93, PI-87).
    ///
    /// La dirección no puede ser la de un trabajador ni la de otro buzón.
    pub async fn crear_buzon_de_departamento(
        &self,
        actor: &Sujeto,
        departamento: &str,
        direccion: &str,
    ) -> Resultado<u64> {
        let direccion = dominio::direccion("direccion", direccion)?;
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::CUENTAS_GESTIONAR, None) {
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                    .con_usuario(actor.usuario_id)
                    .con_resultado(ResultadoAccion::Denegado),
            )
            .await?;
            tx.commit().await?;
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::CUENTAS_GESTIONAR.to_string(),
            });
        }
        let depto = interfaz::departamentos(&mut tx)
            .await?
            .into_iter()
            .find(|d| d.codigo == departamento.trim() && d.de_alta)
            .ok_or_else(|| {
                ErrorNucleo::validacion(
                    "departamento",
                    "no hay un departamento de alta con ese código",
                )
            })?;
        if interfaz::trabajador_por_correo(&mut tx, &direccion)
            .await?
            .is_some()
        {
            return Err(ErrorNucleo::Conflicto(format!(
                "{direccion} es la dirección de un trabajador"
            )));
        }
        let id = repo::crear_buzon_de_departamento(&mut tx, &direccion, depto.id, actor.usuario_id)
            .await?
            .ok_or_else(|| ErrorNucleo::Conflicto(format!("{direccion} ya es de otro buzón")))?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(Some(depto.id))
                .con_despues(json!({ "direccion": direccion, "departamento": depto.codigo })),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Activa, suspende o da de baja un buzón, personal o de departamento
    /// (permiso `correo.cuentas_gestionar`, PI-87). No borra su correo (RNF-08).
    pub async fn cambiar_estado_de_buzon(
        &self,
        actor: &Sujeto,
        buzon_id: u64,
        estado: EstadoBuzon,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::CUENTAS_GESTIONAR, None) {
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                    .con_usuario(actor.usuario_id)
                    .con_entidad_id(buzon_id)
                    .con_resultado(ResultadoAccion::Denegado),
            )
            .await?;
            tx.commit().await?;
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::CUENTAS_GESTIONAR.to_string(),
            });
        }
        let fila = repo::buzon_por_id(&mut tx, buzon_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("buzón".into()))?;
        if fila.estado == estado.como_texto() {
            return Err(ErrorNucleo::Conflicto(format!(
                "el buzón ya está {}",
                match estado {
                    EstadoBuzon::Activo => "activo",
                    EstadoBuzon::Suspendido => "suspendido",
                    EstadoBuzon::Baja => "de baja",
                }
            )));
        }
        repo::cambiar_estado_de_buzon(&mut tx, buzon_id, estado.como_texto(), actor.usuario_id)
            .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(buzon_id)
                .con_departamento(fila.departamento_id)
                .con_antes(json!({ "estado": fila.estado }))
                .con_despues(json!({ "estado": estado.como_texto() })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
