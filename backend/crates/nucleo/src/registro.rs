//! Registro de módulos en compilación y activación por configuración (ADR-0005).
//!
//! El binario registra todos los módulos que conoce; la configuración (`AMASON_MODULOS`) dice
//! cuáles se activan. Al arrancar se comprueba que:
//! - los códigos son únicos y válidos y todo módulo activo está registrado;
//! - cada dependencia de un módulo activo está registrada, activa y es compatible;
//! - no hay ciclos;
//! - los permisos declarados tienen la forma `modulo.accion`.
//!
//! El resultado es la lista de módulos activos en orden de dependencias, que es el orden en que
//! se aplican sus migraciones.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use crate::errores::{ErrorNucleo, Resultado};
use crate::modulo::{DescriptorModulo, Modulo};

/// Módulo activo ya validado.
#[derive(Clone)]
pub struct ModuloActivo {
    pub descriptor: DescriptorModulo,
    pub modulo: Arc<dyn Modulo>,
}

/// Registro de los módulos compilados en el binario.
#[derive(Default)]
pub struct RegistroModulos {
    modulos: BTreeMap<&'static str, Arc<dyn Modulo>>,
}

fn error(mensaje: String) -> ErrorNucleo {
    ErrorNucleo::validacion("AMASON_MODULOS", mensaje)
}

fn codigo_valido(c: &str) -> bool {
    !c.is_empty()
        && c.chars()
            .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '_')
        && c.chars().next().is_some_and(|x| x.is_ascii_lowercase())
}

impl RegistroModulos {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra un módulo. Falla si el código no es válido o ya estaba registrado.
    pub fn registrar(&mut self, modulo: impl Modulo + 'static) -> Resultado<()> {
        let codigo = modulo.descriptor().codigo;
        if !codigo_valido(codigo) {
            return Err(error(format!("código de módulo no válido: «{codigo}»")));
        }
        if self.modulos.contains_key(codigo) {
            return Err(error(format!("módulo registrado dos veces: «{codigo}»")));
        }
        self.modulos.insert(codigo, Arc::new(modulo));
        Ok(())
    }

    /// Descriptores de todos los módulos registrados, activos o no.
    pub fn registrados(&self) -> Vec<DescriptorModulo> {
        self.modulos.values().map(|m| m.descriptor()).collect()
    }

    /// Valida la activación pedida y devuelve los módulos activos en orden de dependencias.
    pub fn resolver(&self, activos: &[String]) -> Resultado<Vec<ModuloActivo>> {
        let mut pedidos: Vec<&'static str> = Vec::new();
        for codigo in activos {
            let Some((&codigo, _)) = self.modulos.get_key_value(codigo.as_str()) else {
                return Err(error(format!("módulo activo desconocido: «{codigo}»")));
            };
            if !pedidos.contains(&codigo) {
                pedidos.push(codigo);
            }
        }

        let activos_set: HashSet<&str> = pedidos.iter().copied().collect();
        for &codigo in &pedidos {
            let d = self.modulos[codigo].descriptor();
            for p in &d.permisos {
                p.validar(codigo)?;
            }
            for dep in &d.dependencias {
                let Some(m) = self.modulos.get(dep.modulo) else {
                    return Err(error(format!(
                        "«{codigo}» necesita «{}», que no está registrado",
                        dep.modulo
                    )));
                };
                if !activos_set.contains(dep.modulo) {
                    return Err(error(format!(
                        "«{codigo}» necesita «{}», que no está activo",
                        dep.modulo
                    )));
                }
                let v = m.descriptor().version;
                if !v.compatible_con(&dep.version_minima) {
                    return Err(error(format!(
                        "«{codigo}» necesita «{}» {} o compatible y hay {v}",
                        dep.modulo, dep.version_minima
                    )));
                }
            }
        }

        // Orden topológico (dependencias primero); detecta ciclos.
        let mut orden: Vec<ModuloActivo> = Vec::new();
        let mut hechos: HashSet<&str> = HashSet::new();
        let mut en_curso: Vec<&str> = Vec::new();
        for &codigo in &pedidos {
            self.visitar(codigo, &mut hechos, &mut en_curso, &mut orden)?;
        }
        Ok(orden)
    }

    fn visitar(
        &self,
        codigo: &'static str,
        hechos: &mut HashSet<&'static str>,
        en_curso: &mut Vec<&'static str>,
        orden: &mut Vec<ModuloActivo>,
    ) -> Resultado<()> {
        if hechos.contains(codigo) {
            return Ok(());
        }
        if en_curso.contains(&codigo) {
            en_curso.push(codigo);
            return Err(error(format!(
                "dependencia circular: {}",
                en_curso.join(" → ")
            )));
        }
        en_curso.push(codigo);
        let modulo = Arc::clone(&self.modulos[codigo]);
        let descriptor = modulo.descriptor();
        for dep in &descriptor.dependencias {
            let (&clave, _) = self
                .modulos
                .get_key_value(dep.modulo)
                .ok_or_else(|| error(format!("dependencia desconocida «{}»", dep.modulo)))?;
            self.visitar(clave, hechos, en_curso, orden)?;
        }
        en_curso.pop();
        hechos.insert(codigo);
        orden.push(ModuloActivo { descriptor, modulo });
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modulo::Dependencia;
    use crate::permisos::Permiso;
    use crate::version::Version;

    struct Falso(DescriptorModulo);
    impl Modulo for Falso {
        fn descriptor(&self) -> DescriptorModulo {
            self.0.clone()
        }
    }

    fn m(codigo: &'static str, version: Version, deps: &[(&'static str, Version)]) -> Falso {
        Falso(DescriptorModulo {
            codigo,
            nombre: codigo,
            version,
            dependencias: deps
                .iter()
                .map(|&(modulo, version_minima)| Dependencia {
                    modulo,
                    version_minima,
                })
                .collect(),
            permisos: vec![],
        })
    }

    fn v(a: u32, b: u32) -> Version {
        Version::new(a, b, 0)
    }

    fn activos(c: &[&str]) -> Vec<String> {
        c.iter().map(|s| s.to_string()).collect()
    }

    fn registro(ms: Vec<Falso>) -> RegistroModulos {
        let mut r = RegistroModulos::new();
        for x in ms {
            r.registrar(x).expect("registro válido");
        }
        r
    }

    #[test]
    fn ordena_por_dependencias() {
        let r = registro(vec![
            m("correo", v(1, 0), &[("identidad", v(1, 0))]),
            m("identidad", v(1, 2), &[]),
            m(
                "envios",
                v(1, 0),
                &[("identidad", v(1, 1)), ("correo", v(1, 0))],
            ),
        ]);
        let orden: Vec<_> = r
            .resolver(&activos(&["envios", "correo", "identidad"]))
            .expect("resuelve")
            .iter()
            .map(|x| x.descriptor.codigo)
            .collect();
        assert_eq!(orden, vec!["identidad", "correo", "envios"]);
    }

    #[test]
    fn modulo_inactivo_no_aparece() {
        let r = registro(vec![
            m("identidad", v(1, 0), &[]),
            m("correo", v(1, 0), &[]),
        ]);
        let res = r.resolver(&activos(&["identidad"])).expect("resuelve");
        assert_eq!(res.len(), 1);
        assert_eq!(r.registrados().len(), 2);
    }

    #[test]
    fn errores_de_activacion() {
        let r = registro(vec![
            m("identidad", v(2, 0), &[]),
            m("correo", v(1, 0), &[("identidad", v(1, 0))]),
            m("pagos", v(1, 0), &[("facturas", v(1, 0))]),
        ]);
        let msg = |a: &[&str]| {
            r.resolver(&activos(a))
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default()
        };
        assert!(msg(&["desconocido"]).contains("desconocido"));
        assert!(msg(&["correo"]).contains("no está activo"));
        assert!(msg(&["correo", "identidad"]).contains("compatible"));
        assert!(msg(&["pagos"]).contains("no está registrado"));
    }

    #[test]
    fn detecta_ciclos() {
        let r = registro(vec![
            m("a", v(1, 0), &[("b", v(1, 0))]),
            m("b", v(1, 0), &[("a", v(1, 0))]),
        ]);
        let e = r.resolver(&activos(&["a", "b"])).err().expect("ciclo");
        assert!(e.to_string().contains("circular"));
    }

    #[test]
    fn rechaza_codigos_y_permisos_invalidos() {
        let mut r = RegistroModulos::new();
        assert!(r.registrar(m("Correo", v(1, 0), &[])).is_err());
        assert!(r.registrar(m("correo", v(1, 0), &[])).is_ok());
        assert!(r.registrar(m("correo", v(1, 0), &[])).is_err());

        let mut con_permiso = m("docs", v(1, 0), &[]);
        con_permiso.0.permisos = vec![Permiso::new("correo.enviar", "")];
        let mut r = RegistroModulos::new();
        r.registrar(con_permiso).expect("registro");
        assert!(r.resolver(&activos(&["docs"])).is_err());
    }
}
