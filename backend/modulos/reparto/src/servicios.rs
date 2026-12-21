//! Servicios por punto de entrega: cada vez que un camión pasa por un punto para entregar o
//! recoger (hoja del cliente, 21 dic 2026; ADR-0027). La clave es (punto, código) y cada punto
//! lleva su propia numeración: el servicio 1 existe en el punto A y en el B sin chocar. El
//! contador de servicios del punto lo mantiene la base de datos.
//!
//! Se ven con `reparto.rutas_ver`, se dan de alta con `reparto.rutas_crear`, se modifican con
//! `reparto.rutas_modificar` y se borran con `reparto.rutas_eliminar`. El punto y el código no
//! cambian (son la clave); para corregirlos se borra y se da de alta otro.

use chrono::{NaiveDate, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::permiso;
use crate::repositorio::{self as repo, DatosServicio, FilaServicio, FiltroServicios};
use crate::servicio::{Contexto, ServicioReparto, denegar};

pub const ENTIDAD_SERVICIO: &str = "servicio";

/// Tamaño de página máximo del listado.
pub const TAM_MAXIMO: u32 = 200;

const TIPOS: [&str; 3] = ["entrega", "recogida", "entrega_y_recogida"];

/// Servicio tal como se muestra.
#[derive(Debug, Clone)]
pub struct Servicio {
    pub punto_id: u64,
    pub punto_codigo: String,
    pub punto_nombre: String,
    pub codigo: u32,
    pub fecha: NaiveDate,
    /// `entrega`, `recogida` o `entrega_y_recogida`.
    pub tipo: String,
    pub vehiculo_id: u64,
    pub matricula: String,
    /// `furgoneta` o `monovolumen`.
    pub tipo_vehiculo: String,
    pub ruta_fija_id: Option<u64>,
    pub ruta_fija_codigo: Option<String>,
    /// Ruta del día (ADR-0023) en la que se hizo, si la hay.
    pub ruta_id: Option<u64>,
    pub ruta_codigo: Option<String>,
    pub observaciones: Option<String>,
}

/// Datos de un servicio tal como llegan. En el alta, `punto_id` y `vehiculo_id` son
/// obligatorios; sin `codigo` se le da el siguiente del punto y sin fecha, hoy. En una
/// modificación, lo que va a `None` no se toca; `Some(None)` quita la ruta.
#[derive(Debug, Clone, Default)]
pub struct DatosServicioEntrada<'a> {
    pub punto_id: Option<u64>,
    pub codigo: Option<u32>,
    pub fecha: Option<NaiveDate>,
    pub tipo: Option<&'a str>,
    pub vehiculo_id: Option<u64>,
    pub ruta_fija_id: Option<Option<u64>>,
    pub ruta_id: Option<Option<u64>>,
    pub observaciones: Option<&'a str>,
}

/// Filtros y página del listado.
#[derive(Debug, Clone)]
pub struct FiltroListadoServicios<'a> {
    /// Campos de orden (ADR-0010): `fecha`, `punto`, `codigo`, `tipo` o `vehiculo`, con `-` delante
    /// para el orden inverso.
    pub orden: Option<&'a str>,
    pub punto_id: Option<u64>,
    pub vehiculo_id: Option<u64>,
    pub ruta_fija_id: Option<u64>,
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListadoServicios<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            punto_id: None,
            vehiculo_id: None,
            ruta_fija_id: None,
            desde: None,
            hasta: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Página del listado.
#[derive(Debug, Clone)]
pub struct PaginaServicios {
    pub datos: Vec<Servicio>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("servicio".into())
}

fn tipo(valor: &str) -> Resultado<&'static str> {
    let v = valor.trim().to_lowercase();
    TIPOS.into_iter().find(|t| *t == v).ok_or_else(|| {
        ErrorNucleo::validacion(
            "tipo",
            "debe ser «entrega», «recogida» o «entrega_y_recogida»",
        )
    })
}

fn observaciones(valor: Option<&str>) -> Resultado<Option<String>> {
    match valor.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.chars().count() > 255 => Err(ErrorNucleo::validacion(
            "observaciones",
            "admite hasta 255 caracteres",
        )),
        Some(t) => Ok(Some(t.to_string())),
    }
}

async fn servicio(conexion: &mut MySqlConnection, f: FilaServicio) -> Resultado<Servicio> {
    let (punto_codigo, punto_nombre) =
        match puntos::interfaz::punto_por_id(conexion, f.punto_id).await? {
            Some(p) => (p.codigo, p.nombre_comercio),
            None => (String::new(), String::new()),
        };
    let (matricula, tipo_vehiculo) =
        match flota::interfaz::vehiculo(conexion, f.vehiculo_id).await? {
            Some(v) => (v.matricula, v.tipo),
            None => (String::new(), String::new()),
        };
    let ruta_fija_codigo = match f.ruta_fija_id {
        Some(r) => flota::interfaz::ruta_fija(conexion, r)
            .await?
            .map(|r| r.codigo),
        None => None,
    };
    Ok(Servicio {
        punto_id: f.punto_id,
        punto_codigo,
        punto_nombre,
        codigo: f.codigo,
        fecha: f.fecha,
        tipo: f.tipo,
        vehiculo_id: f.vehiculo_id,
        matricula,
        tipo_vehiculo,
        ruta_fija_id: f.ruta_fija_id,
        ruta_fija_codigo,
        ruta_id: f.ruta_id,
        ruta_codigo: f.ruta_codigo,
        observaciones: f.observaciones,
    })
}

/// El punto existe; en un alta, además, tiene que estar de alta y activo.
async fn comprobar_punto(
    conexion: &mut MySqlConnection,
    punto_id: u64,
) -> Resultado<puntos::interfaz::PuntoDeEntrega> {
    let p = puntos::interfaz::punto_por_id(conexion, punto_id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("punto_id", "no existe ese punto de entrega"))?;
    if !p.admite_envios {
        return Err(ErrorNucleo::validacion(
            "punto_id",
            format!("el punto {} no está de alta o está desactivado", p.codigo),
        ));
    }
    Ok(p)
}

/// El vehículo existe y está de alta. Devuelve su ruta fija.
async fn comprobar_vehiculo(
    conexion: &mut MySqlConnection,
    vehiculo_id: u64,
) -> Resultado<flota::interfaz::VehiculoBreve> {
    let v = flota::interfaz::vehiculo(conexion, vehiculo_id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("vehiculo_id", "no existe ese vehículo"))?;
    if v.estado != "alta" {
        return Err(ErrorNucleo::validacion(
            "vehiculo_id",
            format!("el vehículo {} está de baja", v.matricula),
        ));
    }
    Ok(v)
}

/// La ruta fija existe, está de alta y pasa por el punto.
async fn comprobar_ruta_fija(
    conexion: &mut MySqlConnection,
    ruta_fija_id: u64,
    punto: &puntos::interfaz::PuntoDeEntrega,
) -> Resultado<()> {
    let r = flota::interfaz::ruta_fija(conexion, ruta_fija_id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("ruta_fija_id", "no existe esa ruta fija"))?;
    if r.estado != "alta" {
        return Err(ErrorNucleo::validacion(
            "ruta_fija_id",
            format!("la ruta {} está de baja", r.codigo),
        ));
    }
    if !r.puntos.contains(&punto.id) {
        return Err(ErrorNucleo::validacion(
            "ruta_fija_id",
            format!("la ruta {} no pasa por el punto {}", r.codigo, punto.codigo),
        ));
    }
    Ok(())
}

/// La ruta del día existe y la hace ese vehículo.
async fn comprobar_ruta(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    vehiculo_id: u64,
) -> Resultado<()> {
    let r = repo::ruta_por_id(conexion, ruta_id, false)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("ruta_id", "no existe esa ruta del día"))?;
    if r.vehiculo_id != vehiculo_id {
        return Err(ErrorNucleo::validacion(
            "ruta_id",
            "esa ruta del día la hace otro vehículo",
        ));
    }
    Ok(())
}

/// Al iniciar una ruta del día, deja un servicio de entrega en cada punto de entrega al que
/// lleva paquetes (uno por punto y ruta, con el siguiente número del punto). Así el contador de
/// servicios del punto refleja las pasadas reales sin que nadie las apunte a mano. La ruta fija
/// es la del vehículo si pasa por el punto.
pub(crate) async fn registrar_servicios_de_ruta(
    conexion: &mut MySqlConnection,
    ruta: &repo::FilaRuta,
    puntos: &[u64],
    usuario_id: Option<u64>,
) -> Resultado<()> {
    if puntos.is_empty() {
        return Ok(());
    }
    let ruta_fija = match flota::interfaz::vehiculo(conexion, ruta.vehiculo_id).await? {
        Some(v) => match v.ruta_fija_id {
            Some(r) => flota::interfaz::ruta_fija(conexion, r)
                .await?
                .filter(|f| f.estado == "alta"),
            None => None,
        },
        None => None,
    };
    for punto in puntos {
        if repo::ruta_tiene_servicio_en(conexion, ruta.id, *punto).await? {
            continue;
        }
        let codigo = repo::siguiente_codigo_servicio(conexion, *punto).await?;
        repo::crear_servicio(
            conexion,
            *punto,
            codigo,
            &DatosServicio {
                fecha: ruta.fecha,
                tipo: "entrega",
                vehiculo_id: ruta.vehiculo_id,
                ruta_fija_id: ruta_fija
                    .as_ref()
                    .filter(|f| f.puntos.contains(punto))
                    .map(|f| f.id),
                ruta_id: Some(ruta.id),
                observaciones: None,
            },
            usuario_id,
        )
        .await?;
    }
    Ok(())
}

fn para_auditoria(punto_id: u64, codigo: u32, d: &DatosServicio<'_>) -> Value {
    json!({
        "punto_id": punto_id,
        "codigo": codigo,
        "fecha": d.fecha.to_string(),
        "tipo": d.tipo,
        "vehiculo_id": d.vehiculo_id,
        "ruta_fija_id": d.ruta_fija_id,
        "ruta_id": d.ruta_id,
        "observaciones": d.observaciones,
    })
}

impl ServicioReparto {
    /// Servicios, del más reciente al más antiguo (permiso `reparto.rutas_ver`).
    pub async fn listar_servicios(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListadoServicios<'_>,
    ) -> Resultado<PaginaServicios> {
        if filtro.pagina == 0 {
            return Err(ErrorNucleo::validacion("pagina", "empieza en 1"));
        }
        if filtro.tam == 0 || filtro.tam > TAM_MAXIMO {
            return Err(ErrorNucleo::validacion(
                "tam",
                format!("debe estar entre 1 y {TAM_MAXIMO}"),
            ));
        }
        if let (Some(d), Some(h)) = (filtro.desde, filtro.hasta)
            && d > h
        {
            return Err(ErrorNucleo::validacion(
                "desde",
                "no puede ser posterior a «hasta»",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::RUTAS_VER)? {
            return Ok(PaginaServicios {
                datos: Vec::new(),
                pagina: filtro.pagina,
                tam: filtro.tam,
                total: 0,
            });
        }
        let (filas, total) = repo::listar_servicios(
            &mut conexion,
            &FiltroServicios {
                orden: nucleo::orden::Orden::analizar(filtro.orden, repo::ORDEN_SERVICIOS)?,
                punto_id: filtro.punto_id,
                vehiculo_id: filtro.vehiculo_id,
                ruta_fija_id: filtro.ruta_fija_id,
                desde: filtro.desde,
                hasta: filtro.hasta,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let mut datos = Vec::with_capacity(filas.len());
        for f in filas {
            datos.push(servicio(&mut conexion, f).await?);
        }
        Ok(PaginaServicios {
            datos,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Un servicio por su clave (permiso `reparto.rutas_ver`).
    pub async fn consultar_servicio(
        &self,
        actor: &Sujeto,
        punto_id: u64,
        codigo: u32,
    ) -> Resultado<Servicio> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::RUTAS_VER) {
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::RUTAS_VER.into(),
            });
        }
        let fila = repo::servicio_por_clave(&mut conexion, punto_id, codigo, false)
            .await?
            .ok_or_else(no_encontrado)?;
        servicio(&mut conexion, fila).await
    }

    /// Da de alta un servicio (permiso `reparto.rutas_crear`). Sin código, se le da el
    /// siguiente del punto. Sin ruta fija, se toma la del vehículo si pasa por el punto.
    pub async fn crear_servicio(
        &self,
        actor: &Sujeto,
        datos: &DatosServicioEntrada<'_>,
    ) -> Resultado<Servicio> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RUTAS_CREAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_SERVICIO,
                None,
                json!({ "punto_id": datos.punto_id, "codigo": datos.codigo }),
                permiso::RUTAS_CREAR,
            )
            .await);
        }
        let punto_id = datos
            .punto_id
            .ok_or_else(|| ErrorNucleo::validacion("punto_id", "es obligatorio"))?;
        let vehiculo_id = datos
            .vehiculo_id
            .ok_or_else(|| ErrorNucleo::validacion("vehiculo_id", "es obligatorio"))?;
        let punto = comprobar_punto(&mut tx, punto_id).await?;
        let vehiculo = comprobar_vehiculo(&mut tx, vehiculo_id).await?;
        let tipo = tipo(datos.tipo.unwrap_or("entrega_y_recogida"))?;
        let observaciones = observaciones(datos.observaciones)?;
        let ruta_fija_id = match datos.ruta_fija_id {
            Some(Some(r)) => {
                comprobar_ruta_fija(&mut tx, r, &punto).await?;
                Some(r)
            }
            Some(None) => None,
            // La del vehículo, si pasa por el punto.
            None => match vehiculo.ruta_fija_id {
                Some(r) => flota::interfaz::ruta_fija(&mut tx, r)
                    .await?
                    .filter(|f| f.estado == "alta" && f.puntos.contains(&punto_id))
                    .map(|f| f.id),
                None => None,
            },
        };
        let ruta_id = datos.ruta_id.flatten();
        if let Some(r) = ruta_id {
            comprobar_ruta(&mut tx, r, vehiculo_id).await?;
        }
        let siguiente = repo::siguiente_codigo_servicio(&mut tx, punto_id).await?;
        let codigo = match datos.codigo {
            Some(0) => {
                return Err(ErrorNucleo::validacion(
                    "codigo",
                    "empieza en 1 (o no lo envíes y se da el siguiente)",
                ));
            }
            Some(c) => {
                if repo::servicio_por_clave(&mut tx, punto_id, c, false)
                    .await?
                    .is_some()
                {
                    return Err(ErrorNucleo::Conflicto(format!(
                        "ya existe el servicio {c} en el punto {}: el siguiente libre es el {siguiente}",
                        punto.codigo
                    )));
                }
                c
            }
            None => siguiente,
        };
        let guardar = DatosServicio {
            fecha: datos.fecha.unwrap_or_else(|| Utc::now().date_naive()),
            tipo,
            vehiculo_id,
            ruta_fija_id,
            ruta_id,
            observaciones: observaciones.as_deref(),
        };
        repo::crear_servicio(&mut tx, punto_id, codigo, &guardar, Some(actor.usuario_id)).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Alta,
                ENTIDAD_SERVICIO,
                punto_id,
            )
            .con_despues(para_auditoria(punto_id, codigo, &guardar)),
        )
        .await?;
        let fila = repo::servicio_por_clave(&mut tx, punto_id, codigo, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let resultado = servicio(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(resultado)
    }

    /// Modifica un servicio (permiso `reparto.rutas_modificar`). El punto y el código no cambian.
    pub async fn modificar_servicio(
        &self,
        actor: &Sujeto,
        punto_id: u64,
        codigo: u32,
        cambios: &DatosServicioEntrada<'_>,
    ) -> Resultado<Servicio> {
        if cambios.fecha.is_none()
            && cambios.tipo.is_none()
            && cambios.vehiculo_id.is_none()
            && cambios.ruta_fija_id.is_none()
            && cambios.ruta_id.is_none()
            && cambios.observaciones.is_none()
            && cambios.punto_id.is_none()
            && cambios.codigo.is_none()
        {
            return Err(ErrorNucleo::validacion(
                "cambios",
                "no hay nada que cambiar",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RUTAS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_SERVICIO,
                Some(punto_id),
                json!({ "punto_id": punto_id, "codigo": codigo }),
                permiso::RUTAS_MODIFICAR,
            )
            .await);
        }
        let fila = repo::servicio_por_clave(&mut tx, punto_id, codigo, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if cambios.punto_id.is_some_and(|p| p != punto_id)
            || cambios.codigo.is_some_and(|c| c != codigo)
        {
            return Err(ErrorNucleo::validacion(
                "codigo",
                "el punto y el número del servicio no cambian: bórralo y da de alta otro",
            ));
        }
        let punto = puntos::interfaz::punto_por_id(&mut tx, punto_id)
            .await?
            .ok_or_else(no_encontrado)?;
        let vehiculo_id = match cambios.vehiculo_id {
            Some(v) if v != fila.vehiculo_id => {
                comprobar_vehiculo(&mut tx, v).await?;
                v
            }
            _ => fila.vehiculo_id,
        };
        let tipo = match cambios.tipo {
            Some(t) => tipo(t)?,
            None => TIPOS
                .into_iter()
                .find(|t| *t == fila.tipo)
                .unwrap_or("entrega_y_recogida"),
        };
        let observaciones = match cambios.observaciones {
            Some(o) => observaciones(Some(o))?,
            None => fila.observaciones.clone(),
        };
        let ruta_fija_id = match cambios.ruta_fija_id {
            Some(Some(r)) => {
                comprobar_ruta_fija(&mut tx, r, &punto).await?;
                Some(r)
            }
            Some(None) => None,
            None => fila.ruta_fija_id,
        };
        let ruta_id = match cambios.ruta_id {
            Some(r) => r,
            None => fila.ruta_id,
        };
        if let Some(r) = ruta_id
            && (cambios.ruta_id.is_some() || vehiculo_id != fila.vehiculo_id)
        {
            comprobar_ruta(&mut tx, r, vehiculo_id).await?;
        }
        let guardar = DatosServicio {
            fecha: cambios.fecha.unwrap_or(fila.fecha),
            tipo,
            vehiculo_id,
            ruta_fija_id,
            ruta_id,
            observaciones: observaciones.as_deref(),
        };
        let antes = para_auditoria(
            punto_id,
            codigo,
            &DatosServicio {
                fecha: fila.fecha,
                tipo: &fila.tipo,
                vehiculo_id: fila.vehiculo_id,
                ruta_fija_id: fila.ruta_fija_id,
                ruta_id: fila.ruta_id,
                observaciones: fila.observaciones.as_deref(),
            },
        );
        repo::modificar_servicio(&mut tx, punto_id, codigo, &guardar, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Modificacion,
                ENTIDAD_SERVICIO,
                punto_id,
            )
            .con_antes(antes)
            .con_despues(para_auditoria(punto_id, codigo, &guardar)),
        )
        .await?;
        let fila = repo::servicio_por_clave(&mut tx, punto_id, codigo, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let resultado = servicio(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(resultado)
    }

    /// Borra un servicio (permiso `reparto.rutas_eliminar`). El contador del punto baja solo y
    /// el borrado queda en la auditoría con todos sus datos (RNF-08).
    pub async fn eliminar_servicio(
        &self,
        actor: &Sujeto,
        punto_id: u64,
        codigo: u32,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RUTAS_ELIMINAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD_SERVICIO,
                Some(punto_id),
                json!({ "punto_id": punto_id, "codigo": codigo }),
                permiso::RUTAS_ELIMINAR,
            )
            .await);
        }
        let fila = repo::servicio_por_clave(&mut tx, punto_id, codigo, true)
            .await?
            .ok_or_else(no_encontrado)?;
        repo::eliminar_servicio(&mut tx, punto_id, codigo).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Eliminacion,
                ENTIDAD_SERVICIO,
                punto_id,
            )
            .con_antes(para_auditoria(
                punto_id,
                codigo,
                &DatosServicio {
                    fecha: fila.fecha,
                    tipo: &fila.tipo,
                    vehiculo_id: fila.vehiculo_id,
                    ruta_fija_id: fila.ruta_fija_id,
                    ruta_id: fila.ruta_id,
                    observaciones: fila.observaciones.as_deref(),
                },
            )),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tipos_de_servicio() {
        assert_eq!(tipo(" Entrega ").expect("válido"), "entrega");
        assert_eq!(
            tipo("entrega_y_recogida").expect("válido"),
            "entrega_y_recogida"
        );
        assert!(tipo("reparto").is_err());
    }
}
