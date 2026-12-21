//! API para empresas (RF-147, RL2 §3, §6.5) **[PROPUESTA · RL2]** **[PROVISIONAL · PI-121,
//! PI-123]**. Rescatado de la PR 100.
//!
//! - **Claves:** Logística (permiso `envios.credenciales_api_gestionar`) las emite para una
//!   empresa cliente de alta y con cuenta del portal, cuando aprueba su expediente a mano (PI-123).
//!   La clave se enseña una sola vez y se guarda su SHA-256. Se revocan, no se borran (RNF-08).
//!   Como mucho [`MAXIMO_ACTIVAS`] activas por empresa.
//! - **Qué hace la empresa con la clave (PI-121, mínimo provisional):** lo mismo que su cuenta del
//!   portal en «Mis envíos» (RF-145): contratar, listar, consultar, pagar (simulado) y cancelar
//!   envíos directos. La clave actúa **con la cuenta del portal de la empresa**, así que pasa las
//!   mismas comprobaciones de permisos que su sesión y la auditoría la apunta a esa cuenta. Guías,
//!   confirmación de stock, etiquetas y conciliación de facturas esperan a que se cierre PI-121.
//! - **Red local (RNF-18):** la API es parte del mismo servidor y escucha donde él; no hay
//!   pasarela ni servicio en la nube.

use chrono::{DateTime, Utc};
use ident::interfaz;
use ident::permisos::{Alcance, Sujeto};
use ident::tokens;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use terceros::interfaz as terceros_if;

use crate::CODIGO;
use crate::permiso;
use crate::repositorio::{self as repo, FilaCredencial};
use crate::servicio::{DEPARTAMENTO_ENVIOS, ServicioEnvios, denegar_en, permitido, prohibido};

const ENTIDAD_CREDENCIAL: &str = "envios_credencial_api";
/// Claves activas que puede tener una empresa a la vez.
pub const MAXIMO_ACTIVAS: i64 = 5;

/// Credencial de la API (sin la clave).
#[derive(Debug, Clone)]
pub struct CredencialApi {
    pub id: u64,
    pub cliente_id: u64,
    pub nombre: String,
    /// Primeros 8 caracteres de la clave, para reconocerla.
    pub prefijo: String,
    /// `activa` o `revocada`.
    pub estado: String,
    pub ultimo_uso_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
    pub revocada_en: Option<DateTime<Utc>>,
}

impl From<FilaCredencial> for CredencialApi {
    fn from(f: FilaCredencial) -> Self {
        Self {
            id: f.id,
            cliente_id: f.cliente_id,
            nombre: f.nombre,
            prefijo: f.prefijo,
            estado: f.estado,
            ultimo_uso_en: f.ultimo_uso_en,
            creado_en: f.creado_en,
            revocada_en: f.revocada_en,
        }
    }
}

/// Credencial recién emitida, con la clave en claro (solo esta vez).
#[derive(Debug, Clone)]
pub struct CredencialEmitida {
    pub credencial: CredencialApi,
    pub clave: String,
}

/// Empresa autenticada con una clave de la API.
#[derive(Debug, Clone)]
pub struct EmpresaApi {
    pub credencial_id: u64,
    pub cliente: terceros_if::ClienteBreve,
    /// La cuenta del portal de la empresa: con ella se comprueban los permisos.
    pub sujeto: Sujeto,
}

/// Valida el nombre de una credencial.
pub fn validar_nombre(nombre: &str) -> Resultado<&str> {
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.chars().count() > 100 {
        return Err(ErrorNucleo::validacion(
            "nombre",
            "es obligatorio y admite hasta 100 caracteres",
        ));
    }
    Ok(nombre)
}

impl ServicioEnvios {
    /// Emite una clave para una empresa cliente de alta con cuenta del portal.
    pub async fn emitir_credencial(
        &self,
        actor: &Sujeto,
        cliente_id: u64,
        nombre: &str,
    ) -> Resultado<CredencialEmitida> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::CREDENCIALES_API_GESTIONAR) {
            return Err(denegar_en(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_CREDENCIAL,
                None,
                json!({ "cliente_id": cliente_id }),
                permiso::CREDENCIALES_API_GESTIONAR,
            )
            .await);
        }
        let nombre = validar_nombre(nombre)?;
        // Con la ficha bloqueada: dos emisiones a la vez no pasan las dos del máximo (QA-36).
        let cliente = terceros_if::cliente_bloqueado(&mut tx, cliente_id)
            .await?
            .filter(|c| c.estado == "alta")
            .ok_or_else(|| ErrorNucleo::validacion("cliente_id", "no es un cliente de alta"))?;
        // La API es para empresas (RF-147, QA-35).
        if cliente.tipo != "empresa" {
            return Err(ErrorNucleo::validacion(
                "cliente_id",
                "solo una empresa puede tener claves de la API",
            ));
        }
        if cliente.usuario_id.is_none() {
            return Err(ErrorNucleo::Conflicto(
                "el cliente no tiene cuenta del portal: dale el alta antes de darle acceso a la API"
                    .into(),
            ));
        }
        if repo::credenciales_activas(&mut tx, cliente.id).await? >= MAXIMO_ACTIVAS {
            return Err(ErrorNucleo::Conflicto(format!(
                "el cliente ya tiene {MAXIMO_ACTIVAS} claves activas: revoca alguna"
            )));
        }
        let clave = tokens::generar()?;
        let prefijo = &clave[..8];
        let id = repo::crear_credencial(
            &mut tx,
            cliente.id,
            nombre,
            prefijo,
            &tokens::hash(&clave),
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        // La clave no va nunca a la auditoría: solo su prefijo.
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_CREDENCIAL)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(
                    json!({ "cliente_id": cliente.id, "nombre": nombre, "prefijo": prefijo }),
                ),
        )
        .await?;
        let fila = repo::credencial_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::Interno("credencial recién creada".into()))?;
        tx.commit().await?;
        Ok(CredencialEmitida {
            credencial: fila.into(),
            clave,
        })
    }

    /// Credenciales, de un cliente o de todas (sin las claves). Basta el permiso con cualquier
    /// ámbito, como en las demás consultas de Logística.
    pub async fn listar_credenciales(
        &self,
        actor: &Sujeto,
        cliente_id: Option<u64>,
    ) -> Resultado<Vec<CredencialApi>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if matriz.alcance(actor, permiso::CREDENCIALES_API_GESTIONAR) == Alcance::Ninguno {
            return Err(prohibido(permiso::CREDENCIALES_API_GESTIONAR));
        }
        Ok(repo::listar_credenciales(&mut conexion, cliente_id)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Revoca una credencial: deja de valer al momento.
    pub async fn revocar_credencial(&self, actor: &Sujeto, id: u64) -> Resultado<CredencialApi> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::CREDENCIALES_API_GESTIONAR) {
            return Err(denegar_en(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_CREDENCIAL,
                Some(id),
                json!({ "cambio": "revocar" }),
                permiso::CREDENCIALES_API_GESTIONAR,
            )
            .await);
        }
        let fila = repo::credencial_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("credencial".into()))?;
        if fila.estado != "activa" {
            return Err(ErrorNucleo::Conflicto(
                "esa credencial ya está revocada".into(),
            ));
        }
        repo::revocar_credencial(&mut tx, id, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_CREDENCIAL)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": "activa" }))
                .con_despues(json!({ "estado": "revocada" })),
        )
        .await?;
        let fila = repo::credencial_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("credencial".into()))?;
        tx.commit().await?;
        Ok(fila.into())
    }

    /// Comprueba una clave de la API y devuelve la empresa con su cuenta del portal. Error 401 si
    /// no vale, sin decir por qué: clave revocada o desconocida, cliente de baja o cuenta inactiva.
    pub async fn autenticar_empresa(&self, clave: &str) -> Resultado<EmpresaApi> {
        if !tokens::tiene_forma_valida(clave) {
            return Err(ErrorNucleo::NoAutenticado);
        }
        let mut conexion = self.pool.acquire().await?;
        let Some(c) = repo::credencial_activa_por_hash(&mut conexion, &tokens::hash(clave)).await?
        else {
            return Err(ErrorNucleo::NoAutenticado);
        };
        let cliente = terceros_if::cliente(&mut conexion, c.cliente_id)
            .await?
            .filter(|cl| cl.estado == "alta")
            .ok_or(ErrorNucleo::NoAutenticado)?;
        let usuario_id = cliente.usuario_id.ok_or(ErrorNucleo::NoAutenticado)?;
        let sujeto = interfaz::sujeto_de_usuario(&mut conexion, usuario_id)
            .await?
            .filter(|s| s.activo)
            .ok_or(ErrorNucleo::NoAutenticado)?;
        repo::usar_credencial(&mut conexion, c.id).await?;
        Ok(EmpresaApi {
            credencial_id: c.id,
            cliente,
            sujeto,
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nombre_es_obligatorio_y_corto() {
        assert_eq!(
            validar_nombre("  ERP de la tienda ").expect("válido"),
            "ERP de la tienda"
        );
        assert!(validar_nombre("   ").is_err());
        assert!(validar_nombre(&"x".repeat(101)).is_err());
    }
}
