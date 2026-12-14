//! Modelo de permisos por rol y departamento (RF-14, RF-16, RN-17, RN-24).
//!
//! Lógica pura: decide si un usuario puede ejecutar un permiso sobre un recurso a partir de las
//! concesiones vigentes. Las concesiones se guardan en BD y se conceden o retiran a mano; aquí no
//! hay ninguna matriz fija (el catálogo inicial de [`crate::catalogo`] es provisional, PI-67).
//!
//! Reglas:
//! - Denegado por defecto: sin concesión que lo permita, la respuesta es no.
//! - Un usuario dado de baja no puede nada.
//! - Quien tiene el rol de sistema [`ROL_SUPERADMIN`] y está activo lo puede todo (RF-11).
//! - Un usuario tiene roles, cada uno opcionalmente en un departamento (`ident_usuario_rol`).
//! - Una concesión se aplica a un rol y, opcionalmente, solo a quienes lo tienen en un
//!   departamento concreto (por ejemplo, empleados de contabilidad): `ident_rol_permiso`.
//! - El ámbito de la concesión dice sobre qué recursos vale: los del departamento en el que el
//!   usuario tiene el rol o los de cualquiera (acceso transversal, RN-24).

use nucleo::{ErrorNucleo, Resultado};

/// Código del rol de sistema que lo puede todo.
pub const ROL_SUPERADMIN: &str = "SUPERADMIN";

/// Sobre qué recursos vale una concesión (columna `ident_rol_permiso.ambito`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ambito {
    /// Solo recursos del departamento en el que el usuario tiene el rol (o sin departamento).
    DepartamentoPropio,
    /// Recursos de cualquier departamento.
    Todos,
}

/// Permiso concedido a un rol, opcionalmente limitado a un departamento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Concesion {
    /// Código del rol al que se concede.
    pub rol: String,
    /// Si se indica, solo vale para usuarios de ese departamento.
    pub departamento: Option<String>,
    /// Código del permiso (`modulo.accion`).
    pub permiso: String,
    pub ambito: Ambito,
}

impl Ambito {
    /// Valor guardado en la base de datos.
    pub fn como_texto(self) -> &'static str {
        match self {
            Ambito::DepartamentoPropio => "propio",
            Ambito::Todos => "todos",
        }
    }

    /// Interpreta el valor guardado en la base de datos.
    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "propio" => Some(Ambito::DepartamentoPropio),
            "todos" => Some(Ambito::Todos),
            _ => None,
        }
    }
}

impl Concesion {
    pub fn new(rol: &str, departamento: Option<&str>, permiso: &str, ambito: Ambito) -> Self {
        Self {
            rol: rol.into(),
            departamento: departamento.map(Into::into),
            permiso: permiso.into(),
            ambito,
        }
    }
}

/// Rol vigente de un usuario, opcionalmente en un departamento (`ident_usuario_rol`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolAsignado {
    /// Código del rol.
    pub rol: String,
    /// Código del departamento en el que lo tiene, si lo hay.
    pub departamento: Option<String>,
}

impl RolAsignado {
    pub fn new(rol: &str, departamento: Option<&str>) -> Self {
        Self {
            rol: rol.into(),
            departamento: departamento.map(Into::into),
        }
    }
}

/// Usuario sobre el que se evalúan los permisos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sujeto {
    pub usuario_id: u64,
    /// Cuenta en estado activo (ni bloqueada ni de baja).
    pub activo: bool,
    /// Roles vigentes del usuario.
    pub roles: Vec<RolAsignado>,
}

impl Sujeto {
    /// Indica si tiene el rol de superadministrador.
    pub fn es_superadministrador(&self) -> bool {
        self.roles.iter().any(|r| r.rol == ROL_SUPERADMIN)
    }
}

/// Sobre qué departamentos puede un usuario ejecutar un permiso (para filtrar listados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alcance {
    /// No tiene el permiso.
    Ninguno,
    /// Solo sobre datos de estos departamentos (códigos, ordenados y sin repetir).
    Departamentos(Vec<String>),
    /// Sobre datos de cualquier departamento, y también sobre los que no tienen ninguno.
    Todos,
}

impl Alcance {
    /// Indica si cubre un dato del departamento indicado (`None`: el dato no tiene departamento).
    pub fn cubre(&self, departamento: Option<&str>) -> bool {
        match (self, departamento) {
            (Alcance::Todos, _) => true,
            (Alcance::Departamentos(ds), Some(d)) => ds.iter().any(|x| x == d),
            _ => false,
        }
    }
}

/// Conjunto de concesiones vigentes.
#[derive(Debug, Clone, Default)]
pub struct MatrizPermisos {
    concesiones: Vec<Concesion>,
}

impl MatrizPermisos {
    pub fn new(concesiones: Vec<Concesion>) -> Self {
        Self { concesiones }
    }

    pub fn concesiones(&self) -> &[Concesion] {
        &self.concesiones
    }

    /// Indica si `sujeto` puede ejecutar `permiso` sobre un recurso del departamento
    /// `departamento_recurso` (`None` si el recurso no pertenece a ningún departamento).
    pub fn puede(
        &self,
        sujeto: &Sujeto,
        permiso: &str,
        departamento_recurso: Option<&str>,
    ) -> bool {
        if !sujeto.activo {
            return false;
        }
        if sujeto.es_superadministrador() {
            return true;
        }
        self.concesiones.iter().any(|c| {
            c.permiso == permiso
                && sujeto.roles.iter().any(|r| {
                    r.rol == c.rol
                        && c.departamento
                            .as_deref()
                            .is_none_or(|d| r.departamento.as_deref() == Some(d))
                        && match c.ambito {
                            Ambito::Todos => true,
                            Ambito::DepartamentoPropio => match departamento_recurso {
                                None => true,
                                Some(d) => r.departamento.as_deref() == Some(d),
                            },
                        }
                })
        })
    }

    /// Departamentos sobre los que `sujeto` puede ejecutar `permiso`.
    ///
    /// Es más estricto que [`Self::puede`] con los datos sin departamento: solo los cubre quien
    /// tiene el permiso con ámbito «todos» (P-02, P-12).
    pub fn alcance(&self, sujeto: &Sujeto, permiso: &str) -> Alcance {
        if !sujeto.activo {
            return Alcance::Ninguno;
        }
        if sujeto.es_superadministrador() {
            return Alcance::Todos;
        }
        let mut departamentos = std::collections::BTreeSet::new();
        for c in self.concesiones.iter().filter(|c| c.permiso == permiso) {
            for r in sujeto.roles.iter().filter(|r| {
                r.rol == c.rol
                    && c.departamento
                        .as_deref()
                        .is_none_or(|d| r.departamento.as_deref() == Some(d))
            }) {
                match (c.ambito, &r.departamento) {
                    (Ambito::Todos, _) => return Alcance::Todos,
                    (Ambito::DepartamentoPropio, Some(d)) => {
                        departamentos.insert(d.clone());
                    }
                    (Ambito::DepartamentoPropio, None) => {}
                }
            }
        }
        if departamentos.is_empty() {
            Alcance::Ninguno
        } else {
            Alcance::Departamentos(departamentos.into_iter().collect())
        }
    }

    /// Códigos de los permisos que `sujeto` tiene concedidos por alguno de sus roles, con
    /// cualquier ámbito, ordenados y sin repetir. Sirven para que la interfaz enseñe u oculte
    /// opciones; cada operación vuelve a comprobar el permiso con [`Self::puede`] o
    /// [`Self::alcance`]. Al superadministrador no se le conceden permisos (P-07): quien llama
    /// debe tratarlo aparte.
    pub fn permisos_de(&self, sujeto: &Sujeto) -> Vec<String> {
        if !sujeto.activo {
            return Vec::new();
        }
        let codigos: std::collections::BTreeSet<&str> = self
            .concesiones
            .iter()
            .filter(|c| {
                sujeto.roles.iter().any(|r| {
                    r.rol == c.rol
                        && c.departamento
                            .as_deref()
                            .is_none_or(|d| r.departamento.as_deref() == Some(d))
                })
            })
            .map(|c| c.permiso.as_str())
            .collect();
        codigos.into_iter().map(str::to_owned).collect()
    }

    /// Como [`Self::puede`], pero devuelve el error de dominio que la API traduce a 403.
    pub fn exigir(
        &self,
        sujeto: &Sujeto,
        permiso: &str,
        departamento_recurso: Option<&str>,
    ) -> Resultado<()> {
        if self.puede(sujeto, permiso, departamento_recurso) {
            Ok(())
        } else {
            Err(ErrorNucleo::Prohibido {
                permiso: permiso.to_string(),
            })
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const VER_ALBARANES: &str = "facturacion.albaranes_ver";
    const VER_DOCUMENTOS: &str = "docs.ver";

    fn sujeto(rol: &str, departamento: Option<&str>) -> Sujeto {
        Sujeto {
            usuario_id: 1,
            activo: true,
            roles: vec![RolAsignado::new(rol, departamento)],
        }
    }

    fn matriz() -> MatrizPermisos {
        MatrizPermisos::new(vec![
            // Ejemplo del §8: contabilidad gestiona albaranes; ventas, no.
            Concesion::new("EMPLEADO", Some("CONT"), VER_ALBARANES, Ambito::Todos),
            // Cada empleado ve los documentos de su departamento.
            Concesion::new("EMPLEADO", None, VER_DOCUMENTOS, Ambito::DepartamentoPropio),
            // Los jefes ven los de cualquier departamento (RN-24).
            Concesion::new("JEFE_DEPTO", None, VER_DOCUMENTOS, Ambito::Todos),
        ])
    }

    #[test]
    fn denegado_por_defecto() {
        let m = MatrizPermisos::default();
        assert!(!m.puede(&sujeto("EMPLEADO", Some("VENT")), VER_DOCUMENTOS, None));
        let e = m
            .exigir(&sujeto("EMPLEADO", None), VER_DOCUMENTOS, None)
            .expect_err("debe denegarse");
        assert_eq!(e.codigo(), "prohibido");
    }

    #[test]
    fn permisos_de_un_usuario() {
        let m = matriz();
        assert_eq!(
            m.permisos_de(&sujeto("EMPLEADO", Some("CONT"))),
            vec![VER_DOCUMENTOS.to_string(), VER_ALBARANES.to_string()]
        );
        assert_eq!(
            m.permisos_de(&sujeto("EMPLEADO", Some("VENT"))),
            vec![VER_DOCUMENTOS.to_string()]
        );
        assert!(m.permisos_de(&sujeto("OTRO", None)).is_empty());
        let mut baja = sujeto("JEFE_DEPTO", Some("ALM"));
        baja.activo = false;
        assert!(m.permisos_de(&baja).is_empty());
    }

    #[test]
    fn concesion_limitada_a_un_departamento() {
        let m = matriz();
        assert!(m.puede(&sujeto("EMPLEADO", Some("CONT")), VER_ALBARANES, None));
        assert!(!m.puede(&sujeto("EMPLEADO", Some("VENT")), VER_ALBARANES, None));
        assert!(!m.puede(&sujeto("EMPLEADO", None), VER_ALBARANES, None));
    }

    #[test]
    fn ambito_de_departamento_propio_y_transversal() {
        let m = matriz();
        let de_ventas = sujeto("EMPLEADO", Some("VENT"));
        assert!(m.puede(&de_ventas, VER_DOCUMENTOS, Some("VENT")));
        assert!(!m.puede(&de_ventas, VER_DOCUMENTOS, Some("COMP")));
        assert!(m.puede(&de_ventas, VER_DOCUMENTOS, None));

        let jefe = sujeto("JEFE_DEPTO", Some("VENT"));
        assert!(m.puede(&jefe, VER_DOCUMENTOS, Some("COMP")));
    }

    #[test]
    fn baja_y_superadministrador() {
        let m = matriz();
        let mut s = sujeto("JEFE_DEPTO", Some("VENT"));
        s.activo = false;
        assert!(!m.puede(&s, VER_DOCUMENTOS, Some("VENT")));

        let mut superadmin = sujeto(ROL_SUPERADMIN, None);
        assert!(superadmin.es_superadministrador());
        assert!(m.puede(&superadmin, "cualquier.permiso", Some("COMP")));
        superadmin.activo = false;
        assert!(!m.puede(&superadmin, "cualquier.permiso", None));
    }

    #[test]
    fn varios_roles_se_suman_y_el_ambito_va_con_cada_rol() {
        let m = matriz();
        // Empleado en ventas y en compras: ve los documentos de los dos, no los de almacén.
        let mut s = sujeto("EMPLEADO", Some("VENT"));
        s.roles.push(RolAsignado::new("EMPLEADO", Some("COMP")));
        assert!(m.puede(&s, VER_DOCUMENTOS, Some("VENT")));
        assert!(m.puede(&s, VER_DOCUMENTOS, Some("COMP")));
        assert!(!m.puede(&s, VER_DOCUMENTOS, Some("ALM")));
        // El rol de contabilidad no se «contagia» a quien es empleado de otro departamento.
        assert!(!m.puede(&s, VER_ALBARANES, None));
        s.roles.push(RolAsignado::new("JEFE_DEPTO", Some("VENT")));
        assert!(m.puede(&s, VER_DOCUMENTOS, Some("ALM")));
    }

    #[test]
    fn alcance_para_listados() {
        let m = matriz();
        let mut s = sujeto("EMPLEADO", Some("VENT"));
        assert_eq!(
            m.alcance(&s, VER_DOCUMENTOS),
            Alcance::Departamentos(vec!["VENT".into()])
        );
        assert_eq!(m.alcance(&s, VER_ALBARANES), Alcance::Ninguno);
        s.roles.push(RolAsignado::new("EMPLEADO", Some("COMP")));
        let alcance = m.alcance(&s, VER_DOCUMENTOS);
        assert_eq!(
            alcance,
            Alcance::Departamentos(vec!["COMP".into(), "VENT".into()])
        );
        assert!(alcance.cubre(Some("COMP")));
        assert!(!alcance.cubre(Some("ALM")));
        // Los datos sin departamento solo los cubre el ámbito «todos».
        assert!(!alcance.cubre(None));
        assert_eq!(
            m.alcance(&sujeto("EMPLEADO", None), VER_DOCUMENTOS),
            Alcance::Ninguno
        );

        let jefe = sujeto("JEFE_DEPTO", Some("VENT"));
        assert_eq!(m.alcance(&jefe, VER_DOCUMENTOS), Alcance::Todos);
        assert!(Alcance::Todos.cubre(None));
        assert_eq!(
            m.alcance(&sujeto(ROL_SUPERADMIN, None), "cualquier.permiso"),
            Alcance::Todos
        );
        let mut baja = sujeto("JEFE_DEPTO", Some("VENT"));
        baja.activo = false;
        assert_eq!(m.alcance(&baja, VER_DOCUMENTOS), Alcance::Ninguno);
    }

    #[test]
    fn ambito_como_texto_de_bd() {
        for a in [Ambito::DepartamentoPropio, Ambito::Todos] {
            assert_eq!(Ambito::desde_texto(a.como_texto()), Some(a));
        }
        assert_eq!(Ambito::desde_texto("otro"), None);
    }
}
