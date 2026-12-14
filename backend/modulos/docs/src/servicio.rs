//! Casos de uso de «Gestión documental»: servicio y comprobación de permisos.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106, PI-94), también cuando se deniega. Los permisos se preguntan a identidad por su
//! interfaz pública y se leen en cada operación (P-21).
//!
//! **Departamento propietario (P-16).** Los permisos se dan por el departamento propietario de
//! la carpeta: una carpeta raíz pertenece a un departamento, sus subcarpetas y documentos
//! heredan ese departamento. Así, un jefe consulta los documentos de todos los departamentos y
//! modifica solo los del suyo (RF-108, RN-24, P-03), tal como dice la matriz.
//!
//! **Documentos sensibles (RF-16, RN-24, P-05). [PROVISIONAL] (PI-112):** la matriz no tiene
//! todavía un permiso sensible de documentos. Mientras tanto, un documento marcado como sensible
//! solo lo ve y lo toca, además de tener el permiso, quien tiene un rol en su departamento, el
//! administrador o el superadministrador: queda fuera del acceso transversal de los jefes.

use ident::interfaz::{self, Departamento};
use ident::permisos::{Alcance, MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::{MySql, MySqlConnection, MySqlPool, Transaction};

use crate::CODIGO;
use crate::almacen::Almacen;
use crate::dominio;

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Rol del administrador, que ve también los documentos sensibles.
pub const ROL_ADMIN: &str = "ADMIN";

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

/// Permisos vigentes y departamentos, leídos al empezar cada operación.
pub(crate) struct Permisos {
    matriz: MatrizPermisos,
    departamentos: Vec<Departamento>,
}

impl Permisos {
    pub(crate) async fn leer(conexion: &mut MySqlConnection) -> Resultado<Self> {
        Ok(Self {
            matriz: interfaz::matriz_vigente(conexion).await?,
            departamentos: interfaz::departamentos(conexion).await?,
        })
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

    /// Departamentos de alta, por código.
    pub(crate) fn departamentos_de_alta(&self) -> impl Iterator<Item = &Departamento> {
        self.departamentos.iter().filter(|d| d.de_alta)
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
