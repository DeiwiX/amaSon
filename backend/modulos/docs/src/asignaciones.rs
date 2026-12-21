//! Casos de uso de los privilegios por carpeta (RF-149, §8.1 punto 14; ADR-0024).
//!
//! Consulta, da y quita privilegios en una carpeta quien la gestiona: el administrador, el
//! superadministrador o quien tiene el nivel gestionar en esa rama. Cada concesión y cada
//! retirada queda en la auditoría (RF-106) y surte efecto al instante (P-21), porque los
//! privilegios se leen en cada operación.

use chrono::{DateTime, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::CODIGO;
use crate::privilegios::Nivel;
use crate::repositorio::{self as repo, DestinatarioFila, FilaPrivilegio};
use crate::servicio::{Acceso, Permisos, ServicioDocs, denegar};

pub(crate) const ENTIDAD: &str = "docs_privilegio";

/// A quién se da un privilegio, tal como llega de fuera.
#[derive(Debug, Clone, Copy)]
pub enum NuevoDestinatario<'a> {
    Usuario(u64),
    /// Código del rol y, si se quiere limitar, código del departamento.
    Rol {
        rol: &'a str,
        departamento: Option<&'a str>,
    },
}

/// Una asignación tal como se muestra.
#[derive(Debug, Clone)]
pub struct Privilegio {
    pub id: u64,
    /// Carpeta en la que está hecha (puede ser una de arriba, de la que se hereda).
    pub carpeta_id: u64,
    pub usuario_id: Option<u64>,
    /// Código del rol.
    pub rol: Option<String>,
    /// Código del departamento al que se limita el rol.
    pub departamento: Option<String>,
    pub nivel: Nivel,
    pub creado_en: DateTime<Utc>,
}

/// Privilegios de una carpeta: los suyos y los que hereda de las de arriba.
#[derive(Debug, Clone)]
pub struct PrivilegiosDeCarpeta {
    pub carpeta_id: u64,
    /// Asignaciones hechas en esta carpeta.
    pub propios: Vec<Privilegio>,
    /// Asignaciones de las carpetas de arriba, de la más cercana a la raíz.
    pub heredados: Vec<Privilegio>,
}

/// A quién se buscan los privilegios en el panel de administración.
#[derive(Debug, Clone, Copy)]
pub enum FiltroDestinatario<'a> {
    Usuario(u64),
    /// Un rol; con departamento, solo las asignaciones limitadas a ese departamento.
    Rol {
        rol: &'a str,
        departamento: Option<&'a str>,
    },
}

/// Una carpeta con su ruta legible («LOG / Facturas / 2026»).
#[derive(Debug, Clone)]
pub struct CarpetaConRuta {
    pub id: u64,
    pub ruta: String,
}

/// Privilegios de un usuario o de un rol en todo el árbol, para el panel de administración, con
/// las carpetas en las que se le pueden dar (hoja del cliente, bloque 3).
#[derive(Debug, Clone)]
pub struct PrivilegiosDeDestinatario {
    /// Cada asignación con la ruta de su carpeta.
    pub asignaciones: Vec<(Privilegio, String)>,
    /// Todas las carpetas activas, ordenadas por ruta.
    pub carpetas: Vec<CarpetaConRuta>,
}

/// Rutas legibles de las carpetas: el departamento (si lo tiene la raíz) y los nombres.
fn rutas(p: &Permisos, carpetas: &[repo::CarpetaConNombre]) -> Vec<CarpetaConRuta> {
    let por_id: std::collections::HashMap<u64, &repo::CarpetaConNombre> =
        carpetas.iter().map(|c| (c.0, c)).collect();
    let mut salida: Vec<CarpetaConRuta> = carpetas
        .iter()
        .map(|c| {
            let mut partes = vec![c.1.clone()];
            let mut actual = c.2;
            let mut raiz = c;
            let mut vueltas = 0;
            while let Some(padre) = actual.and_then(|id| por_id.get(&id)) {
                partes.push(padre.1.clone());
                raiz = padre;
                actual = padre.2;
                vueltas += 1;
                if vueltas > 64 {
                    break;
                }
            }
            if let Some(d) = p.codigo(raiz.3) {
                partes.push(d.to_string());
            }
            partes.reverse();
            CarpetaConRuta {
                id: c.0,
                ruta: partes.join(" / "),
            }
        })
        .collect();
    salida.sort_by_key(|a| a.ruta.to_lowercase());
    salida
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("carpeta".into())
}

fn privilegio(p: &Permisos, f: FilaPrivilegio) -> Privilegio {
    Privilegio {
        id: f.id,
        carpeta_id: f.carpeta_id,
        usuario_id: f.usuario_id,
        rol: p.codigo_de_rol(f.rol_id).map(str::to_string),
        departamento: p.codigo(f.departamento_id).map(str::to_string),
        nivel: Nivel::desde_texto(&f.nivel).unwrap_or(Nivel::Oculto),
        creado_en: f.creado_en,
    }
}

impl ServicioDocs {
    /// Comprueba que el actor gestiona la carpeta: 404 si no la ve; 403, auditado, si la ve
    /// pero no la gestiona.
    async fn exigir_gestion<'c>(
        &self,
        tx: sqlx::Transaction<'c, sqlx::MySql>,
        p: &Permisos,
        actor: &Sujeto,
        carpeta_id: u64,
        accion: Accion,
    ) -> Resultado<sqlx::Transaction<'c, sqlx::MySql>> {
        match p.acceso(actor, carpeta_id, Nivel::Gestionar) {
            Acceso::Permitido => Ok(tx),
            Acceso::Oculta => Err(no_encontrada()),
            Acceso::Insuficiente => Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                None,
                json!({ "carpeta_id": carpeta_id }),
                Nivel::Gestionar.como_permiso(),
            )
            .await),
        }
    }

    /// Privilegios de una carpeta, propios y heredados (nivel gestionar).
    pub async fn listar_privilegios(
        &self,
        actor: &Sujeto,
        carpeta_id: u64,
    ) -> Resultado<PrivilegiosDeCarpeta> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        repo::carpeta_por_id(&mut tx, carpeta_id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let mut tx = self
            .exigir_gestion(tx, &p, actor, carpeta_id, Accion::Consulta)
            .await?;
        let filas = repo::privilegios(&mut tx).await?;
        tx.commit().await?;
        let ascendientes = p.arbol.ascendientes(carpeta_id);
        let mut propios = Vec::new();
        let mut heredados: Vec<(usize, Privilegio)> = Vec::new();
        for f in filas {
            if f.carpeta_id == carpeta_id {
                propios.push(privilegio(&p, f));
            } else if let Some(i) = ascendientes.iter().position(|a| *a == f.carpeta_id) {
                heredados.push((i, privilegio(&p, f)));
            }
        }
        heredados.sort_by_key(|(i, h)| (*i, h.id));
        Ok(PrivilegiosDeCarpeta {
            carpeta_id,
            propios,
            heredados: heredados.into_iter().map(|(_, h)| h).collect(),
        })
    }

    /// Privilegios de un usuario o de un rol en todo el árbol (solo la administración): lo que
    /// enseña el panel de administración para configurar las reglas de documentos y FTP por
    /// perfil y por usuario (hoja del cliente, bloque 3). Se dan y se quitan con
    /// [`Self::asignar_privilegio`] y [`Self::retirar_privilegio`].
    pub async fn privilegios_de(
        &self,
        actor: &Sujeto,
        filtro: FiltroDestinatario<'_>,
    ) -> Resultado<PrivilegiosDeDestinatario> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        if !crate::privilegios::es_administracion(actor) {
            return Err(denegar(
                tx,
                actor,
                Accion::Consulta,
                ENTIDAD,
                None,
                json!({ "panel": "privilegios" }),
                Nivel::Gestionar.como_permiso(),
            )
            .await);
        }
        let filas = repo::privilegios(&mut tx).await?;
        let carpetas = repo::carpetas_con_nombre(&mut tx).await?;
        tx.commit().await?;
        let rutas = rutas(&p, &carpetas);
        let ruta_de = |id: u64| {
            rutas
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.ruta.clone())
                .unwrap_or_else(|| format!("carpeta {id}"))
        };
        let mut asignaciones: Vec<(Privilegio, String)> = filas
            .into_iter()
            .map(|f| privilegio(&p, f))
            .filter(|a| match filtro {
                FiltroDestinatario::Usuario(u) => a.usuario_id == Some(u),
                FiltroDestinatario::Rol { rol, departamento } => {
                    a.rol.as_deref() == Some(rol)
                        && (departamento.is_none() || a.departamento.as_deref() == departamento)
                }
            })
            .map(|a| {
                let r = ruta_de(a.carpeta_id);
                (a, r)
            })
            .collect();
        asignaciones.sort_by_key(|a| a.1.to_lowercase());
        Ok(PrivilegiosDeDestinatario {
            asignaciones,
            carpetas: rutas,
        })
    }

    /// Da (o cambia) el privilegio de un usuario o de un rol en una carpeta (nivel
    /// gestionar). Devuelve el identificador de la asignación.
    pub async fn asignar_privilegio(
        &self,
        actor: &Sujeto,
        carpeta_id: u64,
        destinatario: NuevoDestinatario<'_>,
        nivel: Nivel,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let carpeta = repo::carpeta_por_id(&mut tx, carpeta_id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let mut tx = self
            .exigir_gestion(tx, &p, actor, carpeta_id, Accion::Alta)
            .await?;
        let (fila, detalle) = match destinatario {
            NuevoDestinatario::Usuario(id) => {
                if !interfaz::usuario_activo(&mut tx, id).await? {
                    return Err(ErrorNucleo::validacion(
                        "usuario_id",
                        "no hay ninguna cuenta activa con ese identificador",
                    ));
                }
                (
                    DestinatarioFila {
                        usuario_id: Some(id),
                        rol_id: None,
                        departamento_id: None,
                    },
                    json!({ "usuario_id": id }),
                )
            }
            NuevoDestinatario::Rol { rol, departamento } => {
                let rol = rol.trim();
                let encontrado = p
                    .roles
                    .iter()
                    .find(|r| r.de_alta && r.codigo.eq_ignore_ascii_case(rol))
                    .ok_or_else(|| ErrorNucleo::validacion("rol", "el rol no existe"))?;
                let departamento_id = match departamento.map(str::trim).filter(|d| !d.is_empty()) {
                    Some(codigo) => Some(
                        p.de_alta(codigo)
                            .ok_or_else(|| {
                                ErrorNucleo::validacion("departamento", "el departamento no existe")
                            })?
                            .id,
                    ),
                    None => None,
                };
                (
                    DestinatarioFila {
                        usuario_id: None,
                        rol_id: Some(encontrado.id),
                        departamento_id,
                    },
                    json!({ "rol": encontrado.codigo, "departamento": p.codigo(departamento_id) }),
                )
            }
        };
        let (id, antes) = repo::asignar_privilegio(
            &mut tx,
            carpeta_id,
            fila,
            nivel.como_texto(),
            actor.usuario_id,
        )
        .await?;
        let mut apunte = Apunte::new(
            CODIGO,
            if antes.is_some() {
                Accion::Modificacion
            } else {
                Accion::Alta
            },
            ENTIDAD,
        )
        .con_usuario(actor.usuario_id)
        .con_entidad_id(id)
        .con_departamento(carpeta.departamento_id)
        .con_despues(json!({
            "carpeta_id": carpeta_id,
            "destinatario": detalle,
            "nivel": nivel.como_texto(),
        }));
        if let Some(antes) = antes {
            apunte = apunte.con_antes(json!({ "nivel": antes }));
        }
        auditoria::registrar(&mut tx, &apunte).await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Quita una asignación de privilegio de una carpeta (nivel gestionar).
    pub async fn retirar_privilegio(
        &self,
        actor: &Sujeto,
        carpeta_id: u64,
        privilegio_id: u64,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let carpeta = repo::carpeta_por_id(&mut tx, carpeta_id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let mut tx = self
            .exigir_gestion(tx, &p, actor, carpeta_id, Accion::Eliminacion)
            .await?;
        let fila = repo::privilegio_por_id(&mut tx, privilegio_id)
            .await?
            .filter(|f| f.carpeta_id == carpeta_id)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("privilegio".into()))?;
        repo::retirar_privilegio(&mut tx, privilegio_id).await?;
        let quitado = privilegio(&p, fila);
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(privilegio_id)
                .con_departamento(carpeta.departamento_id)
                .con_antes(json!({
                    "carpeta_id": carpeta_id,
                    "usuario_id": quitado.usuario_id,
                    "rol": quitado.rol,
                    "departamento": quitado.departamento,
                    "nivel": quitado.nivel.como_texto(),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
