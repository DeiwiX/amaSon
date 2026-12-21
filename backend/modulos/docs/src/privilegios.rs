//! Privilegios por carpeta (RF-149, §8.1 punto 14; sustituye P-16; ADR-0024).
//!
//! Cada rama del árbol da a un usuario o a un rol uno de cuatro niveles: oculto, leer,
//! escribir y gestionar. El privilegio se hereda hacia abajo y manda la asignación más cercana a
//! la carpeta. En una misma carpeta, la asignación personal pesa más que las de sus roles; entre
//! varios roles, gana el nivel más alto. Quien no tiene ninguna asignación en la rama no la ve.
//! El administrador y el superadministrador lo ven y lo gestionan todo.
//!
//! Aquí solo está la regla, pura y sin base de datos: [`Arbol`] se carga entero al empezar
//! cada operación (los árboles de carpetas son pequeños) y responde por cualquier carpeta.

use std::collections::{HashMap, HashSet};

use ident::permisos::Sujeto;

/// Rol del administrador, que lo ve y lo gestiona todo (RF-149).
pub const ROL_ADMIN: &str = "ADMIN";

/// Profundidad máxima que se recorre, para cortar ciclos si hubiera datos corruptos.
const PROFUNDIDAD_MAXIMA: usize = 64;

/// Nivel de privilegio sobre una rama, de menos a más.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Nivel {
    /// No ve que la rama existe.
    Oculto,
    /// Ve y descarga.
    Leer,
    /// Además sube, modifica y da de baja documentos y crea subcarpetas.
    Escribir,
    /// Además renombra, mueve y elimina carpetas y concede privilegios en la rama.
    Gestionar,
}

impl Nivel {
    pub fn como_texto(self) -> &'static str {
        match self {
            Nivel::Oculto => "oculto",
            Nivel::Leer => "leer",
            Nivel::Escribir => "escribir",
            Nivel::Gestionar => "gestionar",
        }
    }

    /// Código que se devuelve en un 403 cuando falta este nivel en la carpeta.
    pub fn como_permiso(self) -> &'static str {
        match self {
            Nivel::Oculto | Nivel::Leer => "docs.carpeta_leer",
            Nivel::Escribir => "docs.carpeta_escribir",
            Nivel::Gestionar => "docs.carpeta_gestionar",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        match t.trim().to_ascii_lowercase().as_str() {
            "oculto" => Some(Nivel::Oculto),
            "leer" => Some(Nivel::Leer),
            "escribir" => Some(Nivel::Escribir),
            "gestionar" => Some(Nivel::Gestionar),
            _ => None,
        }
    }
}

/// A quién se da un privilegio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destinatario {
    /// Un usuario concreto.
    Usuario(u64),
    /// Quien tenga ese rol; si se indica un departamento, solo con el rol en ese departamento.
    Rol {
        rol: String,
        departamento: Option<String>,
    },
}

/// Una asignación de privilegio sobre una carpeta.
#[derive(Debug, Clone)]
pub struct Asignacion {
    pub carpeta_id: u64,
    pub destinatario: Destinatario,
    pub nivel: Nivel,
}

/// Indica si el actor es administrador o superadministrador (lo ve y gestiona todo).
pub fn es_administracion(actor: &Sujeto) -> bool {
    actor.activo
        && (actor.es_superadministrador() || actor.roles.iter().any(|r| r.rol == ROL_ADMIN))
}

/// Árbol de carpetas con sus asignaciones, para responder por los privilegios de un actor.
#[derive(Debug, Clone, Default)]
pub struct Arbol {
    /// Carpeta → carpeta que la contiene.
    padres: HashMap<u64, Option<u64>>,
    /// Carpeta → asignaciones hechas en ella.
    asignaciones: HashMap<u64, Vec<Asignacion>>,
}

impl Arbol {
    /// Construye el árbol a partir de las carpetas (`(id, padre)`) y de las asignaciones.
    pub fn new(
        carpetas: impl IntoIterator<Item = (u64, Option<u64>)>,
        asignaciones: impl IntoIterator<Item = Asignacion>,
    ) -> Self {
        let mut por_carpeta: HashMap<u64, Vec<Asignacion>> = HashMap::new();
        for a in asignaciones {
            por_carpeta.entry(a.carpeta_id).or_default().push(a);
        }
        Self {
            padres: carpetas.into_iter().collect(),
            asignaciones: por_carpeta,
        }
    }

    /// Nivel que la asignación de esta carpeta da al actor, si alguna le toca.
    fn nivel_propio(&self, actor: &Sujeto, carpeta: u64) -> Option<Nivel> {
        let lista = self.asignaciones.get(&carpeta)?;
        let personal = lista.iter().find_map(|a| match a.destinatario {
            Destinatario::Usuario(id) if id == actor.usuario_id => Some(a.nivel),
            _ => None,
        });
        if personal.is_some() {
            return personal;
        }
        lista
            .iter()
            .filter(|a| match &a.destinatario {
                Destinatario::Rol { rol, departamento } => actor.roles.iter().any(|r| {
                    r.rol == *rol
                        && departamento
                            .as_deref()
                            .is_none_or(|d| r.departamento.as_deref() == Some(d))
                }),
                Destinatario::Usuario(_) => false,
            })
            .map(|a| a.nivel)
            .max()
    }

    /// Nivel efectivo del actor en la carpeta: el de la asignación más cercana que le toca,
    /// subiendo hacia la raíz. Sin ninguna, [`Nivel::Oculto`]. Una carpeta que no existe
    /// también queda oculta.
    pub fn nivel(&self, actor: &Sujeto, carpeta: u64) -> Nivel {
        if !actor.activo {
            return Nivel::Oculto;
        }
        if es_administracion(actor) {
            return Nivel::Gestionar;
        }
        let mut actual = Some(carpeta);
        let mut pasos = 0;
        while let Some(id) = actual {
            if let Some(n) = self.nivel_propio(actor, id) {
                return n;
            }
            pasos += 1;
            if pasos > PROFUNDIDAD_MAXIMA {
                break;
            }
            actual = self.padres.get(&id).copied().flatten();
        }
        Nivel::Oculto
    }

    /// Carpetas que el actor puede ver (nivel leer o más). `None`: todas.
    pub fn visibles(&self, actor: &Sujeto) -> Option<HashSet<u64>> {
        if es_administracion(actor) && actor.activo {
            return None;
        }
        Some(
            self.padres
                .keys()
                .copied()
                .filter(|id| self.nivel(actor, *id) >= Nivel::Leer)
                .collect(),
        )
    }

    /// Carpetas visibles cuya carpeta padre no lo es: el «primer nivel» que ve el actor. Para
    /// la administración, las carpetas raíz.
    pub fn cimas(&self, actor: &Sujeto) -> Vec<u64> {
        let visibles = self.visibles(actor);
        let ve = |id: u64| visibles.as_ref().is_none_or(|v| v.contains(&id));
        let mut cimas: Vec<u64> = self
            .padres
            .iter()
            .filter(|(id, padre)| ve(**id) && padre.is_none_or(|p| !ve(p)))
            .map(|(id, _)| *id)
            .collect();
        cimas.sort_unstable();
        cimas
    }

    /// Carpetas de arriba, de la que la contiene hasta la raíz.
    pub fn ascendientes(&self, carpeta: u64) -> Vec<u64> {
        let mut lista = Vec::new();
        let mut actual = self.padres.get(&carpeta).copied().flatten();
        while let Some(id) = actual {
            if lista.len() >= PROFUNDIDAD_MAXIMA {
                break;
            }
            lista.push(id);
            actual = self.padres.get(&id).copied().flatten();
        }
        lista
    }

    /// Asignaciones hechas en la carpeta.
    pub fn asignaciones_de(&self, carpeta: u64) -> &[Asignacion] {
        self.asignaciones
            .get(&carpeta)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use ident::permisos::RolAsignado;

    fn sujeto(id: u64, roles: &[(&str, Option<&str>)]) -> Sujeto {
        Sujeto {
            usuario_id: id,
            activo: true,
            roles: roles.iter().map(|(r, d)| RolAsignado::new(r, *d)).collect(),
        }
    }

    fn rol(carpeta: u64, rol: &str, depto: Option<&str>, nivel: Nivel) -> Asignacion {
        Asignacion {
            carpeta_id: carpeta,
            destinatario: Destinatario::Rol {
                rol: rol.into(),
                departamento: depto.map(str::to_string),
            },
            nivel,
        }
    }

    fn usuario(carpeta: u64, id: u64, nivel: Nivel) -> Asignacion {
        Asignacion {
            carpeta_id: carpeta,
            destinatario: Destinatario::Usuario(id),
            nivel,
        }
    }

    /// 1 Marketplace ─ 2 Clientes ─ 3 Facturas
    ///               └ 4 Contratos
    /// 5 Logística
    fn arbol(asignaciones: Vec<Asignacion>) -> Arbol {
        Arbol::new(
            [
                (1, None),
                (2, Some(1)),
                (3, Some(2)),
                (4, Some(1)),
                (5, None),
            ],
            asignaciones,
        )
    }

    #[test]
    fn sin_asignacion_no_se_ve_nada() {
        let a = arbol(vec![]);
        let u = sujeto(10, &[("VENTAS", Some("VENT"))]);
        assert_eq!(a.nivel(&u, 1), Nivel::Oculto);
        assert_eq!(a.visibles(&u), Some(HashSet::new()));
        assert!(a.cimas(&u).is_empty());
    }

    #[test]
    fn el_ejemplo_del_cliente_tres_usuarios() {
        // Usuario 1 gestiona, usuario 2 solo lee y el 3 ni ve la rama.
        let a = arbol(vec![
            usuario(1, 1, Nivel::Gestionar),
            usuario(1, 2, Nivel::Leer),
            rol(1, "VENTAS", None, Nivel::Escribir),
            usuario(1, 3, Nivel::Oculto),
        ]);
        let u1 = sujeto(1, &[("VENTAS", Some("VENT"))]);
        let u2 = sujeto(2, &[("VENTAS", Some("VENT"))]);
        let u3 = sujeto(3, &[("VENTAS", Some("VENT"))]);
        assert_eq!(a.nivel(&u1, 3), Nivel::Gestionar);
        // La asignación personal pesa más que la de su rol.
        assert_eq!(a.nivel(&u2, 3), Nivel::Leer);
        assert_eq!(a.nivel(&u3, 3), Nivel::Oculto);
        assert_eq!(a.cimas(&u1), vec![1]);
        assert!(a.cimas(&u3).is_empty());
    }

    #[test]
    fn manda_la_asignacion_mas_cercana() {
        let a = arbol(vec![
            rol(1, "VENTAS", None, Nivel::Escribir),
            rol(2, "VENTAS", None, Nivel::Oculto),
            rol(3, "VENTAS", None, Nivel::Leer),
        ]);
        let u = sujeto(7, &[("VENTAS", Some("VENT"))]);
        assert_eq!(a.nivel(&u, 1), Nivel::Escribir);
        assert_eq!(a.nivel(&u, 4), Nivel::Escribir);
        assert_eq!(a.nivel(&u, 2), Nivel::Oculto);
        assert_eq!(a.nivel(&u, 3), Nivel::Leer);
        assert_eq!(a.ascendientes(3), vec![2, 1]);
        assert!(a.ascendientes(1).is_empty());
        // La carpeta 3 se ve aunque su padre esté oculto: es una cima.
        let mut cimas = a.cimas(&u);
        cimas.sort_unstable();
        assert_eq!(cimas, vec![1, 3]);
    }

    #[test]
    fn p16_el_privilegio_se_hereda_de_la_carpeta_y_respeta_el_departamento_del_rol() {
        // T-DOCS-A04
        let a = arbol(vec![
            rol(1, "VENTAS", None, Nivel::Leer),
            rol(1, "JEFE_DEPTO", Some("VENT"), Nivel::Gestionar),
        ]);
        let jefe_ventas = sujeto(8, &[("VENTAS", Some("VENT")), ("JEFE_DEPTO", Some("VENT"))]);
        let jefe_compras = sujeto(9, &[("JEFE_DEPTO", Some("COMP"))]);
        assert_eq!(a.nivel(&jefe_ventas, 2), Nivel::Gestionar);
        assert_eq!(a.nivel(&jefe_ventas, 3), Nivel::Gestionar);
        assert_eq!(a.nivel(&jefe_ventas, 5), Nivel::Oculto);
        // El jefe de otro departamento no ve la rama: ya no hay acceso transversal (§8.1).
        assert_eq!(a.nivel(&jefe_compras, 2), Nivel::Oculto);
    }

    #[test]
    fn administracion_lo_ve_todo_y_una_cuenta_inactiva_nada() {
        let a = arbol(vec![]);
        let admin = sujeto(1, &[("ADMIN", Some("ADM"))]);
        let root = sujeto(2, &[("SUPERADMIN", None)]);
        assert_eq!(a.nivel(&admin, 5), Nivel::Gestionar);
        assert_eq!(a.nivel(&root, 3), Nivel::Gestionar);
        assert_eq!(a.visibles(&admin), None);
        assert_eq!(a.cimas(&admin), vec![1, 5]);
        let mut inactivo = sujeto(3, &[("SUPERADMIN", None)]);
        inactivo.activo = false;
        assert_eq!(a.nivel(&inactivo, 1), Nivel::Oculto);
    }

    #[test]
    fn niveles_como_texto() {
        for n in [
            Nivel::Oculto,
            Nivel::Leer,
            Nivel::Escribir,
            Nivel::Gestionar,
        ] {
            assert_eq!(Nivel::desde_texto(n.como_texto()), Some(n));
        }
        assert_eq!(Nivel::desde_texto(" Leer "), Some(Nivel::Leer));
        assert_eq!(Nivel::desde_texto("todo"), None);
        assert!(Nivel::Leer < Nivel::Escribir);
    }
}
