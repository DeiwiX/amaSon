//! Modelo de permisos por rol y departamento (RF-14, RF-16, RN-17, RN-24).
//!
//! Lógica pura: decide si un usuario puede ejecutar un permiso sobre un recurso a partir de las
//! concesiones vigentes. Las concesiones se guardan en BD y se conceden o retiran a mano; aquí no
//! hay ninguna matriz fija (el catálogo inicial de [`crate::catalogo`] es provisional, PI-67).
//!
//! Reglas:
//! - Denegado por defecto: sin concesión que lo permita, la respuesta es no.
//! - Un usuario dado de baja no puede nada.
//! - El superadministrador activo lo puede todo (RF-11).
//! - Una concesión se aplica a un rol y, opcionalmente, solo a quienes pertenecen a un
//!   departamento concreto (por ejemplo, empleados de contabilidad).
//! - El ámbito de la concesión dice sobre qué recursos vale: los del propio departamento o los de
//!   cualquiera (acceso transversal, RN-24).

use nucleo::{ErrorNucleo, Resultado};

/// Sobre qué recursos vale una concesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ambito {
    /// Solo recursos del departamento del usuario (o sin departamento).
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

/// Usuario sobre el que se evalúan los permisos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sujeto {
    pub usuario_id: u64,
    pub activo: bool,
    pub superadministrador: bool,
    /// Códigos de los roles del usuario.
    pub roles: Vec<String>,
    /// Departamento al que pertenece, si tiene.
    pub departamento: Option<String>,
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
        if sujeto.superadministrador {
            return true;
        }
        self.concesiones.iter().any(|c| {
            c.permiso == permiso
                && sujeto.roles.iter().any(|r| r == &c.rol)
                && c.departamento
                    .as_deref()
                    .is_none_or(|d| sujeto.departamento.as_deref() == Some(d))
                && match c.ambito {
                    Ambito::Todos => true,
                    Ambito::DepartamentoPropio => match departamento_recurso {
                        None => true,
                        Some(d) => sujeto.departamento.as_deref() == Some(d),
                    },
                }
        })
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
    const VER_DOCUMENTOS: &str = "documentos.ver";

    fn sujeto(rol: &str, departamento: Option<&str>) -> Sujeto {
        Sujeto {
            usuario_id: 1,
            activo: true,
            superadministrador: false,
            roles: vec![rol.into()],
            departamento: departamento.map(Into::into),
        }
    }

    fn matriz() -> MatrizPermisos {
        MatrizPermisos::new(vec![
            // Ejemplo del §8: contabilidad gestiona albaranes; ventas, no.
            Concesion::new(
                "empleado",
                Some("contabilidad"),
                VER_ALBARANES,
                Ambito::Todos,
            ),
            // Cada empleado ve los documentos de su departamento.
            Concesion::new("empleado", None, VER_DOCUMENTOS, Ambito::DepartamentoPropio),
            // Los jefes ven los de cualquier departamento (RN-24).
            Concesion::new("jefe_departamento", None, VER_DOCUMENTOS, Ambito::Todos),
        ])
    }

    #[test]
    fn denegado_por_defecto() {
        let m = MatrizPermisos::default();
        assert!(!m.puede(&sujeto("empleado", Some("ventas")), VER_DOCUMENTOS, None));
        let e = m
            .exigir(&sujeto("empleado", None), VER_DOCUMENTOS, None)
            .expect_err("debe denegarse");
        assert_eq!(e.codigo(), "prohibido");
    }

    #[test]
    fn concesion_limitada_a_un_departamento() {
        let m = matriz();
        assert!(m.puede(
            &sujeto("empleado", Some("contabilidad")),
            VER_ALBARANES,
            None
        ));
        assert!(!m.puede(&sujeto("empleado", Some("ventas")), VER_ALBARANES, None));
        assert!(!m.puede(&sujeto("empleado", None), VER_ALBARANES, None));
    }

    #[test]
    fn ambito_de_departamento_propio_y_transversal() {
        let m = matriz();
        let de_ventas = sujeto("empleado", Some("ventas"));
        assert!(m.puede(&de_ventas, VER_DOCUMENTOS, Some("ventas")));
        assert!(!m.puede(&de_ventas, VER_DOCUMENTOS, Some("compras")));
        assert!(m.puede(&de_ventas, VER_DOCUMENTOS, None));

        let jefe = sujeto("jefe_departamento", Some("ventas"));
        assert!(m.puede(&jefe, VER_DOCUMENTOS, Some("compras")));
    }

    #[test]
    fn baja_y_superadministrador() {
        let m = matriz();
        let mut s = sujeto("jefe_departamento", Some("ventas"));
        s.activo = false;
        assert!(!m.puede(&s, VER_DOCUMENTOS, Some("ventas")));

        let mut superadmin = sujeto("ninguno", None);
        superadmin.superadministrador = true;
        assert!(m.puede(&superadmin, "cualquier.permiso", Some("compras")));
        superadmin.activo = false;
        assert!(!m.puede(&superadmin, "cualquier.permiso", None));
    }

    #[test]
    fn varios_roles_se_suman() {
        let m = matriz();
        let mut s = sujeto("empleado", Some("ventas"));
        assert!(!m.puede(&s, VER_DOCUMENTOS, Some("compras")));
        s.roles.push("jefe_departamento".into());
        assert!(m.puede(&s, VER_DOCUMENTOS, Some("compras")));
    }
}
