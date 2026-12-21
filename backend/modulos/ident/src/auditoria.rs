//! Consulta de la auditoría (RF-106, PI-94; requisitos §8.1, regla 11).
//!
//! - Solo la administración (rol Administrador o superadministrador) con `ident.auditoria_ver`
//!   consulta y exporta la auditoría, también por la API (hoja del cliente, 21 dic 2026: cambia
//!   P-11, que dejaba a cada jefe ver la de su departamento). Aunque alguien conceda el permiso a
//!   otro rol, sin ser administración recibe 403.
//! - Si el permiso de un administrador estuviera limitado a unos departamentos, ve los apuntes de
//!   datos de esos departamentos y los de lo que hacen quienes hoy tienen un rol en ellos.
//! - La auditoría es un dato sensible: cada consulta queda, a su vez, apuntada (P-05).
//!
//! Los apuntes viven en `nucleo_auditoria`, que es del núcleo; este módulo decide quién ve qué y
//! les pone nombre al usuario y al departamento.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use nucleo::auditoria::{
    self, Accion, Apunte, FiltroAuditoria, Limite, ResultadoAccion, TipoApunte,
};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};

use crate::gestion::{denegar, validar_paginacion};
use crate::permisos::{Alcance, MatrizPermisos, Sujeto};
use crate::repositorio as repo;
use crate::roles::Pagina;
use crate::servicio::ServicioIdent;
use crate::{CODIGO, permiso};

/// Filtros y página de la consulta. Lo que va a `None` no filtra.
#[derive(Debug, Clone)]
pub struct FiltroConsulta<'a> {
    pub orden: Option<&'a str>,
    /// Desde este instante, incluido.
    pub desde: Option<DateTime<Utc>>,
    /// Hasta este instante, excluido.
    pub hasta: Option<DateTime<Utc>>,
    /// Quién hizo la operación.
    pub usuario_id: Option<u64>,
    pub modulo: Option<&'a str>,
    pub accion: Option<Accion>,
    /// Tabla u objeto afectado, por ejemplo `ident_usuario`.
    pub entidad: Option<&'a str>,
    pub entidad_id: Option<&'a str>,
    /// Código del departamento del dato afectado.
    pub departamento: Option<&'a str>,
    pub resultado: Option<ResultadoAccion>,
    /// Grupo de apuntes: sesiones, correo, FTP… (hoja del cliente, bloque 4).
    pub tipo: Option<TipoApunte>,
    /// Solo lo que no salió bien (`denegado` o `error`).
    pub fallidos: bool,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::gestion::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroConsulta<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            desde: None,
            hasta: None,
            usuario_id: None,
            modulo: None,
            accion: None,
            entidad: None,
            entidad_id: None,
            departamento: None,
            resultado: None,
            tipo: None,
            fallidos: false,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Quién hizo la operación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Autor {
    pub id: u64,
    /// Correo y nombre, si la cuenta sigue existiendo.
    pub login: Option<String>,
    pub nombre_visible: Option<String>,
}

/// Apunte de auditoría tal como se muestra.
#[derive(Debug, Clone)]
pub struct ApunteAuditoria {
    pub id: u64,
    pub momento: DateTime<Utc>,
    /// `None` en procesos automáticos o cuando no se conoce (inicio de sesión fallido).
    pub autor: Option<Autor>,
    pub modulo: String,
    pub accion: String,
    pub entidad: String,
    pub entidad_id: Option<String>,
    /// Código del departamento del dato afectado, si lo tiene.
    pub departamento: Option<String>,
    pub valores_antes: Option<Value>,
    pub valores_despues: Option<Value>,
    pub ip: Option<String>,
    pub resultado: String,
}

/// Un filtro de texto vacío o en blanco no filtra.
fn texto(t: Option<&str>) -> Option<&str> {
    t.map(str::trim).filter(|x| !x.is_empty())
}

fn json_de(texto: Option<String>) -> Option<Value> {
    texto.and_then(|t| serde_json::from_str(&t).ok())
}

/// Rol de administración (requisitos §8).
const ROL_ADMIN: &str = "ADMIN";

/// Apuntes que caben, como mucho, en una exportación de la auditoría.
pub const MAXIMO_EXPORTACION: u32 = 10_000;

impl ServicioIdent {
    /// Consulta la auditoría, del apunte más reciente al más antiguo (permiso
    /// `ident.auditoria_ver`).
    pub async fn consultar_auditoria(
        &self,
        actor: &Sujeto,
        filtro: &FiltroConsulta<'_>,
    ) -> Resultado<Pagina<ApunteAuditoria>> {
        validar_paginacion(filtro.pagina, filtro.tam)?;
        self.leer_auditoria(actor, filtro, Accion::Consulta).await
    }

    /// Todos los apuntes que cumplen el filtro, hasta [`MAXIMO_EXPORTACION`], para descargarlos
    /// en CSV o PDF (hoja del cliente, 21 dic 2026; permiso `ident.auditoria_ver`). Se ignoran
    /// la página y el tamaño del filtro. La descarga queda apuntada como `descarga`. `total`
    /// dice cuántos cumplían el filtro, por si se han quedado fuera algunos.
    pub async fn exportar_auditoria(
        &self,
        actor: &Sujeto,
        filtro: &FiltroConsulta<'_>,
    ) -> Resultado<Pagina<ApunteAuditoria>> {
        let filtro = FiltroConsulta {
            pagina: 1,
            tam: MAXIMO_EXPORTACION,
            ..filtro.clone()
        };
        self.leer_auditoria(actor, &filtro, Accion::Descarga).await
    }

    async fn leer_auditoria(
        &self,
        actor: &Sujeto,
        filtro: &FiltroConsulta<'_>,
        apunte: Accion,
    ) -> Resultado<Pagina<ApunteAuditoria>> {
        let orden = auditoria::orden_listado(filtro.orden)?;
        if let (Some(desde), Some(hasta)) = (filtro.desde, filtro.hasta)
            && hasta <= desde
        {
            return Err(ErrorNucleo::validacion(
                "hasta",
                "debe ser posterior a «desde»",
            ));
        }
        let (modulo, entidad, entidad_id, departamento) = (
            texto(filtro.modulo),
            texto(filtro.entidad),
            texto(filtro.entidad_id),
            texto(filtro.departamento),
        );
        let pedido = json!({
            "desde": filtro.desde.map(|t| t.to_rfc3339()),
            "hasta": filtro.hasta.map(|t| t.to_rfc3339()),
            "usuario": filtro.usuario_id,
            "modulo": modulo,
            "accion": filtro.accion.map(Accion::como_texto),
            "entidad": entidad,
            "entidad_id": entidad_id,
            "departamento": departamento,
            "resultado": if filtro.fallidos {
                Some("fallido")
            } else {
                filtro.resultado.map(ResultadoAccion::como_texto)
            },
            "tipo": filtro.tipo.map(TipoApunte::como_texto),
            "pagina": filtro.pagina,
            "formato": (apunte == Accion::Descarga).then_some("exportación"),
        });

        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        let alcance = matriz.alcance(actor, permiso::AUDITORIA_VER);
        // Solo administración (hoja del cliente, 21 dic 2026), aunque otro rol tenga el permiso.
        let administracion = actor.activo
            && (actor.es_superadministrador() || actor.roles.iter().any(|r| r.rol == ROL_ADMIN));
        let fuera_de_alcance = match (&alcance, departamento) {
            _ if !administracion => true,
            (Alcance::Ninguno, _) => true,
            (Alcance::Departamentos(_), Some(d)) => !alcance.cubre(Some(d)),
            _ => false,
        };
        if fuera_de_alcance {
            return Err(denegar(
                tx,
                actor,
                Accion::Consulta,
                "nucleo_auditoria",
                None,
                pedido,
                permiso::AUDITORIA_VER,
            )
            .await);
        }

        let departamentos = repo::departamentos(&mut tx).await?;
        let departamento_id = match departamento {
            None => None,
            Some(codigo) => Some(
                departamentos
                    .iter()
                    .find(|d| d.codigo == codigo)
                    .map(|d| d.id)
                    .ok_or_else(|| ErrorNucleo::validacion("departamento", "no existe"))?,
            ),
        };
        // Quien solo ve su departamento: sus datos y lo que hacen sus miembros de hoy.
        let (propios, miembros) = match &alcance {
            Alcance::Departamentos(codigos) => {
                let ids: Vec<u64> = departamentos
                    .iter()
                    .filter(|d| codigos.contains(&d.codigo))
                    .map(|d| d.id)
                    .collect();
                let miembros = repo::usuarios_con_rol_en(&mut tx, &ids).await?;
                (ids, miembros)
            }
            _ => (Vec::new(), Vec::new()),
        };
        let limite = matches!(alcance, Alcance::Departamentos(_)).then_some(Limite {
            departamentos: &propios,
            usuarios: &miembros,
        });

        let (filas, total) = auditoria::consultar(
            &mut tx,
            &FiltroAuditoria {
                orden,
                desde: filtro.desde,
                hasta: filtro.hasta,
                usuario_id: filtro.usuario_id,
                modulo,
                accion: filtro.accion,
                entidad,
                entidad_id,
                departamento_id,
                resultado: filtro.resultado,
                tipo: filtro.tipo,
                fallidos: filtro.fallidos,
                limite,
                maximo: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;

        let autores: BTreeSet<u64> = filas.iter().filter_map(|f| f.usuario_id).collect();
        let autores: Vec<u64> = autores.into_iter().collect();
        let nombres = repo::nombres_de_usuarios(&mut tx, &autores).await?;
        let datos = filas
            .into_iter()
            .map(|f| ApunteAuditoria {
                id: f.id,
                momento: f.momento,
                autor: f.usuario_id.map(|id| {
                    let conocido = nombres.iter().find(|(n, _, _)| *n == id);
                    Autor {
                        id,
                        login: conocido.map(|(_, login, _)| login.clone()),
                        nombre_visible: conocido.map(|(_, _, nombre)| nombre.clone()),
                    }
                }),
                modulo: f.modulo,
                accion: f.accion,
                entidad: f.entidad,
                entidad_id: f.entidad_id,
                departamento: f.departamento_id.and_then(|id| {
                    departamentos
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| d.codigo.clone())
                }),
                valores_antes: json_de(f.valores_antes),
                valores_despues: json_de(f.valores_despues),
                ip: f.ip,
                resultado: f.resultado,
            })
            .collect();

        // P-05: la propia consulta queda apuntada, después de leer para no verse a sí misma.
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, apunte, "nucleo_auditoria")
                .con_usuario(actor.usuario_id)
                .con_despues(pedido),
        )
        .await?;
        tx.commit().await?;
        Ok(Pagina {
            datos,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }
}
