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
//! buzones personales se crean solos la primera vez que hacen falta (RF-95) o, desde la hoja del
//! cliente (21 dic 2026, bloque 5), los crea administración al dar de alta la cuenta o después
//! ([`ServicioCorreo::crear_buzon_personal`]); el mismo permiso puede suspenderlos. Nada se borra
//! (RNF-08): un buzón de baja conserva su correo y deja de recibir.

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio;
use crate::repositorio as repo;
use crate::servicio::{
    ServicioCorreo, asegurar_buzon, departamentos_accesibles, puede_usar_su_buzon,
};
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

/// Buzón personal que administración acaba de crear (hoja del cliente, bloque 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuzonPersonal {
    pub id: u64,
    pub direccion: String,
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

    /// Indica si el actor puede crear y gestionar buzones (`correo.cuentas_gestionar`). Sirve al
    /// alta de cuentas para decidir si crea el buzón sin preguntar; no deja apunte.
    pub async fn puede_gestionar_buzones(&self, actor: &Sujeto) -> Resultado<bool> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        Ok(matriz.puede(actor, permiso::CUENTAS_GESTIONAR, None))
    }

    /// Comprueba que el actor puede gestionar buzones; si no, deja el intento en la auditoría y
    /// devuelve «prohibido». Lo usa el alta de cuentas cuando se pide el buzón expresamente,
    /// antes de crear la cuenta.
    pub async fn exigir_gestion_de_buzones(&self, actor: &Sujeto) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if matriz.puede(actor, permiso::CUENTAS_GESTIONAR, None) {
            return Ok(());
        }
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_resultado(ResultadoAccion::Denegado)
                .con_despues(json!({ "personal": true })),
        )
        .await?;
        tx.commit().await?;
        Err(ErrorNucleo::Prohibido {
            permiso: permiso::CUENTAS_GESTIONAR.to_string(),
        })
    }

    /// Crea el buzón personal de un trabajador (permiso `correo.cuentas_gestionar`; hoja del
    /// cliente, bloque 5). Hasta ahora solo se creaba la primera vez que hacía falta (RF-95).
    ///
    /// Su dirección es el correo corporativo del trabajador. Falla con «conflicto» si ya tiene
    /// buzón o si la dirección es de un buzón de departamento, y con «no válido» si la cuenta no
    /// es interna o está de baja (los clientes y comercios no tienen correo corporativo).
    pub async fn crear_buzon_personal(
        &self,
        actor: &Sujeto,
        usuario_id: u64,
    ) -> Resultado<BuzonPersonal> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::CUENTAS_GESTIONAR, None) {
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                    .con_usuario(actor.usuario_id)
                    .con_resultado(ResultadoAccion::Denegado)
                    .con_despues(json!({ "personal": true, "usuario_id": usuario_id })),
            )
            .await?;
            tx.commit().await?;
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::CUENTAS_GESTIONAR.to_string(),
            });
        }
        let trabajador = interfaz::trabajador_por_id(&mut tx, usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::validacion(
                    "usuario_id",
                    "solo las cuentas de empleado que no están de baja tienen buzón corporativo",
                )
            })?;
        if let Some(buzon) = repo::buzon_de_usuario(&mut tx, usuario_id).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "ya tiene su buzón: {}",
                buzon.direccion
            )));
        }
        let buzon = asegurar_buzon(&mut tx, &trabajador, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(buzon.id)
                .con_despues(json!({
                    "direccion": buzon.direccion,
                    "usuario_id": usuario_id,
                    "personal": true,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(BuzonPersonal {
            id: buzon.id,
            direccion: buzon.direccion,
        })
    }

    /// Quita el buzón personal de una cuenta de baja si no tiene ni un correo, para que se pueda
    /// eliminar la cuenta (P-08). Un buzón vacío no es historial: es el que se crea con la cuenta
    /// (hoja del cliente, bloque 5). Devuelve `false` si no había buzón, si tiene correo o si la
    /// cuenta no está de baja; en esos casos no toca nada (RNF-08). Lo llama la API al eliminar
    /// la cuenta, después de que `ident` haya comprobado el permiso.
    pub async fn quitar_buzon_vacio(&self, por: u64, usuario_id: u64) -> Resultado<bool> {
        let mut tx = self.pool.begin().await?;
        if interfaz::trabajador_por_id(&mut tx, usuario_id)
            .await?
            .is_some()
        {
            return Ok(false);
        }
        let Some(buzon) = repo::buzon_de_usuario(&mut tx, usuario_id).await? else {
            return Ok(false);
        };
        if !repo::borrar_buzon_vacio(&mut tx, buzon.id).await? {
            return Ok(false);
        }
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(por)
                .con_entidad_id(buzon.id)
                .con_antes(json!({
                    "direccion": buzon.direccion,
                    "usuario_id": usuario_id,
                    "personal": true,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(true)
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
