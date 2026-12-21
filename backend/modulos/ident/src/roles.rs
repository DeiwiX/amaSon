//! Roles, catálogo de permisos y concesiones (RF-14, RF-16, RN-17).
//!
//! Aplica las reglas de permisos del §8.1 de los requisitos (ADR-0011):
//! - Solo el administrador y el superadministrador conceden y retiran permisos (P-04). El permiso
//!   de gestionar permisos y el de cambiar los parámetros del sistema solo los concede o retira
//!   un superadministrador (P-04, P-07).
//! - El administrador crea roles nuevos; los de sistema ni se modifican ni se dan de baja (P-20).
//! - Un permiso sensible no se concede a los jefes con ámbito «todos»: los datos sensibles no
//!   entran en su acceso transversal (P-05).
//! - El superadministrador no recibe concesiones: lo puede todo (P-07).
//! - Los cambios surten efecto al instante (P-21): cada operación lee las concesiones vigentes.
//! - No hay doble confirmación; todo queda en la auditoría, también lo denegado (P-22).
//!
//! Los catálogos (roles, departamentos, permisos y concesiones) los consulta quien tiene
//! `ident.permisos_ver`.

use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::gestion::{denegar, validar_paginacion};
use crate::permisos::{Ambito, MatrizPermisos, ROL_SUPERADMIN, Sujeto};
use crate::repositorio::{self as repo, FilaRol};
use crate::servicio::ServicioIdent;
use crate::{CODIGO, permiso};

const ROL_JEFE: &str = "JEFE_DEPTO";
const ESTADO_ALTA: &str = "alta";

/// Permisos que solo concede o retira un superadministrador (P-04, P-07).
pub const PERMISOS_RESERVADOS: &[&str] =
    &[permiso::PERMISOS_GESTIONAR, permiso::PARAMETROS_GESTIONAR];

/// Página y tamaño de un listado (ADR-0010).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paginacion {
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::gestion::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for Paginacion {
    fn default() -> Self {
        Self { pagina: 1, tam: 50 }
    }
}

/// Página de un listado (ADR-0010).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pagina<T> {
    pub datos: Vec<T>,
    pub pagina: u32,
    pub tam: u32,
    /// Elementos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Corta una lista completa por la página pedida. Los catálogos de identidad son pequeños
/// (decenas o pocos cientos de filas), así que se paginan en memoria.
pub(crate) fn paginar<T>(todos: Vec<T>, p: Paginacion) -> Resultado<Pagina<T>> {
    validar_paginacion(p.pagina, p.tam)?;
    let total = todos.len() as u64;
    let saltar = (p.pagina as usize - 1).saturating_mul(p.tam as usize);
    Ok(Pagina {
        datos: todos
            .into_iter()
            .skip(saltar)
            .take(p.tam as usize)
            .collect(),
        pagina: p.pagina,
        tam: p.tam,
        total,
    })
}

/// Situación de un rol o de un departamento por la que se puede filtrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoAlta {
    Alta,
    Baja,
}

impl EstadoAlta {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoAlta::Alta => "alta",
            EstadoAlta::Baja => "baja",
        }
    }
}

/// Rol del catálogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rol {
    pub codigo: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    /// Predefinido: no se modifica ni se da de baja.
    pub es_sistema: bool,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<FilaRol> for Rol {
    fn from(f: FilaRol) -> Self {
        Self {
            codigo: f.codigo,
            nombre: f.nombre,
            descripcion: f.descripcion,
            es_sistema: f.es_sistema,
            estado: f.estado,
        }
    }
}

/// Departamento del catálogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departamento {
    pub codigo: String,
    pub nombre: String,
    /// `alta` o `baja`.
    pub estado: String,
}

/// Permiso del catálogo, declarado por un módulo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermisoCatalogo {
    pub codigo: String,
    pub modulo: String,
    pub descripcion: Option<String>,
    /// Afecta a datos sensibles (P-05).
    pub sensible: bool,
}

/// Permiso concedido a un rol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConcesionRol {
    pub id: u64,
    pub permiso: String,
    pub sensible: bool,
    /// Si se indica, solo vale para quienes tienen el rol en ese departamento.
    pub departamento: Option<String>,
    pub ambito: Ambito,
}

/// Datos de un rol nuevo.
#[derive(Debug, Clone)]
pub struct NuevoRol<'a> {
    /// Mayúsculas, cifras y guion bajo; empieza por letra; entre 2 y 40 caracteres.
    pub codigo: &'a str,
    pub nombre: &'a str,
    pub descripcion: Option<&'a str>,
}

/// Cambios sobre un rol. Lo que va a `None` no se toca.
#[derive(Debug, Clone, Default)]
pub struct CambiosRol<'a> {
    pub nombre: Option<&'a str>,
    /// Una cadena vacía borra la descripción.
    pub descripcion: Option<&'a str>,
}

/// Permiso que se concede a un rol.
#[derive(Debug, Clone)]
pub struct NuevaConcesion<'a> {
    /// Código del permiso (`modulo.dato_accion`).
    pub permiso: &'a str,
    /// Si se indica, solo para quienes tienen el rol en ese departamento.
    pub departamento: Option<&'a str>,
    pub ambito: Ambito,
}

fn validar_codigo_de_rol(codigo: &str) -> Resultado<()> {
    let mut letras = codigo.chars();
    let valido = (2..=40).contains(&codigo.len())
        && letras.next().is_some_and(|c| c.is_ascii_uppercase())
        && letras.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    if valido {
        Ok(())
    } else {
        Err(ErrorNucleo::validacion(
            "codigo",
            "entre 2 y 40 caracteres: mayúsculas sin tilde, cifras y guion bajo, empezando por letra",
        ))
    }
}

fn validar_nombre_de_rol(nombre: &str) -> Resultado<&str> {
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.chars().count() > 100 {
        return Err(ErrorNucleo::validacion(
            "nombre",
            "es obligatorio y admite hasta 100 caracteres",
        ));
    }
    Ok(nombre)
}

fn validar_descripcion(descripcion: Option<&str>) -> Resultado<Option<&str>> {
    let descripcion = descripcion.map(str::trim).filter(|t| !t.is_empty());
    if descripcion.is_some_and(|t| t.chars().count() > 500) {
        return Err(ErrorNucleo::validacion(
            "descripcion",
            "admite hasta 500 caracteres",
        ));
    }
    Ok(descripcion)
}

/// Qué le falta al actor para conceder o retirar `permiso_codigo`. `None` si puede.
///
/// Devuelve el permiso que se cita en el error 403.
fn falta_para_conceder(
    matriz: &MatrizPermisos,
    actor: &Sujeto,
    permiso_codigo: &str,
) -> Option<&'static str> {
    // Las concesiones no son de ningún departamento: hace falta el ámbito «todos».
    if !matriz
        .alcance(actor, permiso::PERMISOS_GESTIONAR)
        .cubre(None)
    {
        return Some(permiso::PERMISOS_GESTIONAR);
    }
    if actor.es_superadministrador() {
        return None;
    }
    PERMISOS_RESERVADOS
        .iter()
        .copied()
        .find(|r| *r == permiso_codigo)
}

/// Reglas que cumple toda concesión, la haga quien la haga.
fn validar_concesion(rol: &str, sensible: bool, ambito: Ambito) -> Resultado<()> {
    if rol == ROL_SUPERADMIN {
        return Err(ErrorNucleo::validacion(
            "rol",
            "el superadministrador lo puede todo y no recibe concesiones",
        ));
    }
    if sensible && rol == ROL_JEFE && ambito == Ambito::Todos {
        return Err(ErrorNucleo::validacion(
            "ambito",
            "un permiso sensible no entra en el acceso de los jefes a todos los departamentos",
        ));
    }
    Ok(())
}

async fn rol_bloqueado(conexion: &mut MySqlConnection, codigo: &str) -> Resultado<FilaRol> {
    repo::rol_por_codigo_bloqueando(conexion, codigo)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("rol".into()))
}

fn foto_de_rol(rol: &FilaRol) -> serde_json::Value {
    json!({
        "codigo": rol.codigo,
        "nombre": rol.nombre,
        "descripcion": rol.descripcion,
        "estado": rol.estado,
    })
}

impl ServicioIdent {
    /// Exige `ident.permisos_ver` con las concesiones de este momento.
    async fn exigir_ver_catalogo(
        &self,
        conexion: &mut MySqlConnection,
        actor: &Sujeto,
    ) -> Resultado<()> {
        MatrizPermisos::new(repo::concesiones(conexion).await?).exigir(
            actor,
            permiso::PERMISOS_VER,
            None,
        )
    }

    /// Lista los roles, por código (permiso `ident.permisos_ver`).
    pub async fn listar_roles(
        &self,
        actor: &Sujeto,
        estado: Option<EstadoAlta>,
        paginacion: Paginacion,
        orden: Option<&str>,
    ) -> Resultado<Pagina<Rol>> {
        let orden = Orden::analizar(orden, repo::ORDEN_ROLES)?;
        let mut conexion = self.pool.acquire().await?;
        self.exigir_ver_catalogo(&mut conexion, actor).await?;
        let mut roles: Vec<Rol> = repo::roles(&mut conexion)
            .await?
            .into_iter()
            .filter(|r| estado.is_none_or(|e| r.estado == e.como_texto()))
            .map(Rol::from)
            .collect();
        orden.ordenar(&mut roles, |campo, a, b| match campo {
            "codigo" => a.codigo.cmp(&b.codigo),
            "nombre" => a.nombre.cmp(&b.nombre),
            "estado" => a.estado.cmp(&b.estado),
            _ => unreachable!("campo de orden validado"),
        });
        paginar(roles, paginacion)
    }

    /// Lista los departamentos, por código (permiso `ident.permisos_ver`).
    pub async fn listar_departamentos(
        &self,
        actor: &Sujeto,
        paginacion: Paginacion,
        orden: Option<&str>,
    ) -> Resultado<Pagina<Departamento>> {
        let orden = Orden::analizar(orden, repo::ORDEN_DEPARTAMENTOS)?;
        let mut conexion = self.pool.acquire().await?;
        self.exigir_ver_catalogo(&mut conexion, actor).await?;
        let mut departamentos: Vec<Departamento> = repo::departamentos(&mut conexion)
            .await?
            .into_iter()
            .map(|d| Departamento {
                codigo: d.codigo,
                nombre: d.nombre,
                estado: d.estado,
            })
            .collect();
        orden.ordenar(&mut departamentos, |campo, a, b| match campo {
            "codigo" => a.codigo.cmp(&b.codigo),
            "nombre" => a.nombre.cmp(&b.nombre),
            "estado" => a.estado.cmp(&b.estado),
            _ => unreachable!("campo de orden validado"),
        });
        paginar(departamentos, paginacion)
    }

    /// Permisos que tiene ahora mismo `actor`, para que la interfaz monte su menú (P-21: se leen
    /// las concesiones vigentes en cada llamada). El superadministrador recibe el catálogo entero.
    /// No exige ningún permiso: cada uno solo consulta los suyos.
    pub async fn permisos_efectivos(&self, actor: &Sujeto) -> Resultado<Vec<String>> {
        if !actor.activo {
            return Ok(Vec::new());
        }
        if !actor.es_superadministrador()
            && let Some(concesiones) = crate::cache::concesiones_vigentes().await?
        {
            return Ok(MatrizPermisos::new(concesiones).permisos_de(actor));
        }
        let mut conexion = self.pool.acquire().await?;
        if actor.es_superadministrador() {
            return Ok(repo::permisos(&mut conexion, None)
                .await?
                .into_iter()
                .map(|p| p.codigo)
                .collect());
        }
        Ok(MatrizPermisos::new(repo::concesiones(&mut conexion).await?).permisos_de(actor))
    }

    /// Lista el catálogo de permisos, por código (permiso `ident.permisos_ver`).
    pub async fn listar_permisos(
        &self,
        actor: &Sujeto,
        modulo: Option<&str>,
        paginacion: Paginacion,
        orden: Option<&str>,
    ) -> Resultado<Pagina<PermisoCatalogo>> {
        let orden = Orden::analizar(orden, repo::ORDEN_PERMISOS)?;
        let mut conexion = self.pool.acquire().await?;
        self.exigir_ver_catalogo(&mut conexion, actor).await?;
        let modulo = modulo.map(str::trim).filter(|m| !m.is_empty());
        let mut permisos: Vec<PermisoCatalogo> = repo::permisos(&mut conexion, modulo)
            .await?
            .into_iter()
            .map(|p| PermisoCatalogo {
                codigo: p.codigo,
                modulo: p.modulo,
                descripcion: p.descripcion,
                sensible: p.sensible,
            })
            .collect();
        orden.ordenar(&mut permisos, |campo, a, b| match campo {
            "codigo" => a.codigo.cmp(&b.codigo),
            "modulo" => a.modulo.cmp(&b.modulo),
            _ => unreachable!("campo de orden validado"),
        });
        paginar(permisos, paginacion)
    }

    /// Lista los permisos concedidos a un rol (permiso `ident.permisos_ver`).
    pub async fn listar_concesiones(
        &self,
        actor: &Sujeto,
        rol: &str,
        paginacion: Paginacion,
        orden: Option<&str>,
    ) -> Resultado<Pagina<ConcesionRol>> {
        let orden = Orden::analizar(orden, repo::ORDEN_CONCESIONES)?;
        let mut conexion = self.pool.acquire().await?;
        self.exigir_ver_catalogo(&mut conexion, actor).await?;
        let rol = repo::roles(&mut conexion)
            .await?
            .into_iter()
            .find(|r| r.codigo == rol)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("rol".into()))?;
        let mut concesiones: Vec<ConcesionRol> = repo::concesiones_de_rol(&mut conexion, rol.id)
            .await?
            .into_iter()
            .map(|c| ConcesionRol {
                id: c.id,
                permiso: c.permiso,
                sensible: c.sensible,
                departamento: c.departamento,
                // Un valor desconocido se trata como el más restrictivo.
                ambito: Ambito::desde_texto(&c.ambito).unwrap_or(Ambito::DepartamentoPropio),
            })
            .collect();
        orden.ordenar(&mut concesiones, |campo, a, b| match campo {
            "permiso" => a.permiso.cmp(&b.permiso),
            "ambito" => a.ambito.como_texto().cmp(b.ambito.como_texto()),
            "departamento" => a.departamento.cmp(&b.departamento),
            _ => unreachable!("campo de orden validado"),
        });
        paginar(concesiones, paginacion)
    }

    /// Crea un rol nuevo, sin permisos (permiso `ident.roles_gestionar`; P-20).
    ///
    /// Devuelve su identificador. Los permisos se le conceden después, uno a uno (RN-17).
    pub async fn crear_rol(&self, actor: &Sujeto, datos: &NuevoRol<'_>) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        if !matriz.alcance(actor, permiso::ROLES_GESTIONAR).cubre(None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                "ident_rol",
                None,
                json!({ "codigo": datos.codigo }),
                permiso::ROLES_GESTIONAR,
            )
            .await);
        }
        validar_codigo_de_rol(datos.codigo)?;
        let nombre = validar_nombre_de_rol(datos.nombre)?;
        let descripcion = validar_descripcion(datos.descripcion)?;
        if repo::rol_por_codigo_bloqueando(&mut tx, datos.codigo)
            .await?
            .is_some()
        {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un rol con ese código".into(),
            ));
        }
        let id =
            repo::crear_rol(&mut tx, datos.codigo, nombre, descripcion, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, "ident_rol")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_despues(json!({
                    "codigo": datos.codigo,
                    "nombre": nombre,
                    "descripcion": descripcion,
                })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(id)
    }

    /// Cambia el nombre o la descripción de un rol (permiso `ident.roles_gestionar`).
    ///
    /// El código no cambia nunca. Los roles de sistema no se modifican.
    pub async fn modificar_rol(
        &self,
        actor: &Sujeto,
        codigo: &str,
        cambios: &CambiosRol<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        if !matriz.alcance(actor, permiso::ROLES_GESTIONAR).cubre(None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                "ident_rol",
                None,
                json!({ "codigo": codigo }),
                permiso::ROLES_GESTIONAR,
            )
            .await);
        }
        let rol = rol_bloqueado(&mut tx, codigo).await?;
        if rol.es_sistema {
            return Err(ErrorNucleo::Conflicto(
                "los roles de sistema no se modifican".into(),
            ));
        }
        if cambios.nombre.is_none() && cambios.descripcion.is_none() {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica el nombre o la descripción que cambian",
            ));
        }
        let nombre = match cambios.nombre {
            Some(n) => validar_nombre_de_rol(n)?.to_string(),
            None => rol.nombre.clone(),
        };
        let descripcion = match cambios.descripcion {
            Some(d) => validar_descripcion(Some(d))?.map(str::to_string),
            None => rol.descripcion.clone(),
        };
        repo::modificar_rol(
            &mut tx,
            rol.id,
            &nombre,
            descripcion.as_deref(),
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, "ident_rol")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(rol.id)
                .con_antes(foto_de_rol(&rol))
                .con_despues(json!({
                    "codigo": rol.codigo,
                    "nombre": nombre,
                    "descripcion": descripcion,
                    "estado": rol.estado,
                })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }

    /// Da de baja un rol (permiso `ident.roles_gestionar`; PI-98).
    ///
    /// El rol y sus concesiones se conservan y admite un alta posterior. No se da de baja un rol
    /// de sistema ni uno que alguien tenga asignado: primero hay que retirárselo.
    pub async fn dar_de_baja_rol(&self, actor: &Sujeto, codigo: &str) -> Resultado<()> {
        self.cambiar_estado_de_rol(actor, codigo, false).await
    }

    /// Reactiva un rol dado de baja, con las concesiones que tenía (permiso
    /// `ident.roles_gestionar`).
    pub async fn reactivar_rol(&self, actor: &Sujeto, codigo: &str) -> Resultado<()> {
        self.cambiar_estado_de_rol(actor, codigo, true).await
    }

    async fn cambiar_estado_de_rol(
        &self,
        actor: &Sujeto,
        codigo: &str,
        alta: bool,
    ) -> Resultado<()> {
        let accion = if alta { Accion::Alta } else { Accion::Baja };
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        if !matriz.alcance(actor, permiso::ROLES_GESTIONAR).cubre(None) {
            return Err(denegar(
                tx,
                actor,
                accion,
                "ident_rol",
                None,
                json!({ "codigo": codigo, "cambio": if alta { "reactivar" } else { "baja" } }),
                permiso::ROLES_GESTIONAR,
            )
            .await);
        }
        let rol = rol_bloqueado(&mut tx, codigo).await?;
        let de_alta = rol.estado == ESTADO_ALTA;
        if alta && de_alta {
            return Err(ErrorNucleo::Conflicto("el rol no está dado de baja".into()));
        }
        if !alta {
            if rol.es_sistema {
                return Err(ErrorNucleo::Conflicto(
                    "los roles de sistema no se dan de baja".into(),
                ));
            }
            if !de_alta {
                return Err(ErrorNucleo::Conflicto("el rol ya está dado de baja".into()));
            }
            let titulares = repo::contar_titulares_de_rol(&mut tx, rol.id).await?;
            if titulares > 0 {
                return Err(ErrorNucleo::Conflicto(format!(
                    "lo tienen asignado {titulares} usuarios; retíraselo antes de darlo de baja"
                )));
            }
        }
        repo::cambiar_estado_rol(&mut tx, rol.id, alta, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, "ident_rol")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(rol.id)
                .con_antes(json!({ "codigo": rol.codigo, "estado": rol.estado }))
                .con_despues(json!({
                    "codigo": rol.codigo,
                    "estado": if alta { "alta" } else { "baja" },
                })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }

    /// Concede un permiso a un rol (permiso `ident.permisos_gestionar`; RN-17, P-04).
    ///
    /// Devuelve el identificador de la concesión. Vale desde ese mismo instante (P-21).
    pub async fn conceder_permiso(
        &self,
        actor: &Sujeto,
        rol: &str,
        datos: &NuevaConcesion<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        let detalle = json!({
            "rol": rol,
            "permiso": datos.permiso,
            "departamento": datos.departamento,
            "ambito": datos.ambito.como_texto(),
        });
        if let Some(falta) = falta_para_conceder(&matriz, actor, datos.permiso) {
            return Err(denegar(
                tx,
                actor,
                Accion::Permiso,
                "ident_rol_permiso",
                None,
                json!({ "conceder": detalle }),
                falta,
            )
            .await);
        }
        let fila_rol = rol_bloqueado(&mut tx, rol).await?;
        if fila_rol.estado != ESTADO_ALTA {
            return Err(ErrorNucleo::Conflicto("el rol está dado de baja".into()));
        }
        let Some(fila_permiso) = repo::permiso_por_codigo(&mut tx, datos.permiso).await? else {
            return Err(ErrorNucleo::validacion(
                "permiso",
                "no existe en el catálogo de permisos",
            ));
        };
        validar_concesion(&fila_rol.codigo, fila_permiso.sensible, datos.ambito)?;
        let departamento_id =
            match datos.departamento {
                None => None,
                Some(d) => Some(repo::departamento_de_alta(&mut tx, d).await?.ok_or_else(
                    || ErrorNucleo::validacion("departamento", "no existe o está dado de baja"),
                )?),
            };
        if repo::existe_concesion(&mut tx, fila_rol.id, fila_permiso.id, departamento_id).await? {
            return Err(ErrorNucleo::Conflicto(
                "el rol ya tiene ese permiso; para cambiar su ámbito, retíralo y concédelo de nuevo"
                    .into(),
            ));
        }
        let id = repo::crear_concesion(
            &mut tx,
            fila_rol.id,
            fila_permiso.id,
            departamento_id,
            datos.ambito,
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Permiso, "ident_rol_permiso")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_despues(json!({ "conceder": detalle, "sensible": fila_permiso.sensible })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(id)
    }

    /// Retira un permiso a un rol, con efecto inmediato (permiso `ident.permisos_gestionar`;
    /// P-04, P-21).
    pub async fn retirar_permiso(
        &self,
        actor: &Sujeto,
        rol: &str,
        concesion_id: u64,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        // Sin el permiso general no se llega a saber si la concesión existe.
        if let Some(falta) = falta_para_conceder(&matriz, actor, "") {
            return Err(denegar(
                tx,
                actor,
                Accion::Permiso,
                "ident_rol_permiso",
                Some(concesion_id),
                json!({ "retirar": { "rol": rol } }),
                falta,
            )
            .await);
        }
        let fila_rol = rol_bloqueado(&mut tx, rol).await?;
        let concesion = repo::concesion_por_id_bloqueando(&mut tx, concesion_id)
            .await?
            .filter(|c| c.rol_id == fila_rol.id)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("permiso del rol".into()))?;
        let detalle = json!({
            "rol": fila_rol.codigo,
            "permiso": concesion.permiso,
            "departamento": concesion.departamento,
            "ambito": concesion.ambito,
        });
        if let Some(falta) = falta_para_conceder(&matriz, actor, &concesion.permiso) {
            return Err(denegar(
                tx,
                actor,
                Accion::Permiso,
                "ident_rol_permiso",
                Some(concesion_id),
                json!({ "retirar": detalle }),
                falta,
            )
            .await);
        }
        repo::borrar_concesion(&mut tx, concesion_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Permiso, "ident_rol_permiso")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(concesion_id)
                .con_antes(json!({ "retirar": detalle })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::catalogo::matriz_inicial;
    use crate::permisos::RolAsignado;

    fn sujeto(roles: &[(&str, Option<&str>)]) -> Sujeto {
        Sujeto {
            usuario_id: 1,
            activo: true,
            roles: roles.iter().map(|(r, d)| RolAsignado::new(r, *d)).collect(),
        }
    }

    #[test]
    fn quien_concede_cada_permiso() {
        let m = matriz_inicial();
        let superadmin = sujeto(&[(ROL_SUPERADMIN, None)]);
        let admin = sujeto(&[("ADMIN", Some("ADM"))]);
        let jefe = sujeto(&[("JEFE_DEPTO", Some("VENT"))]);

        // P-04: el administrador concede; el jefe lo solicita.
        assert_eq!(falta_para_conceder(&m, &admin, "docs.documentos_ver"), None);
        assert_eq!(
            falta_para_conceder(&m, &jefe, "docs.documentos_ver"),
            Some(permiso::PERMISOS_GESTIONAR)
        );
        // P-04 y P-07: lo reservado, solo el superadministrador.
        for reservado in PERMISOS_RESERVADOS {
            assert_eq!(falta_para_conceder(&m, &admin, reservado), Some(*reservado));
            assert_eq!(falta_para_conceder(&m, &superadmin, reservado), None);
        }
        let mut de_baja = superadmin.clone();
        de_baja.activo = false;
        assert_eq!(
            falta_para_conceder(&m, &de_baja, "docs.documentos_ver"),
            Some(permiso::PERMISOS_GESTIONAR)
        );
    }

    #[test]
    fn reglas_de_toda_concesion() {
        // P-07: al superadministrador no se le concede nada.
        assert!(validar_concesion(ROL_SUPERADMIN, false, Ambito::Todos).is_err());
        // P-05: lo sensible no entra en el acceso transversal de los jefes.
        assert!(validar_concesion(ROL_JEFE, true, Ambito::Todos).is_err());
        assert!(validar_concesion(ROL_JEFE, true, Ambito::DepartamentoPropio).is_ok());
        assert!(validar_concesion(ROL_JEFE, false, Ambito::Todos).is_ok());
        assert!(validar_concesion("ADMIN", true, Ambito::Todos).is_ok());
    }

    #[test]
    fn formato_de_los_datos_de_un_rol() {
        for bueno in ["AUDITOR", "JEFE_TURNO_2", "AB"] {
            assert!(validar_codigo_de_rol(bueno).is_ok(), "{bueno}");
        }
        let largo = "A".repeat(41);
        for malo in [
            "",
            "A",
            "auditor",
            "2TURNO",
            "CON ESPACIO",
            "ÑU",
            largo.as_str(),
        ] {
            assert!(validar_codigo_de_rol(malo).is_err(), "{malo}");
        }
        assert_eq!(validar_nombre_de_rol("  Auditor  ").ok(), Some("Auditor"));
        assert!(validar_nombre_de_rol("   ").is_err());
        assert!(validar_nombre_de_rol(&"n".repeat(101)).is_err());
        assert_eq!(validar_descripcion(Some("  ")).ok(), Some(None));
        assert!(validar_descripcion(Some(&"d".repeat(501))).is_err());
    }

    #[test]
    fn paginacion_en_memoria() {
        let lista: Vec<u32> = (1..=5).collect();
        let p = paginar(lista.clone(), Paginacion { pagina: 2, tam: 2 }).expect("página");
        assert_eq!((p.datos, p.total), (vec![3, 4], 5));
        let p = paginar(lista.clone(), Paginacion { pagina: 4, tam: 2 }).expect("página");
        assert!(p.datos.is_empty());
        assert!(paginar(lista.clone(), Paginacion { pagina: 0, tam: 2 }).is_err());
        assert!(
            paginar(
                lista,
                Paginacion {
                    pagina: 1,
                    tam: 201
                }
            )
            .is_err()
        );
    }
}
