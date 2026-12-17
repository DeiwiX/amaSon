//! Casos de uso de «Gestión documental»: servicio y comprobación de permisos.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106, PI-94), también cuando se deniega. Los permisos se preguntan a identidad por su
//! interfaz pública y se leen en cada operación (P-21).
//!
//! **Privilegios por carpeta (RF-149, §8.1 punto 14; ADR-0024).** Lo que cada persona puede
//! hacer en una carpeta y en sus documentos lo decide su nivel de privilegio en esa rama
//! ([`crate::privilegios`]): leer para consultar y descargar; escribir para subir, modificar,
//! crear subcarpetas y enviar documentos a la papelera; gestionar para renombrar, mover y
//! enviar carpetas a la papelera y conceder privilegios. El departamento de la carpeta ya no da
//! acceso por sí solo (sustituye P-16). La eliminación definitiva sigue pidiendo, además de
//! gestionar la rama, el permiso `docs.documentos_eliminar` de la matriz (P-08).
//!
//! **Documentos sensibles (RF-16, RN-24, P-05). [PROVISIONAL] (PI-112):** la matriz no tiene
//! todavía un permiso sensible de documentos. Mientras tanto, un documento marcado como sensible
//! solo lo ve y lo toca, además de tener el permiso, quien tiene un rol en su departamento, el
//! administrador o el superadministrador: queda fuera del acceso transversal de los jefes.

use std::collections::HashMap;

use ident::interfaz::{self, Departamento, Rol};
use ident::permisos::{Alcance, MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::{MySql, MySqlConnection, MySqlPool, Transaction};

use crate::CODIGO;
use crate::almacen::Almacen;
use crate::dominio;
use crate::privilegios::{self, Arbol, Asignacion, Destinatario, Nivel};
use crate::repositorio as repo;

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Rol del administrador, que ve también los documentos sensibles.
pub const ROL_ADMIN: &str = privilegios::ROL_ADMIN;

/// Parámetro con los días de papelera (PI-93).
pub const PARAMETRO_PAPELERA_DIAS: &str = "docs.papelera_dias";

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioDocs {
    pub(crate) pool: MySqlPool,
    pub(crate) almacen: Almacen,
}

impl ServicioDocs {
    pub fn new(pool: MySqlPool, almacen: Almacen) -> Self {
        Self { pool, almacen }
    }
}

/// Página de un listado (ADR-0010).
#[derive(Debug, Clone)]
pub struct Pagina<T> {
    pub datos: Vec<T>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Comprueba la página y el tamaño de un listado (ADR-0010).
pub(crate) fn validar_paginacion(pagina: u32, tam: u32) -> Resultado<()> {
    if pagina == 0 {
        return Err(ErrorNucleo::validacion("pagina", "empieza en 1"));
    }
    if tam == 0 || tam > TAM_MAXIMO {
        return Err(ErrorNucleo::validacion(
            "tam",
            format!("debe estar entre 1 y {TAM_MAXIMO}"),
        ));
    }
    Ok(())
}

/// Resultado de pedir un nivel de privilegio en una carpeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Acceso {
    /// No la ve: se responde como si no existiera.
    Oculta,
    /// La ve, pero no llega al nivel pedido.
    Insuficiente,
    Permitido,
}

/// Permisos vigentes, departamentos, roles y privilegios por carpeta, leídos al empezar cada
/// operación (P-21).
pub(crate) struct Permisos {
    matriz: MatrizPermisos,
    departamentos: Vec<Departamento>,
    pub(crate) roles: Vec<Rol>,
    pub(crate) arbol: Arbol,
}

impl Permisos {
    pub(crate) async fn leer(conexion: &mut MySqlConnection) -> Resultado<Self> {
        let matriz = interfaz::matriz_vigente(conexion).await?;
        let departamentos = interfaz::departamentos(conexion).await?;
        let roles = interfaz::roles(conexion).await?;
        let carpetas = repo::arbol_de_carpetas(conexion).await?;
        let filas = repo::privilegios(conexion).await?;
        let codigo_rol: HashMap<u64, &str> =
            roles.iter().map(|r| (r.id, r.codigo.as_str())).collect();
        let codigo_depto: HashMap<u64, &str> = departamentos
            .iter()
            .map(|d| (d.id, d.codigo.as_str()))
            .collect();
        let asignaciones: Vec<Asignacion> = filas
            .into_iter()
            .filter_map(|f| {
                let nivel = Nivel::desde_texto(&f.nivel)?;
                let destinatario = match (f.usuario_id, f.rol_id) {
                    (Some(u), _) => Destinatario::Usuario(u),
                    (None, Some(r)) => Destinatario::Rol {
                        rol: (*codigo_rol.get(&r)?).to_string(),
                        departamento: match f.departamento_id {
                            Some(d) => Some((*codigo_depto.get(&d)?).to_string()),
                            None => None,
                        },
                    },
                    (None, None) => return None,
                };
                Some(Asignacion {
                    carpeta_id: f.carpeta_id,
                    destinatario,
                    nivel,
                })
            })
            .collect();
        Ok(Self {
            arbol: Arbol::new(carpetas, asignaciones),
            matriz,
            departamentos,
            roles,
        })
    }

    /// Indica si el actor usa la gestión documental: lo decide la matriz con
    /// `docs.documentos_ver` en cualquier ámbito (repartidores, clientes y comercios no la
    /// tienen). Dentro, qué carpetas ve lo deciden los privilegios (RF-149, ADR-0024).
    pub(crate) fn usa_documentos(&self, actor: &Sujeto) -> bool {
        privilegios::es_administracion(actor)
            || !matches!(
                self.matriz.alcance(actor, crate::permiso::DOCUMENTOS_VER),
                Alcance::Ninguno
            )
    }

    /// Indica si el actor tiene un permiso de la matriz sobre lo suyo (por ejemplo, el cliente
    /// con `docs.mi_zona_usar`), sin mirar departamentos.
    pub(crate) fn tiene(&self, actor: &Sujeto, permiso: &str) -> bool {
        self.matriz.puede(actor, permiso, None)
    }

    /// Exige que el actor use la gestión documental (403 si no).
    pub(crate) fn exigir_uso(&self, actor: &Sujeto) -> Resultado<()> {
        if self.usa_documentos(actor) {
            Ok(())
        } else {
            Err(prohibido(crate::permiso::DOCUMENTOS_VER))
        }
    }

    /// Nivel de privilegio del actor en la carpeta (RF-149). Sin acceso a la gestión
    /// documental, oculto.
    pub(crate) fn nivel(&self, actor: &Sujeto, carpeta_id: u64) -> Nivel {
        if !self.usa_documentos(actor) {
            return Nivel::Oculto;
        }
        self.arbol.nivel(actor, carpeta_id)
    }

    /// Indica si el actor llega al nivel pedido en la carpeta y, si el dato es sensible, si
    /// puede verlo (P-05, PI-112).
    pub(crate) fn llega(
        &self,
        actor: &Sujeto,
        carpeta_id: u64,
        requerido: Nivel,
        departamento_id: Option<u64>,
        sensible: bool,
    ) -> bool {
        self.nivel(actor, carpeta_id) >= requerido
            && (!sensible || ve_sensibles_de(actor, self.codigo(departamento_id)))
    }

    /// Qué le pasa al actor si pide ese nivel en la carpeta: si no la ve, para él no existe
    /// (404, RF-149); si la ve pero no llega, 403.
    pub(crate) fn acceso(&self, actor: &Sujeto, carpeta_id: u64, requerido: Nivel) -> Acceso {
        let nivel = self.nivel(actor, carpeta_id);
        if nivel < Nivel::Leer {
            Acceso::Oculta
        } else if nivel < requerido {
            Acceso::Insuficiente
        } else {
            Acceso::Permitido
        }
    }

    /// Indica si el actor puede usar un permiso de documentos sobre lo que hay en la carpeta,
    /// según su privilegio (RF-149): ver pide leer; crear, modificar y dar de baja, escribir;
    /// eliminar definitivamente, gestionar y además el permiso de la matriz (P-08). Lo sensible
    /// pide también poder verlo (P-05). Sin carpeta, nunca.
    pub(crate) fn permite(
        &self,
        actor: &Sujeto,
        carpeta_id: Option<u64>,
        permiso: &str,
        departamento_id: Option<u64>,
        sensible: bool,
    ) -> bool {
        let Some(carpeta) = carpeta_id else {
            return false;
        };
        let requerido = nivel_para(permiso);
        self.llega(actor, carpeta, requerido, departamento_id, sensible)
            && (permiso != crate::permiso::DOCUMENTOS_ELIMINAR
                || self.puede(actor, permiso, departamento_id, sensible))
    }

    /// Carpetas que el actor puede ver, ordenadas (`None`: todas).
    pub(crate) fn visibles(&self, actor: &Sujeto) -> Option<Vec<u64>> {
        if !self.usa_documentos(actor) {
            return Some(Vec::new());
        }
        self.arbol.visibles(actor).map(|v| {
            let mut ids: Vec<u64> = v.into_iter().collect();
            ids.sort_unstable();
            ids
        })
    }

    /// Carpetas en las que el actor llega al nivel pedido, ordenadas (`None`: todas).
    pub(crate) fn con_nivel(&self, actor: &Sujeto, requerido: Nivel) -> Option<Vec<u64>> {
        if privilegios::es_administracion(actor) {
            return None;
        }
        let mut ids: Vec<u64> = self
            .visibles(actor)
            .unwrap_or_default()
            .into_iter()
            .filter(|id| self.nivel(actor, *id) >= requerido)
            .collect();
        ids.sort_unstable();
        Some(ids)
    }

    /// Carpetas de primer nivel que ve el actor (RF-149).
    pub(crate) fn cimas(&self, actor: &Sujeto) -> Vec<u64> {
        if !self.usa_documentos(actor) {
            return Vec::new();
        }
        self.arbol.cimas(actor)
    }

    /// Código del rol con ese identificador.
    pub(crate) fn codigo_de_rol(&self, id: Option<u64>) -> Option<&str> {
        let id = id?;
        self.roles
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.codigo.as_str())
    }

    /// Código del departamento con ese identificador.
    pub(crate) fn codigo(&self, id: Option<u64>) -> Option<&str> {
        let id = id?;
        self.departamentos
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.codigo.as_str())
    }

    /// Departamento de alta con ese código.
    pub(crate) fn de_alta(&self, codigo: &str) -> Option<&Departamento> {
        self.departamentos
            .iter()
            .find(|d| d.de_alta && d.codigo.eq_ignore_ascii_case(codigo.trim()))
    }

    /// Indica si el actor puede usar el permiso sobre un dato del departamento indicado.
    pub(crate) fn puede(
        &self,
        actor: &Sujeto,
        permiso: &str,
        departamento_id: Option<u64>,
        sensible: bool,
    ) -> bool {
        let codigo = self.codigo(departamento_id);
        self.matriz.alcance(actor, permiso).cubre(codigo)
            && (!sensible || ve_sensibles_de(actor, codigo))
    }

    /// Identificadores de los departamentos que cubre el permiso (`None`: todos).
    pub(crate) fn alcance(&self, actor: &Sujeto, permiso: &str) -> Option<Vec<u64>> {
        match self.matriz.alcance(actor, permiso) {
            Alcance::Todos => None,
            Alcance::Ninguno => Some(Vec::new()),
            Alcance::Departamentos(codigos) => Some(
                self.departamentos
                    .iter()
                    .filter(|d| codigos.contains(&d.codigo))
                    .map(|d| d.id)
                    .collect(),
            ),
        }
    }

    /// Departamentos cuyos documentos sensibles puede ver el actor (`None`: todos).
    pub(crate) fn sensibles_de(&self, actor: &Sujeto) -> Option<Vec<u64>> {
        if ve_todos_los_sensibles(actor) {
            return None;
        }
        Some(
            self.departamentos
                .iter()
                .filter(|d| ve_sensibles_de(actor, Some(&d.codigo)))
                .map(|d| d.id)
                .collect(),
        )
    }
}

/// Nivel de privilegio que pide cada permiso de documentos (RF-149).
pub(crate) fn nivel_para(permiso: &str) -> Nivel {
    match permiso {
        crate::permiso::DOCUMENTOS_VER => Nivel::Leer,
        crate::permiso::DOCUMENTOS_ELIMINAR => Nivel::Gestionar,
        _ => Nivel::Escribir,
    }
}

fn ve_todos_los_sensibles(actor: &Sujeto) -> bool {
    actor.activo
        && (actor.es_superadministrador() || actor.roles.iter().any(|r| r.rol == ROL_ADMIN))
}

/// [PROVISIONAL] (PI-112): ver un documento sensible exige un rol en su departamento, salvo al
/// administrador y al superadministrador.
fn ve_sensibles_de(actor: &Sujeto, departamento: Option<&str>) -> bool {
    ve_todos_los_sensibles(actor)
        || departamento.is_some_and(|d| {
            actor
                .roles
                .iter()
                .any(|r| r.departamento.as_deref() == Some(d))
        })
}

/// Lee los días de papelera del parámetro del módulo (PI-93).
pub(crate) async fn dias_de_papelera(conexion: &mut MySqlConnection) -> Resultado<i64> {
    let parametro = nucleo::parametros::por_clave(conexion, PARAMETRO_PAPELERA_DIAS).await?;
    Ok(dominio::dias_de_papelera(
        parametro.as_ref().map(|p| p.valor.as_str()),
    ))
}

/// Apunta el intento denegado, confirma la transacción y devuelve el error 403.
pub(crate) async fn denegar(
    mut tx: Transaction<'_, MySql>,
    actor: &Sujeto,
    accion: Accion,
    entidad: &'static str,
    entidad_id: Option<u64>,
    detalle: Value,
    permiso: &str,
) -> ErrorNucleo {
    let mut apunte = Apunte::new(CODIGO, accion, entidad)
        .con_usuario(actor.usuario_id)
        .con_despues(detalle)
        .con_resultado(ResultadoAccion::Denegado);
    if let Some(id) = entidad_id {
        apunte = apunte.con_entidad_id(id);
    }
    if let Err(e) = auditoria::registrar(&mut tx, &apunte).await {
        return e;
    }
    if let Err(e) = tx.commit().await {
        return e.into();
    }
    prohibido(permiso)
}

/// Error 403 de un permiso.
pub(crate) fn prohibido(permiso: &str) -> ErrorNucleo {
    ErrorNucleo::Prohibido {
        permiso: permiso.to_string(),
    }
}

/// Borra del almacén los ficheros de lo que ya se ha eliminado de la base de datos. Un fallo
/// aquí deja un fichero huérfano, nunca una ficha sin fichero: se registra y no se devuelve.
pub(crate) async fn borrar_ficheros(almacen: &Almacen, claves: &[String]) {
    for clave in claves {
        if let Err(e) = almacen.borrar(clave).await {
            tracing::warn!(%clave, error = %e, "no se pudo borrar un fichero del almacén");
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use ident::permisos::{Ambito, Concesion, RolAsignado};

    const VER: &str = "docs.documentos_ver";

    fn sujeto(roles: &[(&str, Option<&str>)]) -> Sujeto {
        Sujeto {
            usuario_id: 1,
            activo: true,
            roles: roles.iter().map(|(r, d)| RolAsignado::new(r, *d)).collect(),
        }
    }

    fn permisos() -> Permisos {
        Permisos {
            roles: Vec::new(),
            arbol: Arbol::default(),
            matriz: MatrizPermisos::new(vec![
                Concesion::new("JEFE_DEPTO", None, VER, Ambito::Todos),
                Concesion::new("VENTAS", None, VER, Ambito::DepartamentoPropio),
                Concesion::new("ADMIN", None, VER, Ambito::Todos),
            ]),
            departamentos: vec![
                Departamento {
                    id: 1,
                    codigo: "VENT".into(),
                    nombre: "Ventas".into(),
                    de_alta: true,
                },
                Departamento {
                    id: 2,
                    codigo: "COMP".into(),
                    nombre: "Compras".into(),
                    de_alta: true,
                },
            ],
        }
    }

    #[test]
    fn el_jefe_ve_todo_menos_los_sensibles_de_otros() {
        let p = permisos();
        let jefe = sujeto(&[("JEFE_DEPTO", Some("COMP"))]);
        assert!(p.puede(&jefe, VER, Some(1), false));
        assert!(p.puede(&jefe, VER, Some(2), false));
        assert!(!p.puede(&jefe, VER, Some(1), true));
        assert!(p.puede(&jefe, VER, Some(2), true));
        assert_eq!(p.alcance(&jefe, VER), None);
        assert_eq!(p.sensibles_de(&jefe), Some(vec![2]));
    }

    #[test]
    fn un_empleado_ve_solo_su_departamento() {
        let p = permisos();
        let vendedor = sujeto(&[("VENTAS", Some("VENT"))]);
        assert!(p.puede(&vendedor, VER, Some(1), true));
        assert!(!p.puede(&vendedor, VER, Some(2), false));
        assert!(!p.puede(&vendedor, VER, None, false));
        assert_eq!(p.alcance(&vendedor, VER), Some(vec![1]));
        assert_eq!(p.alcance(&sujeto(&[]), VER), Some(vec![]));
    }

    #[test]
    fn administracion_ve_los_sensibles() {
        let p = permisos();
        let admin = sujeto(&[("ADMIN", Some("ADMI"))]);
        assert!(p.puede(&admin, VER, Some(1), true));
        assert_eq!(p.sensibles_de(&admin), None);
        let root = sujeto(&[("SUPERADMIN", None)]);
        assert!(p.puede(&root, "docs.documentos_eliminar", Some(2), true));
    }

    #[test]
    fn paginacion() {
        assert!(validar_paginacion(1, 50).is_ok());
        assert!(validar_paginacion(0, 50).is_err());
        assert!(validar_paginacion(1, 0).is_err());
        assert!(validar_paginacion(1, 201).is_err());
    }
}
