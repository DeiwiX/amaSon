//! Vehículos de la flota (RF-36; PI-24, PI-25, PI-26, PI-98).
//!
//! - Cada vehículo guarda lo que pide PI-26: estado (situación), matrícula, taller asignado y
//!   kilómetros; el conductor asignado sale de las asignaciones vigentes y la localización
//!   llegará con el módulo de reparto (simulada, RF-40, RF-48).
//! - La carga máxima es por defecto la del parámetro `flota.capacidad_kg_defecto` (PI-25:
//!   500 kg).
//! - La situación «en el taller» la ponen y la quitan los mantenimientos; «en ruta» la pondrá el
//!   módulo de reparto y, hasta entonces, se cambia a mano **[PROVISIONAL]**.
//! - La baja conserva el vehículo y admite reactivar (PI-98). Solo uno de baja y sin historial
//!   (mantenimientos ni asignaciones) se puede eliminar definitivamente (RNF-08).

use std::collections::HashMap;

use chrono::NaiveDate;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::dominio::{self, Estado, Situacion};
use crate::permiso;
use crate::repositorio::{self as repo, DatosVehiculo, FilaVehiculo, FiltroVehiculos};
use crate::servicio::{
    Contexto, Pagina, ServicioFlota, denegar, opcional, sin_permiso, validar_paginacion,
};

pub(crate) const ENTIDAD: &str = "flota_vehiculo";

/// Datos para dar de alta un vehículo.
#[derive(Debug, Clone, Default)]
pub struct NuevoVehiculo<'a> {
    pub matricula: &'a str,
    pub marca: Option<&'a str>,
    pub modelo: Option<&'a str>,
    /// Sin indicar, la del parámetro `flota.capacidad_kg_defecto` (PI-25).
    pub carga_max_kg: Option<f64>,
    pub volumen_max_m3: Option<f64>,
    pub caracteristicas: Vec<&'a str>,
    /// `furgoneta` (por defecto) o `monovolumen`.
    pub tipo: Option<&'a str>,
    /// Código de la base; por defecto `MLG`.
    pub base: Option<&'a str>,
    /// Ruta fija que cubre; tiene que salir de la misma base (hoja del cliente; ADR-0027).
    pub ruta_fija_id: Option<u64>,
    pub kilometros: Option<u32>,
    pub taller_id: Option<u64>,
    pub proxima_revision: Option<NaiveDate>,
    pub proxima_itv: Option<NaiveDate>,
}

/// Cambios en un vehículo. Lo que va a `None` no se toca; `Some(None)` borra el dato opcional y
/// un texto vacío borra la marca o el modelo.
#[derive(Debug, Clone, Default)]
pub struct CambiosVehiculo<'a> {
    pub matricula: Option<&'a str>,
    pub marca: Option<&'a str>,
    pub modelo: Option<&'a str>,
    pub carga_max_kg: Option<f64>,
    pub volumen_max_m3: Option<Option<f64>>,
    pub caracteristicas: Option<Vec<&'a str>>,
    pub tipo: Option<&'a str>,
    pub base: Option<&'a str>,
    /// `Some(None)` le quita la ruta fija.
    pub ruta_fija_id: Option<Option<u64>>,
    /// Solo «disponible» o «en ruta»: el taller lo gestionan los mantenimientos.
    pub situacion: Option<Situacion>,
    pub kilometros: Option<u32>,
    pub taller_id: Option<Option<u64>>,
    pub proxima_revision: Option<Option<NaiveDate>>,
    pub proxima_itv: Option<Option<NaiveDate>>,
}

impl CambiosVehiculo<'_> {
    fn vacios(&self) -> bool {
        self.matricula.is_none()
            && self.marca.is_none()
            && self.modelo.is_none()
            && self.carga_max_kg.is_none()
            && self.volumen_max_m3.is_none()
            && self.caracteristicas.is_none()
            && self.tipo.is_none()
            && self.base.is_none()
            && self.ruta_fija_id.is_none()
            && self.situacion.is_none()
            && self.kilometros.is_none()
            && self.taller_id.is_none()
            && self.proxima_revision.is_none()
            && self.proxima_itv.is_none()
    }
}

/// Filtros y página del listado.
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub estado: Option<Estado>,
    pub situacion: Option<Situacion>,
    /// Texto contenido en la matrícula, la marca o el modelo.
    pub buscar: Option<&'a str>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListado<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            estado: None,
            situacion: None,
            buscar: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Repartidor que lleva el vehículo, sin datos sensibles.
#[derive(Debug, Clone)]
pub struct Conductor {
    pub empleado_id: u64,
    pub codigo: String,
    pub nombre: String,
}

/// Vehículo tal como se muestra.
#[derive(Debug, Clone)]
pub struct Vehiculo {
    pub id: u64,
    pub matricula: String,
    pub marca: Option<String>,
    pub modelo: Option<String>,
    pub carga_max_kg: f64,
    pub volumen_max_m3: Option<f64>,
    pub caracteristicas: Vec<String>,
    /// `furgoneta` o `monovolumen`.
    pub tipo: String,
    /// Código de la base (`MLG`).
    pub base: String,
    /// Ruta fija que cubre, con su código.
    pub ruta_fija_id: Option<u64>,
    pub ruta_fija_codigo: Option<String>,
    /// `disponible`, `en_ruta` o `en_taller`.
    pub situacion: String,
    pub kilometros: u32,
    pub taller_id: Option<u64>,
    pub taller_nombre: Option<String>,
    pub proxima_revision: Option<NaiveDate>,
    pub proxima_itv: Option<NaiveDate>,
    /// Quien lo lleva ahora, si tiene una asignación vigente.
    pub conductor: Option<Conductor>,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
}

pub(crate) fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("vehículo".into())
}

/// Nombre y código de los empleados citados, por identificador (vía `rrhh::interfaz`).
pub(crate) async fn conductores(
    conexion: &mut MySqlConnection,
    ids: impl IntoIterator<Item = u64>,
) -> Resultado<HashMap<u64, Conductor>> {
    let mut mapa = HashMap::new();
    for id in ids {
        if mapa.contains_key(&id) {
            continue;
        }
        if let Some(e) = rrhh::interfaz::empleado(conexion, id).await? {
            mapa.insert(
                id,
                Conductor {
                    empleado_id: e.id,
                    codigo: e.codigo,
                    nombre: e.nombre_completo,
                },
            );
        }
    }
    Ok(mapa)
}

pub(crate) fn vehiculo(f: FilaVehiculo, conductores: &HashMap<u64, Conductor>) -> Vehiculo {
    Vehiculo {
        conductor: f.empleado_actual.and_then(|e| conductores.get(&e).cloned()),
        caracteristicas: dominio::lista_caracteristicas(f.caracteristicas.as_deref()),
        id: f.id,
        matricula: f.matricula,
        marca: f.marca,
        modelo: f.modelo,
        carga_max_kg: f.carga_max_kg,
        volumen_max_m3: f.volumen_max_m3,
        tipo: f.tipo,
        base: f.base,
        ruta_fija_id: f.ruta_fija_id,
        ruta_fija_codigo: f.ruta_fija_codigo,
        situacion: f.situacion,
        kilometros: f.kilometros,
        taller_id: f.taller_id,
        taller_nombre: f.taller_nombre,
        proxima_revision: f.proxima_revision,
        proxima_itv: f.proxima_itv,
        estado: f.estado,
        fecha_alta: f.fecha_alta,
        fecha_baja: f.fecha_baja,
        motivo_baja: f.motivo_baja,
    }
}

/// Comprueba que el taller existe y está de alta.
/// La base tiene que existir y estar de alta: el vehículo la apunta con una clave ajena
/// (hoja del cliente, 21 dic 2026; PI-24, PI-34).
pub(crate) async fn comprobar_base(conexion: &mut MySqlConnection, codigo: &str) -> Resultado<()> {
    match repo::estado_base(conexion, codigo).await? {
        Some(e) if e == Estado::Alta.como_texto() => Ok(()),
        Some(_) => Err(ErrorNucleo::validacion("base", "la base está de baja")),
        None => Err(ErrorNucleo::validacion("base", "no existe esa base")),
    }
}

/// La ruta fija tiene que existir, estar de alta y salir de la base del vehículo: un camión
/// cubre UNA ruta de SU base (hoja del cliente; ADR-0027).
pub(crate) async fn comprobar_ruta_fija(
    conexion: &mut MySqlConnection,
    id: u64,
    base: &str,
) -> Resultado<()> {
    let Some(ruta) = repo::ruta_fija_por_id(conexion, id).await? else {
        return Err(ErrorNucleo::validacion(
            "ruta_fija_id",
            "no existe esa ruta fija",
        ));
    };
    if ruta.estado != Estado::Alta.como_texto() {
        return Err(ErrorNucleo::validacion(
            "ruta_fija_id",
            format!("la ruta {} está de baja", ruta.codigo),
        ));
    }
    if ruta.base != base {
        return Err(ErrorNucleo::validacion(
            "ruta_fija_id",
            format!(
                "la ruta {} sale de la base {}, no de {base}",
                ruta.codigo, ruta.base
            ),
        ));
    }
    Ok(())
}

pub(crate) async fn comprobar_taller(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    match repo::taller_por_id(conexion, id, false).await? {
        Some(t) if t.estado == Estado::Alta.como_texto() => Ok(()),
        Some(_) => Err(ErrorNucleo::validacion(
            "taller_id",
            "el taller está de baja",
        )),
        None => Err(ErrorNucleo::validacion("taller_id", "no existe ese taller")),
    }
}

fn para_auditoria(d: &DatosVehiculo<'_>) -> Value {
    json!({
        "matricula": d.matricula,
        "marca": d.marca,
        "modelo": d.modelo,
        "carga_max_kg": d.carga_max_kg,
        "volumen_max_m3": d.volumen_max_m3,
        "caracteristicas": d.caracteristicas,
        "tipo": d.tipo,
        "base": d.base,
        "ruta_fija_id": d.ruta_fija_id,
        "situacion": d.situacion,
        "kilometros": d.kilometros,
        "taller_id": d.taller_id,
        "proxima_revision": d.proxima_revision,
        "proxima_itv": d.proxima_itv,
    })
}

fn datos_de(f: &FilaVehiculo) -> DatosVehiculo<'_> {
    DatosVehiculo {
        matricula: &f.matricula,
        marca: f.marca.as_deref(),
        modelo: f.modelo.as_deref(),
        carga_max_kg: f.carga_max_kg,
        volumen_max_m3: f.volumen_max_m3,
        caracteristicas: f.caracteristicas.as_deref().filter(|c| !c.is_empty()),
        tipo: &f.tipo,
        base: &f.base,
        ruta_fija_id: f.ruta_fija_id,
        situacion: &f.situacion,
        kilometros: f.kilometros,
        taller_id: f.taller_id,
        proxima_revision: f.proxima_revision,
        proxima_itv: f.proxima_itv,
    }
}

async fn capacidad_por_defecto(conexion: &mut MySqlConnection) -> Resultado<f64> {
    let p = nucleo::parametros::por_clave(conexion, dominio::PARAMETRO_CAPACIDAD).await?;
    Ok(dominio::capacidad_por_defecto(
        p.as_ref().map(|p| p.valor.as_str()),
    ))
}

impl ServicioFlota {
    /// Lista los vehículos (permiso `flota.vehiculos_ver`).
    pub async fn listar_vehiculos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<Vehiculo>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_VEHICULOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = filtro.buscar.map(str::trim).filter(|t| !t.is_empty());
        if buscar.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "buscar",
                "admite hasta 100 caracteres",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::VEHICULOS_VER)? {
            return Ok(Pagina {
                datos: Vec::new(),
                pagina: filtro.pagina,
                tam: filtro.tam,
                total: 0,
            });
        }
        let (filas, total) = repo::listar_vehiculos(
            &mut conexion,
            &FiltroVehiculos {
                orden,
                estado: filtro.estado.map(Estado::como_texto),
                situacion: filtro.situacion.map(Situacion::como_texto),
                buscar,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let ids: Vec<u64> = filas.iter().filter_map(|f| f.empleado_actual).collect();
        let quien = conductores(&mut conexion, ids).await?;
        Ok(Pagina {
            datos: filas.into_iter().map(|f| vehiculo(f, &quien)).collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Un vehículo (permiso `flota.vehiculos_ver`).
    pub async fn consultar_vehiculo(&self, actor: &Sujeto, id: u64) -> Resultado<Vehiculo> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_VER) {
            return Err(sin_permiso(permiso::VEHICULOS_VER));
        }
        let fila = repo::vehiculo_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let quien = conductores(&mut conexion, fila.empleado_actual).await?;
        Ok(vehiculo(fila, &quien))
    }

    /// Da de alta un vehículo (permiso `flota.vehiculos_crear`). Devuelve su identificador.
    pub async fn crear_vehiculo(
        &self,
        actor: &Sujeto,
        datos: &NuevoVehiculo<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_CREAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "matricula": datos.matricula }),
                permiso::VEHICULOS_CREAR,
            )
            .await);
        }
        let matricula = dominio::matricula(datos.matricula)?;
        let marca = opcional("marca", datos.marca, 40)?;
        let modelo = opcional("modelo", datos.modelo, 40)?;
        let carga = match datos.carga_max_kg {
            Some(c) => dominio::carga_kg(c)?,
            None => capacidad_por_defecto(&mut tx).await?,
        };
        let volumen = dominio::volumen_m3(datos.volumen_max_m3)?;
        let caracteristicas = dominio::caracteristicas(&datos.caracteristicas)?;
        let tipo = dominio::tipo_vehiculo(datos.tipo.unwrap_or("furgoneta"))?;
        let base = dominio::base(datos.base.unwrap_or(dominio::BASE_DEFECTO))?;
        comprobar_base(&mut tx, &base).await?;
        if let Some(r) = datos.ruta_fija_id {
            comprobar_ruta_fija(&mut tx, r, &base).await?;
        }
        if let Some(t) = datos.taller_id {
            comprobar_taller(&mut tx, t).await?;
        }
        if repo::matricula_usada(&mut tx, &matricula, None).await? {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un vehículo con esa matrícula".into(),
            ));
        }
        let guardar = DatosVehiculo {
            matricula: &matricula,
            marca: marca.as_deref(),
            modelo: modelo.as_deref(),
            carga_max_kg: carga,
            volumen_max_m3: volumen,
            caracteristicas: caracteristicas.as_deref(),
            tipo,
            base: &base,
            ruta_fija_id: datos.ruta_fija_id,
            situacion: Situacion::Disponible.como_texto(),
            kilometros: datos.kilometros.unwrap_or(0),
            taller_id: datos.taller_id,
            proxima_revision: datos.proxima_revision,
            proxima_itv: datos.proxima_itv,
        };
        let id = repo::crear_vehiculo(&mut tx, &guardar, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Alta, ENTIDAD, id)
                .con_despues(para_auditoria(&guardar)),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Modifica un vehículo de alta (permiso `flota.vehiculos_modificar`).
    pub async fn modificar_vehiculo(
        &self,
        actor: &Sujeto,
        id: u64,
        cambios: &CambiosVehiculo<'_>,
    ) -> Resultado<()> {
        if cambios.vacios() {
            return Err(ErrorNucleo::validacion(
                "cambios",
                "no hay nada que cambiar",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                Value::Null,
                permiso::VEHICULOS_MODIFICAR,
            )
            .await);
        }
        let fila = repo::vehiculo_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if fila.estado == Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "el vehículo está de baja: reactívalo antes de modificarlo".into(),
            ));
        }
        let matricula = match cambios.matricula {
            Some(m) => dominio::matricula(m)?,
            None => fila.matricula.clone(),
        };
        let marca = match cambios.marca {
            Some(t) => opcional("marca", Some(t), 40)?,
            None => fila.marca.clone(),
        };
        let modelo = match cambios.modelo {
            Some(t) => opcional("modelo", Some(t), 40)?,
            None => fila.modelo.clone(),
        };
        let carga = match cambios.carga_max_kg {
            Some(c) => dominio::carga_kg(c)?,
            None => fila.carga_max_kg,
        };
        let volumen = match cambios.volumen_max_m3 {
            Some(v) => dominio::volumen_m3(v)?,
            None => fila.volumen_max_m3,
        };
        let caracteristicas = match &cambios.caracteristicas {
            Some(lista) => dominio::caracteristicas(lista)?,
            None => fila.caracteristicas.clone().filter(|c| !c.is_empty()),
        };
        let tipo = match cambios.tipo {
            Some(t) => dominio::tipo_vehiculo(t)?.to_string(),
            None => fila.tipo.clone(),
        };
        let base = match cambios.base {
            Some(b) => {
                let base = dominio::base(b)?;
                if base != fila.base {
                    comprobar_base(&mut tx, &base).await?;
                }
                base
            }
            None => fila.base.clone(),
        };
        let ruta_fija_id = match cambios.ruta_fija_id {
            Some(Some(r)) => {
                comprobar_ruta_fija(&mut tx, r, &base).await?;
                Some(r)
            }
            Some(None) => None,
            None => {
                // Si cambia de base, la ruta que tenía tiene que seguir saliendo de la nueva.
                if let Some(r) = fila.ruta_fija_id
                    && base != fila.base
                {
                    comprobar_ruta_fija(&mut tx, r, &base).await?;
                }
                fila.ruta_fija_id
            }
        };
        let situacion = match cambios.situacion {
            Some(Situacion::EnTaller) => {
                return Err(ErrorNucleo::validacion(
                    "situacion",
                    "un vehículo entra en el taller registrando un mantenimiento",
                ));
            }
            Some(s) if fila.situacion == Situacion::EnTaller.como_texto() => {
                return Err(ErrorNucleo::Conflicto(format!(
                    "el vehículo sigue en el taller: registra la salida antes de ponerlo «{}»",
                    s.como_texto()
                )));
            }
            Some(s) => s.como_texto().to_string(),
            None => fila.situacion.clone(),
        };
        let kilometros = cambios.kilometros.unwrap_or(fila.kilometros);
        let taller_id = match cambios.taller_id {
            Some(Some(t)) => {
                comprobar_taller(&mut tx, t).await?;
                Some(t)
            }
            Some(None) => None,
            None => fila.taller_id,
        };
        if repo::matricula_usada(&mut tx, &matricula, Some(id)).await? {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un vehículo con esa matrícula".into(),
            ));
        }
        let guardar = DatosVehiculo {
            matricula: &matricula,
            marca: marca.as_deref(),
            modelo: modelo.as_deref(),
            carga_max_kg: carga,
            volumen_max_m3: volumen,
            caracteristicas: caracteristicas.as_deref(),
            tipo: &tipo,
            base: &base,
            ruta_fija_id,
            situacion: &situacion,
            kilometros,
            taller_id,
            proxima_revision: cambios.proxima_revision.unwrap_or(fila.proxima_revision),
            proxima_itv: cambios.proxima_itv.unwrap_or(fila.proxima_itv),
        };
        let antes = para_auditoria(&datos_de(&fila));
        repo::modificar_vehiculo(&mut tx, id, &guardar, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Modificacion, ENTIDAD, id)
                .con_antes(antes)
                .con_despues(para_auditoria(&guardar)),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja un vehículo, con un motivo opcional (permiso `flota.vehiculos_dar_baja`;
    /// PI-98). No se puede si está en el taller o tiene una asignación sin terminar.
    pub async fn dar_de_baja_vehiculo(
        &self,
        actor: &Sujeto,
        id: u64,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let motivo = opcional("motivo", motivo, 255)?;
        self.cambiar_estado(actor, id, true, motivo.as_deref())
            .await
    }

    /// Reactiva un vehículo dado de baja (permiso `flota.vehiculos_dar_baja`; PI-98).
    pub async fn reactivar_vehiculo(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        self.cambiar_estado(actor, id, false, None).await
    }

    async fn cambiar_estado(
        &self,
        actor: &Sujeto,
        id: u64,
        baja: bool,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let accion = if baja {
            Accion::Baja
        } else {
            Accion::Modificacion
        };
        if !ctx.puede(actor, permiso::VEHICULOS_DAR_BAJA) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(id),
                json!({ "baja": baja }),
                permiso::VEHICULOS_DAR_BAJA,
            )
            .await);
        }
        let fila = repo::vehiculo_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let de_baja = fila.estado == Estado::Baja.como_texto();
        if baja && de_baja {
            return Err(ErrorNucleo::Conflicto("el vehículo ya está de baja".into()));
        }
        if !baja && !de_baja {
            return Err(ErrorNucleo::Conflicto("el vehículo no está de baja".into()));
        }
        if baja {
            if fila.situacion == Situacion::EnTaller.como_texto() {
                return Err(ErrorNucleo::Conflicto(
                    "el vehículo está en el taller: registra antes la salida".into(),
                ));
            }
            let ahora = chrono::Utc::now().naive_utc();
            let (pendientes, _) = repo::listar_asignaciones(
                &mut tx,
                &repo::FiltroAsignaciones {
                    vehiculo_id: Some(id),
                    sin_terminar_en: Some(ahora),
                    limite: 1,
                    ..Default::default()
                },
            )
            .await?;
            if !pendientes.is_empty() {
                return Err(ErrorNucleo::Conflicto(
                    "el vehículo tiene asignaciones sin terminar: termínalas antes de darlo de baja"
                        .into(),
                ));
            }
        }
        repo::cambiar_estado_vehiculo(&mut tx, id, baja, motivo, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, accion, ENTIDAD, id)
                .con_antes(json!({ "estado": fila.estado }))
                .con_despues(json!({
                    "estado": if baja { "baja" } else { "alta" },
                    "motivo": motivo,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Elimina definitivamente un vehículo de baja y sin historial (permiso
    /// `flota.vehiculos_eliminar`; PI-98, P-08, RNF-08).
    pub async fn eliminar_vehiculo(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::VEHICULOS_ELIMINAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(id),
                Value::Null,
                permiso::VEHICULOS_ELIMINAR,
            )
            .await);
        }
        let fila = repo::vehiculo_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if fila.estado != Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede eliminar un vehículo dado de baja".into(),
            ));
        }
        if !repo::eliminar_vehiculo(&mut tx, id).await? {
            return Err(ErrorNucleo::Conflicto(
                "el vehículo tiene mantenimientos o asignaciones: no se puede eliminar".into(),
            ));
        }
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Eliminacion, ENTIDAD, id)
                .con_antes(para_auditoria(&datos_de(&fila))),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
