//! Orden de los listados (ADR-0010, RNF-01, RF-114).

use std::cmp::Ordering;

use crate::{ErrorNucleo, Resultado};

/// Nombre que acepta la API y su expresión SQL, fijada por el listado.
#[derive(Debug)]
pub struct CampoOrden {
    pub nombre: &'static str,
    pub columna: &'static str,
}

/// Campos y direcciones ya validados contra la lista blanca.
#[derive(Debug, Clone, Default)]
pub struct Orden {
    campos: Vec<(&'static CampoOrden, bool)>,
}

impl Orden {
    pub fn analizar(texto: Option<&str>, permitidos: &'static [CampoOrden]) -> Resultado<Self> {
        let Some(texto) = texto.map(str::trim).filter(|texto| !texto.is_empty()) else {
            return Ok(Self::default());
        };
        let error = |tramo: &str| {
            let admitidos = permitidos
                .iter()
                .map(|campo| campo.nombre)
                .collect::<Vec<_>>()
                .join(", ");
            ErrorNucleo::validacion(
                "orden",
                format!("No se puede ordenar por «{tramo}». Campos admitidos: {admitidos}."),
            )
        };
        let mut orden = Self::default();
        for tramo in texto.split(',').map(str::trim) {
            let (nombre, descendente) = match tramo.strip_prefix('-') {
                Some(nombre) => (nombre.trim(), true),
                None => (tramo, false),
            };
            let campo = permitidos
                .iter()
                .find(|campo| !nombre.is_empty() && campo.nombre == nombre)
                .ok_or_else(|| error(tramo))?;
            if orden.campos.len() == 5 || orden.campos().any(|(previo, _)| previo == nombre) {
                return Err(error(tramo));
            }
            orden.campos.push((campo, descendente));
        }
        Ok(orden)
    }

    /// Expresiones de la lista blanca seguidas del orden habitual como desempate.
    pub fn sql(&self, por_defecto: &str) -> String {
        let mut sql = String::new();
        for (campo, descendente) in &self.campos {
            sql.push_str(campo.columna);
            sql.push_str(if *descendente { " DESC, " } else { " ASC, " });
        }
        sql.push_str(por_defecto);
        sql
    }

    pub fn campos(&self) -> impl Iterator<Item = (&'static str, bool)> + '_ {
        self.campos
            .iter()
            .map(|(campo, descendente)| (campo.nombre, *descendente))
    }

    /// Ordenación estable sobre filas que ya están en el orden habitual del listado.
    pub fn ordenar<T>(&self, filas: &mut [T], comparar: impl Fn(&str, &T, &T) -> Ordering) {
        if self.campos.is_empty() {
            return;
        }
        filas.sort_by(|a, b| {
            for (campo, descendente) in self.campos() {
                let resultado = comparar(campo, a, b);
                if resultado != Ordering::Equal {
                    return if descendente {
                        resultado.reverse()
                    } else {
                        resultado
                    };
                }
            }
            Ordering::Equal
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CAMPOS: &[CampoOrden] = &[
        CampoOrden {
            nombre: "codigo",
            columna: "a.codigo",
        },
        CampoOrden {
            nombre: "nombre",
            columna: "a.nombre",
        },
        CampoOrden {
            nombre: "precio",
            columna: "a.precio_cent",
        },
        CampoOrden {
            nombre: "estado",
            columna: "a.estado",
        },
        CampoOrden {
            nombre: "fecha",
            columna: "a.fecha",
        },
        CampoOrden {
            nombre: "tipo",
            columna: "a.tipo",
        },
    ];

    #[test]
    fn vacio_usa_el_orden_habitual() {
        for texto in [None, Some(""), Some(" \t ")] {
            let orden = Orden::analizar(texto, CAMPOS).expect("orden vacío válido");
            assert_eq!(orden.sql("a.id"), "a.id");
            assert_eq!(orden.campos().count(), 0);
        }
    }

    #[test]
    fn uno_o_varios_campos_con_desempate() {
        let orden = Orden::analizar(Some("precio"), CAMPOS).expect("campo permitido");
        assert_eq!(orden.sql("a.id"), "a.precio_cent ASC, a.id");
        let orden = Orden::analizar(Some(" codigo, -nombre , precio "), CAMPOS)
            .expect("campos permitidos con espacios");
        assert_eq!(
            orden.sql("a.id"),
            "a.codigo ASC, a.nombre DESC, a.precio_cent ASC, a.id"
        );
        assert_eq!(
            orden.campos().collect::<Vec<_>>(),
            [("codigo", false), ("nombre", true), ("precio", false)]
        );
        assert!(Orden::analizar(Some("codigo,nombre,precio,estado,fecha"), CAMPOS).is_ok());
    }

    #[test]
    fn conserva_el_orden_previo_de_las_filas_empatadas() {
        let orden = Orden::analizar(Some("-precio,nombre"), CAMPOS).expect("orden válido");
        let mut filas = [(1, 10, "a"), (2, 20, "b"), (3, 10, "a"), (4, 20, "a")];
        orden.ordenar(&mut filas, |campo, a, b| match campo {
            "precio" => a.1.cmp(&b.1),
            "nombre" => a.2.cmp(b.2),
            _ => unreachable!("campo de orden validado"),
        });
        assert_eq!(filas.map(|fila| fila.0), [4, 2, 1, 3]);
    }

    #[test]
    fn rechaza_desconocidos_repetidos_vacios_y_mas_de_cinco() {
        for texto in [
            "desconocido",
            "nombre,-nombre",
            "codigo,,nombre",
            "-",
            "codigo,nombre,precio,estado,fecha,tipo",
        ] {
            let error = Orden::analizar(Some(texto), CAMPOS).expect_err("orden inválido");
            let ErrorNucleo::Validacion { campo, mensaje } = error else {
                panic!("Se esperaba un error de validación");
            };
            assert_eq!(campo, "orden");
            assert!(
                mensaje.contains("Campos admitidos: codigo, nombre, precio, estado, fecha, tipo")
            );
        }
    }
}
