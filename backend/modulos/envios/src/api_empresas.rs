//! API de Logística para empresas (RL2 §3, §6.5) **[PROPUESTA · RL2]**
//! **[PROVISIONAL · PI-121, PI-123]**.
//!
//! - **Credenciales:** Logística (permiso `envios.credenciales_api_gestionar`) las emite para una
//!   empresa cliente con cuenta del portal, solo tras aprobar su expediente a mano (PI-123). La
//!   clave se enseña una sola vez; se guarda su SHA-256. Se revocan, no se borran (RNF-08).
//! - **Operaciones (PI-121, mínimo provisional):** contratar un envío, consultarlo por su código
//!   de seguimiento y listar los propios. La cotización ya es pública. Guías, confirmación de
//!   stock, etiquetas y conciliación de facturas quedan para cuando se cierre PI-121.
//! - **Red local (RNF-18):** la API es parte del mismo servidor y escucha donde él; no hay
//!   pasarela ni servicio en la nube.

use chrono::{DateTime, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use ident::tokens;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use terceros::interfaz as terceros_if;

use crate::CODIGO;
use crate::envio::Etiqueta;
use crate::particulares::{
    Envio, FichaEnvio, NuevoEnvioParticular, contratar_en, envio_de_fila, ficha_de_fila,
    no_encontrado,
};
use crate::permiso;
use crate::repositorio::{self as repo, FilaCredencial, FiltroEnvios};
use crate::servicio::{
    DEPARTAMENTO_ENVIOS, Pagina, ServicioEnvios, denegar_en, permitido, prohibido, tiene_permiso,
    validar_paginacion,
};

const ENTIDAD_CREDENCIAL: &str = "envios_credencial_api";
/// Credenciales activas que puede tener una empresa a la vez.
pub const MAXIMO_ACTIVAS: i64 = 5;

/// Credencial de la API (sin la clave).
#[derive(Debug, Clone)]
pub struct CredencialApi {
    pub id: u64,
    pub cliente_id: u64,
    pub nombre: String,
    /// Primeros 8 caracteres de la clave, para reconocerla.
    pub prefijo: String,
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
    /// Cuenta del portal de la empresa: figura como autora de lo que crea.
    pub usuario_id: u64,
}

impl ServicioEnvios {
    /// Emite una credencial para una empresa cliente con cuenta del portal.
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
        let nombre = nombre.trim();
        if nombre.is_empty() || nombre.chars().count() > 100 {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "es obligatorio y admite hasta 100 caracteres",
            ));
        }
        let cliente = terceros_if::cliente(&mut tx, cliente_id)
            .await?
            .filter(|c| c.estado == "alta")
            .ok_or_else(|| ErrorNucleo::validacion("cliente_id", "no es un cliente de alta"))?;
        if cliente.usuario_id.is_none() {
            return Err(ErrorNucleo::Conflicto(
                "el cliente no tiene cuenta del portal: créala antes de darle acceso a la API"
                    .into(),
            ));
        }
        if repo::credenciales_activas(&mut tx, cliente.id).await? >= MAXIMO_ACTIVAS {
            return Err(ErrorNucleo::Conflicto(format!(
                "el cliente ya tiene {MAXIMO_ACTIVAS} credenciales activas: revoca alguna"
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

    /// Credenciales, de un cliente o de todos (sin las claves).
    pub async fn listar_credenciales(
        &self,
        actor: &Sujeto,
        cliente_id: Option<u64>,
    ) -> Resultado<Vec<CredencialApi>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !tiene_permiso(&matriz, actor, permiso::CREDENCIALES_API_GESTIONAR) {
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

    /// Comprueba una clave de la API. Error 401 si no vale (sin decir por qué).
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
        repo::usar_credencial(&mut conexion, c.id).await?;
        Ok(EmpresaApi {
            credencial_id: c.id,
            cliente,
            usuario_id,
        })
    }

    /// Contrata un envío por la API. Lleva la etiqueta `particular` (servicio de paquetería
    /// contratado directamente): `comercial` queda para los envíos de un pedido comercial
    /// (PI-14, `ck_envios_envio_3` del modelo).
    pub async fn contratar_envio_api(
        &self,
        empresa: &EmpresaApi,
        datos: &NuevoEnvioParticular<'_>,
    ) -> Resultado<FichaEnvio> {
        let mut tx = self.pool.begin().await?;
        let nota = format!(
            "Contratado por la API (credencial {})",
            empresa.credencial_id
        );
        let id = contratar_en(
            &mut tx,
            &empresa.cliente,
            datos,
            empresa.usuario_id,
            Etiqueta::Particular,
            &nota,
        )
        .await?;
        let fila = repo::envio_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let ficha = ficha_de_fila(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(ficha)
    }

    /// Un envío propio por su código de seguimiento.
    pub async fn consultar_envio_api(
        &self,
        empresa: &EmpresaApi,
        codigo_seguimiento: &str,
    ) -> Resultado<FichaEnvio> {
        let mut conexion = self.pool.acquire().await?;
        let fila = repo::envio_por_codigo(&mut conexion, codigo_seguimiento)
            .await?
            .filter(|f| f.cliente_id == Some(empresa.cliente.id))
            .ok_or_else(no_encontrado)?;
        ficha_de_fila(&mut conexion, fila).await
    }

    /// Envíos propios, del más reciente al más antiguo.
    pub async fn listar_envios_api(
        &self,
        empresa: &EmpresaApi,
        pagina: u32,
        tam: u32,
    ) -> Resultado<Pagina<Envio>> {
        validar_paginacion(pagina, tam)?;
        let mut conexion = self.pool.acquire().await?;
        let (filas, total) = repo::listar_envios(
            &mut conexion,
            &FiltroEnvios {
                cliente_id: Some(empresa.cliente.id),
                limite: tam,
                desplazamiento: u64::from(pagina - 1) * u64::from(tam),
                ..Default::default()
            },
        )
        .await?;
        let mut datos = Vec::with_capacity(filas.len());
        for f in filas {
            datos.push(envio_de_fila(&mut conexion, f).await?);
        }
        Ok(Pagina {
            datos,
            pagina,
            tam,
            total,
        })
    }
}
