//! Puntos de recogida (RF-58, RF-17, RF-61, RF-63; RN-13, RN-16; PI-41 a PI-47, PI-98, P-14).
//!
//! - Un comercio colaborador solo se da de alta como punto a partir de su solicitud de
//!   colaboración (RN-13, RF-61): quien tiene `puntos.puntos_crear` (administración) acepta la
//!   solicitud pendiente y crea el punto en la misma operación. El correo con el que escribió
//!   pasa a ser el del punto y, desde ese momento, es un colaborador validado (PI-114).
//! - Consultan los puntos quienes tienen `puntos.puntos_ver`; modifican sus datos, su horario
//!   (PI-44), lo activan o lo desactivan (RF-58) y vinculan la cuenta del comercio quienes tienen
//!   `puntos.puntos_modificar`, siempre sobre datos de logística.
//! - La baja conserva la ficha y admite reactivar (`puntos.puntos_dar_baja`, PI-98). Solo un
//!   punto dado de baja se puede eliminar definitivamente (`puntos.puntos_eliminar`, P-08).
//! - El comercio, con `puntos.mi_punto_gestionar`, ve la ficha de su propio punto (P-14). Los
//!   paquetes del punto llegarán con el módulo de envíos (RF-64).
//! - Cualquiera puede consultar los puntos disponibles, sin datos de contacto (RF-63).
//!   **[PROPUESTA]**: la matriz no da `puntos.puntos_ver` al cliente; se propone una consulta
//!   pública, como el seguimiento por número de pedido, con solo nombre, dirección y horario.
//!
//! Todo lo deciden personas (RN-16): no hay altas, bajas ni cambios automáticos. En la auditoría,
//! el documento fiscal aparece solo con sus tres últimos caracteres (provisional, PI-112).

use chrono::NaiveDate;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::importe::Importe;
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use terceros::clientes::DatosDireccion;
use terceros::dominio::{self as reglas, Direccion};

use crate::dominio::{self, EstadoPunto, Turno};
use crate::repositorio::{self as repo, DatosPunto, ErrorEscrituraPunto, FilaPunto, FiltroPuntos};
use crate::servicio::{
    DEPARTAMENTO_PUNTOS, Pagina, ServicioPuntos, denegar, permitido, validar_paginacion,
};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "puntos_punto";
const PARAMETRO_DIAS_CUSTODIA: &str = "puntos.dias_custodia";

/// Un turno de apertura tal como llega: día 1 (lunes) a 7 (domingo) y horas `HH:MM`.
#[derive(Debug, Clone, Copy)]
pub struct DatosTurno<'a> {
    pub dia_semana: u8,
    pub apertura: &'a str,
    pub cierre: &'a str,
}

fn comprobar_horario(turnos: &[DatosTurno<'_>]) -> Resultado<Vec<Turno>> {
    let turnos: Vec<(u8, &str, &str)> = turnos
        .iter()
        .map(|t| (t.dia_semana, t.apertura, t.cierre))
        .collect();
    dominio::horario(&turnos)
}

fn comprobar_direccion(d: &DatosDireccion<'_>) -> Resultado<Direccion> {
    reglas::direccion(
        d.linea1,
        d.linea2,
        d.codigo_postal,
        d.localidad,
        d.provincia,
        d.pais,
    )
}

/// Datos para aceptar la solicitud de un comercio y darlo de alta como punto (RN-13).
#[derive(Debug, Clone)]
pub struct NuevoPunto<'a> {
    /// Solicitud de colaboración pendiente del comercio (RF-61).
    pub solicitud_id: u64,
    /// Nombre del comercio; si no se indica, el nombre con el que escribió.
    pub nombre_comercio: Option<&'a str>,
    /// CIF, o DNI o NIE si es un autónomo (PI-41).
    pub documento_fiscal: &'a str,
    pub persona_contacto: Option<&'a str>,
    /// Si no se indica, el teléfono que dio al escribir.
    pub telefono: Option<&'a str>,
    /// Dirección del comercio (PI-41).
    pub direccion: DatosDireccion<'a>,
    /// Paquetes que puede guardar a la vez (PI-43).
    pub capacidad_maxima: u32,
    /// Si no se indica, el parámetro `puntos.dias_custodia` (3 días, PI-45).
    pub dias_custodia: Option<u8>,
    /// Comisión por paquete en céntimos (PI-47). Por defecto, 0.
    pub comision_centimos: Option<i64>,
    /// Moneda de la comisión. Por defecto, EUR.
    pub comision_moneda: Option<&'a str>,
    /// Cuenta de tipo `comercio` con la que entrará a ver su punto (P-14).
    pub usuario_id: Option<u64>,
    /// Horario de apertura (PI-44). Puede ir vacío y completarse después.
    pub horarios: Vec<DatosTurno<'a>>,
    /// Criterio aplicado al aceptar la solicitud (PI-42).
    pub motivo: Option<&'a str>,
}

/// Cambios en un punto. Lo que va a `None` no se toca; un texto vacío en un dato opcional
/// (persona de contacto, teléfono) lo borra.
#[derive(Debug, Clone, Default)]
pub struct CambiosPunto<'a> {
    pub nombre_comercio: Option<&'a str>,
    pub documento_fiscal: Option<&'a str>,
    pub persona_contacto: Option<&'a str>,
    pub email: Option<&'a str>,
    pub telefono: Option<&'a str>,
    pub direccion: Option<DatosDireccion<'a>>,
    pub capacidad_maxima: Option<u32>,
    pub dias_custodia: Option<u8>,
    /// Comisión por paquete en céntimos, con su moneda (por defecto, la que ya tenía).
    pub comision_centimos: Option<i64>,
    pub comision_moneda: Option<&'a str>,
    /// Horario completo nuevo; sustituye al anterior.
    pub horarios: Option<Vec<DatosTurno<'a>>>,
}

impl CambiosPunto<'_> {
    fn vacios(&self) -> bool {
        self.nombre_comercio.is_none()
            && self.documento_fiscal.is_none()
            && self.persona_contacto.is_none()
            && self.email.is_none()
            && self.telefono.is_none()
            && self.direccion.is_none()
            && self.capacidad_maxima.is_none()
            && self.dias_custodia.is_none()
            && self.comision_centimos.is_none()
            && self.comision_moneda.is_none()
            && self.horarios.is_none()
    }
}

/// Filtros y página del listado de puntos.
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub estado: Option<EstadoPunto>,
    pub activo: Option<bool>,
    /// Texto contenido en el código, el nombre, el correo o el documento fiscal.
    pub buscar: Option<&'a str>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::servicio::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroListado<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            estado: None,
            activo: None,
            buscar: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Filtros y página de la consulta pública de puntos disponibles (RF-63).
#[derive(Debug, Clone)]
pub struct FiltroDisponibles<'a> {
    pub orden: Option<&'a str>,
    /// Código postal o su comienzo (`29` para la provincia de Málaga).
    pub codigo_postal: Option<&'a str>,
    /// Texto contenido en la localidad.
    pub localidad: Option<&'a str>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroDisponibles<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            codigo_postal: None,
            localidad: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Punto tal como se muestra en los listados de gestión.
#[derive(Debug, Clone)]
pub struct ResumenPunto {
    pub id: u64,
    pub codigo: String,
    pub nombre_comercio: String,
    pub email: String,
    pub telefono: Option<String>,
    pub localidad: Option<String>,
    pub provincia: Option<String>,
    pub capacidad_maxima: u32,
    pub activo: bool,
    pub estado: String,
}

/// Ficha completa de un punto.
#[derive(Debug, Clone)]
pub struct Punto {
    pub id: u64,
    pub codigo: String,
    pub nombre_comercio: String,
    pub documento_fiscal: String,
    pub persona_contacto: Option<String>,
    pub email: String,
    pub telefono: Option<String>,
    pub direccion: Option<Direccion>,
    /// Solicitud de colaboración de la que salió (RN-13).
    pub solicitud_id: u64,
    /// Cuenta del comercio, si está vinculada.
    pub usuario_id: Option<u64>,
    pub capacidad_maxima: u32,
    pub dias_custodia: u8,
    pub comision: Importe,
    pub activo: bool,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
    pub horarios: Vec<Turno>,
    /// Contadores del punto, que mantienen los disparadores de la base de datos (hoja del
    /// cliente, 21 dic 2026; RF-64).
    pub contadores: Contadores,
}

/// Servicios hechos en el punto y pedidos entregados y recogidos en él. Son columnas de
/// `puntos_punto` que solo escriben los disparadores, así que siempre cuadran con sus datos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Contadores {
    /// Servicios hechos en el punto (`reparto_servicio`).
    pub servicios: u32,
    /// Pedidos con destino en el punto que ya han llegado a él.
    pub entregados: u32,
    /// Pedidos recogidos en el punto: por el cliente o, si el punto es su origen, por Logística.
    pub recogidos: u32,
}

/// Punto que puede elegir un cliente (RF-63): sin datos de contacto ni condiciones.
#[derive(Debug, Clone)]
pub struct PuntoDisponible {
    pub codigo: String,
    pub nombre_comercio: String,
    pub direccion: Direccion,
    pub horarios: Vec<Turno>,
}

fn importe_de(f: &FilaPunto) -> Resultado<Importe> {
    Ok(Importe::new(
        f.comision_cent,
        nucleo::importe::Moneda::nueva(&f.moneda)?,
    ))
}

fn ficha(f: FilaPunto, direccion: Option<Direccion>, horarios: Vec<Turno>) -> Resultado<Punto> {
    let comision = importe_de(&f)?;
    Ok(Punto {
        id: f.id,
        codigo: f.codigo,
        nombre_comercio: f.nombre_comercio,
        documento_fiscal: f.documento_fiscal,
        persona_contacto: f.persona_contacto,
        email: f.email,
        telefono: f.telefono,
        direccion,
        solicitud_id: f.solicitud_id,
        usuario_id: f.usuario_id,
        capacidad_maxima: f.capacidad_maxima,
        dias_custodia: f.dias_custodia,
        comision,
        activo: f.activo,
        estado: f.estado,
        fecha_alta: f.fecha_alta,
        fecha_baja: f.fecha_baja,
        motivo_baja: f.motivo_baja,
        horarios,
        contadores: Contadores {
            servicios: f.contador_servicios,
            entregados: f.contador_entregados,
            recogidos: f.contador_recogidos,
        },
    })
}

fn turnos_de(filas: Vec<repo::FilaTurno>) -> Vec<Turno> {
    filas
        .into_iter()
        .map(|t| Turno {
            dia_semana: t.dia_semana,
            apertura: t.apertura,
            cierre: t.cierre,
        })
        .collect()
}

fn horario_para_auditoria(turnos: &[Turno]) -> Value {
    Value::Array(
        turnos
            .iter()
            .map(|t| {
                json!({
                    "dia_semana": t.dia_semana,
                    "apertura": t.apertura.format("%H:%M").to_string(),
                    "cierre": t.cierre.format("%H:%M").to_string(),
                })
            })
            .collect(),
    )
}

fn direccion_para_auditoria(d: &Direccion) -> Value {
    json!({
        "linea1": d.linea1,
        "linea2": d.linea2,
        "codigo_postal": d.codigo_postal,
        "localidad": d.localidad,
        "provincia": d.provincia,
        "pais": d.pais,
    })
}

fn para_auditoria(d: &DatosPunto<'_>) -> Value {
    json!({
        "nombre_comercio": d.nombre_comercio,
        "documento_fiscal": enmascarar(d.documento_fiscal),
        "persona_contacto": d.persona_contacto,
        "email": d.email,
        "telefono": d.telefono,
        "capacidad_maxima": d.capacidad_maxima,
        "dias_custodia": d.dias_custodia,
        "comision": { "centimos": d.comision.centimos, "moneda": d.comision.moneda.codigo() },
    })
}

/// Deja a la vista solo los tres últimos caracteres del documento fiscal (provisional, PI-112).
fn enmascarar(documento: &str) -> String {
    let visibles = documento.len().saturating_sub(3);
    format!("{}{}", "*".repeat(visibles), &documento[visibles..])
}

fn duplicado(campo: &str) -> ErrorNucleo {
    ErrorNucleo::Conflicto(match campo {
        "documento_fiscal" => "ya existe un punto de recogida con ese documento fiscal".into(),
        "solicitud_id" => "esa solicitud ya tiene un punto de recogida".into(),
        _ => "esa cuenta ya está vinculada a otro punto de recogida".into(),
    })
}

fn error_al_guardar(e: ErrorEscrituraPunto) -> ErrorNucleo {
    match e {
        ErrorEscrituraPunto::Duplicado(campo) => duplicado(campo),
        ErrorEscrituraPunto::Otro(e) => e,
    }
}

fn sin_permiso(permiso: &str) -> ErrorNucleo {
    ErrorNucleo::Prohibido {
        permiso: permiso.to_string(),
    }
}

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("punto de recogida".into())
}

/// Comprueba que la cuenta existe, es de un comercio y no está de baja.
async fn comprobar_cuenta(conexion: &mut sqlx::MySqlConnection, usuario_id: u64) -> Resultado<()> {
    match interfaz::comercio_por_id(conexion, usuario_id).await? {
        Some(_) => Ok(()),
        None => Err(ErrorNucleo::validacion(
            "usuario_id",
            "no es una cuenta de comercio activa",
        )),
    }
}

impl ServicioPuntos {
    /// Lista los puntos de recogida (permiso `puntos.puntos_ver`).
    pub async fn listar_puntos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<ResumenPunto>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_PUNTOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = filtro.buscar.map(str::trim).filter(|t| !t.is_empty());
        if buscar.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "buscar",
                "admite hasta 100 caracteres",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::PUNTOS_VER) {
            return Err(sin_permiso(permiso::PUNTOS_VER));
        }
        let (filas, total) = repo::listar_puntos(
            &mut conexion,
            &FiltroPuntos {
                orden,
                estado: filtro.estado.map(EstadoPunto::como_texto),
                activo: filtro.activo,
                buscar,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let ids: Vec<u64> = filas.iter().map(|f| f.direccion_id).collect();
        let direcciones = terceros::interfaz::direcciones(&mut conexion, &ids).await?;
        Ok(Pagina {
            datos: filas
                .into_iter()
                .map(|f| {
                    let direccion = direcciones
                        .iter()
                        .find(|(id, _)| *id == f.direccion_id)
                        .map(|(_, d)| d);
                    ResumenPunto {
                        id: f.id,
                        codigo: f.codigo,
                        nombre_comercio: f.nombre_comercio,
                        email: f.email,
                        telefono: f.telefono,
                        localidad: direccion.map(|d| d.localidad.clone()),
                        provincia: direccion.map(|d| d.provincia.clone()),
                        capacidad_maxima: f.capacidad_maxima,
                        activo: f.activo,
                        estado: f.estado,
                    }
                })
                .collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Devuelve la ficha completa de un punto con su dirección y su horario
    /// (permiso `puntos.puntos_ver`).
    pub async fn consultar_punto(&self, actor: &Sujeto, punto_id: u64) -> Resultado<Punto> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::PUNTOS_VER) {
            return Err(sin_permiso(permiso::PUNTOS_VER));
        }
        let fila = repo::punto_por_id(&mut conexion, punto_id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        self.completar(&mut conexion, fila).await
    }

    /// Ficha del punto vinculado a la cuenta del comercio que pregunta
    /// (permiso `puntos.mi_punto_gestionar`, P-14).
    pub async fn mi_punto(&self, actor: &Sujeto) -> Resultado<Punto> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MI_PUNTO_GESTIONAR, None) {
            return Err(sin_permiso(permiso::MI_PUNTO_GESTIONAR));
        }
        let fila = repo::punto_de_usuario(&mut conexion, actor.usuario_id)
            .await?
            .ok_or_else(no_encontrado)?;
        self.completar(&mut conexion, fila).await
    }

    /// Puntos de alta y activos que puede elegir un cliente, con su dirección y su horario
    /// (RF-63). Consulta pública: no lleva datos de contacto. **[PROPUESTA]**
    pub async fn puntos_disponibles(
        &self,
        filtro: &FiltroDisponibles<'_>,
    ) -> Resultado<Pagina<PuntoDisponible>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_DISPONIBLES)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let codigo_postal = filtro
            .codigo_postal
            .map(str::trim)
            .filter(|t| !t.is_empty());
        if codigo_postal
            .is_some_and(|c| c.len() > 10 || !c.chars().all(|x| x.is_ascii_alphanumeric()))
        {
            return Err(ErrorNucleo::validacion(
                "codigo_postal",
                "debe ser un código postal o su comienzo",
            ));
        }
        let localidad = filtro
            .localidad
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(dominio::plegar);
        if localidad.as_ref().is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "localidad",
                "admite hasta 100 caracteres",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let filas = repo::puntos_disponibles(&mut conexion).await?;
        let ids: Vec<u64> = filas.iter().map(|f| f.direccion_id).collect();
        let direcciones = terceros::interfaz::direcciones(&mut conexion, &ids).await?;
        // Son pocos puntos: el filtro por dirección se hace aquí, sin leer tablas de terceros.
        let mut elegidos: Vec<(FilaPunto, Direccion)> = filas
            .into_iter()
            .filter_map(|f| {
                let d = direcciones
                    .iter()
                    .find(|(id, _)| *id == f.direccion_id)
                    .map(|(_, d)| d.clone())?;
                let cp = codigo_postal.is_none_or(|c| d.codigo_postal.starts_with(c));
                let loc = localidad
                    .as_deref()
                    .is_none_or(|l| dominio::plegar(&d.localidad).contains(l));
                (cp && loc).then_some((f, d))
            })
            .collect();
        orden.ordenar(&mut elegidos, |campo, (a, _), (b, _)| match campo {
            "nombre_comercio" => a.nombre_comercio.cmp(&b.nombre_comercio),
            "codigo" => a.codigo.cmp(&b.codigo),
            _ => unreachable!("campo de orden validado"),
        });
        let total = elegidos.len() as u64;
        let desde = usize::try_from(u64::from(filtro.pagina - 1) * u64::from(filtro.tam))
            .unwrap_or(usize::MAX);
        let pagina: Vec<(FilaPunto, Direccion)> = elegidos
            .into_iter()
            .skip(desde)
            .take(filtro.tam as usize)
            .collect();
        let puntos: Vec<u64> = pagina.iter().map(|(f, _)| f.id).collect();
        let horarios = repo::horarios_de(&mut conexion, &puntos).await?;
        Ok(Pagina {
            datos: pagina
                .into_iter()
                .map(|(f, direccion)| PuntoDisponible {
                    horarios: turnos_de(
                        horarios
                            .iter()
                            .filter(|t| t.punto_id == f.id)
                            .cloned()
                            .collect(),
                    ),
                    codigo: f.codigo,
                    nombre_comercio: f.nombre_comercio,
                    direccion,
                })
                .collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Acepta la solicitud pendiente de un comercio y lo da de alta como punto de recogida
    /// (permiso `puntos.puntos_crear`; RN-13, RF-17, RF-61).
    ///
    /// Devuelve su identificador y su código (`PUN-000123`).
    pub async fn crear_punto(
        &self,
        actor: &Sujeto,
        datos: &NuevoPunto<'_>,
    ) -> Resultado<(u64, String)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::PUNTOS_CREAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "solicitud": datos.solicitud_id }),
                permiso::PUNTOS_CREAR,
            )
            .await);
        }
        let documento = reglas::documento_fiscal(datos.documento_fiscal)?;
        let persona_contacto = dominio::opcional("persona_contacto", datos.persona_contacto, 150)?;
        let direccion = comprobar_direccion(&datos.direccion)?;
        let capacidad = dominio::capacidad(datos.capacidad_maxima)?;
        let comision =
            dominio::comision(datos.comision_centimos.unwrap_or(0), datos.comision_moneda)?;
        let horarios = comprobar_horario(&datos.horarios)?;
        let motivo = dominio::opcional("motivo", datos.motivo, 500)?;
        let dias = match datos.dias_custodia {
            Some(d) => dominio::dias_custodia(d)?,
            None => dominio::dias_custodia_de_parametro(
                nucleo::parametros::por_clave(&mut tx, PARAMETRO_DIAS_CUSTODIA)
                    .await?
                    .as_ref()
                    .map(|p| p.valor.as_str()),
            ),
        };

        let solicitud = terceros::interfaz::solicitud_bloqueando(&mut tx, datos.solicitud_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("solicitud".into()))?;
        if solicitud.estado != "pendiente" {
            return Err(ErrorNucleo::Conflicto(
                "la solicitud ya está resuelta".into(),
            ));
        }
        let nombre = reglas::texto(
            "nombre_comercio",
            datos.nombre_comercio.unwrap_or(&solicitud.nombre),
            150,
        )?;
        let telefono = match datos
            .telefono
            .or(solicitud.telefono.as_deref())
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            Some(t) => Some(reglas::telefono(t)?),
            None => None,
        };
        if let Some(usuario) = datos.usuario_id {
            comprobar_cuenta(&mut tx, usuario).await?;
        }
        if let Some(campo) = repo::duplicado(
            &mut tx,
            &documento,
            Some(datos.solicitud_id),
            datos.usuario_id,
            None,
        )
        .await?
        {
            return Err(duplicado(campo));
        }

        let direccion_id = terceros::interfaz::aprobar_solicitud_como_punto(
            &mut tx,
            datos.solicitud_id,
            &direccion,
            &documento,
            motivo.as_deref(),
            actor.usuario_id,
        )
        .await?;
        let guardar = DatosPunto {
            nombre_comercio: &nombre,
            documento_fiscal: &documento,
            persona_contacto: persona_contacto.as_deref(),
            email: &solicitud.email,
            telefono: telefono.as_deref(),
            capacidad_maxima: capacidad,
            dias_custodia: dias,
            comision,
        };
        let (id, codigo) = repo::crear_punto(
            &mut tx,
            &guardar,
            direccion_id,
            datos.solicitud_id,
            datos.usuario_id,
            actor.usuario_id,
        )
        .await
        .map_err(error_al_guardar)?;
        repo::sustituir_horarios(&mut tx, id, &horarios).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PUNTOS).await?;
        let mut despues = para_auditoria(&guardar);
        despues["codigo"] = json!(codigo);
        despues["solicitud"] = json!(datos.solicitud_id);
        despues["usuario_id"] = json!(datos.usuario_id);
        despues["direccion"] = direccion_para_auditoria(&direccion);
        despues["horarios"] = horario_para_auditoria(&horarios);
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok((id, codigo))
    }

    /// Modifica los datos, la dirección o el horario de un punto
    /// (permiso `puntos.puntos_modificar`).
    ///
    /// El código, la solicitud de origen y el estado no cambian aquí. Si se envía un horario,
    /// sustituye entero al anterior.
    pub async fn modificar_punto(
        &self,
        actor: &Sujeto,
        punto_id: u64,
        cambios: &CambiosPunto<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::PUNTOS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(punto_id),
                json!({ "cambio": "modificar" }),
                permiso::PUNTOS_MODIFICAR,
            )
            .await);
        }
        if cambios.vacios() {
            return Err(ErrorNucleo::validacion(
                "nombre_comercio",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::punto_por_id(&mut tx, punto_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let nombre = match cambios.nombre_comercio {
            Some(n) => reglas::texto("nombre_comercio", n, 150)?,
            None => actual.nombre_comercio.clone(),
        };
        let documento = match cambios.documento_fiscal {
            Some(d) => reglas::documento_fiscal(d)?,
            None => actual.documento_fiscal.clone(),
        };
        let persona_contacto = match cambios.persona_contacto {
            Some(p) => dominio::opcional("persona_contacto", Some(p), 150)?,
            None => actual.persona_contacto.clone(),
        };
        let email = match cambios.email {
            Some(e) => reglas::email(e)?,
            None => actual.email.clone(),
        };
        let telefono = match cambios.telefono.map(str::trim) {
            Some("") => None,
            Some(t) => Some(reglas::telefono(t)?),
            None => actual.telefono.clone(),
        };
        let capacidad = match cambios.capacidad_maxima {
            Some(c) => dominio::capacidad(c)?,
            None => actual.capacidad_maxima,
        };
        let dias = match cambios.dias_custodia {
            Some(d) => dominio::dias_custodia(d)?,
            None => actual.dias_custodia,
        };
        let comision_anterior = importe_de(&actual)?;
        let comision = if cambios.comision_centimos.is_some() || cambios.comision_moneda.is_some() {
            dominio::comision(
                cambios
                    .comision_centimos
                    .unwrap_or(comision_anterior.centimos),
                Some(
                    cambios
                        .comision_moneda
                        .unwrap_or(comision_anterior.moneda.codigo()),
                ),
            )?
        } else {
            comision_anterior
        };
        let direccion_nueva = cambios
            .direccion
            .as_ref()
            .map(comprobar_direccion)
            .transpose()?;
        let horario_nuevo = cambios
            .horarios
            .as_deref()
            .map(comprobar_horario)
            .transpose()?;
        if documento != actual.documento_fiscal
            && let Some(campo) =
                repo::duplicado(&mut tx, &documento, None, None, Some(punto_id)).await?
        {
            return Err(duplicado(campo));
        }

        let antes = DatosPunto {
            nombre_comercio: &actual.nombre_comercio,
            documento_fiscal: &actual.documento_fiscal,
            persona_contacto: actual.persona_contacto.as_deref(),
            email: &actual.email,
            telefono: actual.telefono.as_deref(),
            capacidad_maxima: actual.capacidad_maxima,
            dias_custodia: actual.dias_custodia,
            comision: comision_anterior,
        };
        let despues = DatosPunto {
            nombre_comercio: &nombre,
            documento_fiscal: &documento,
            persona_contacto: persona_contacto.as_deref(),
            email: &email,
            telefono: telefono.as_deref(),
            capacidad_maxima: capacidad,
            dias_custodia: dias,
            comision,
        };
        repo::modificar_punto(&mut tx, punto_id, &despues, actor.usuario_id)
            .await
            .map_err(error_al_guardar)?;
        let mut valores_antes = para_auditoria(&antes);
        let mut valores_despues = para_auditoria(&despues);
        if let Some(nueva) = &direccion_nueva {
            if let Some(anterior) =
                terceros::interfaz::direccion(&mut tx, actual.direccion_id).await?
            {
                valores_antes["direccion"] = direccion_para_auditoria(&anterior);
            }
            terceros::interfaz::modificar_direccion_comprobada(
                &mut tx,
                actual.direccion_id,
                nueva,
                actor.usuario_id,
            )
            .await?;
            valores_despues["direccion"] = direccion_para_auditoria(nueva);
        }
        if let Some(nuevo) = &horario_nuevo {
            let anterior = turnos_de(repo::horarios_de(&mut tx, &[punto_id]).await?);
            valores_antes["horarios"] = horario_para_auditoria(&anterior);
            repo::sustituir_horarios(&mut tx, punto_id, nuevo).await?;
            valores_despues["horarios"] = horario_para_auditoria(nuevo);
        }
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PUNTOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(punto_id)
                .con_departamento(departamento)
                .con_antes(valores_antes)
                .con_despues(valores_despues),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Activa un punto desactivado (permiso `puntos.puntos_modificar`, RF-58).
    pub async fn activar_punto(&self, actor: &Sujeto, punto_id: u64) -> Resultado<()> {
        self.cambiar_activo(actor, punto_id, true).await
    }

    /// Desactiva un punto: sigue de alta, pero deja de ofrecerse a los clientes
    /// (permiso `puntos.puntos_modificar`, RF-58).
    pub async fn desactivar_punto(&self, actor: &Sujeto, punto_id: u64) -> Resultado<()> {
        self.cambiar_activo(actor, punto_id, false).await
    }

    async fn cambiar_activo(&self, actor: &Sujeto, punto_id: u64, activo: bool) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::PUNTOS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(punto_id),
                json!({ "cambio": if activo { "activar" } else { "desactivar" } }),
                permiso::PUNTOS_MODIFICAR,
            )
            .await);
        }
        let actual = repo::punto_por_id(&mut tx, punto_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if activo && actual.estado == EstadoPunto::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "el punto está dado de baja: reactívalo antes".into(),
            ));
        }
        if actual.activo == activo {
            return Err(ErrorNucleo::Conflicto(if activo {
                "el punto ya está activo".into()
            } else {
                "el punto ya está desactivado".into()
            }));
        }
        repo::cambiar_activo(&mut tx, punto_id, activo, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PUNTOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(punto_id)
                .con_departamento(departamento)
                .con_antes(json!({ "activo": actual.activo }))
                .con_despues(json!({ "activo": activo })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Vincula la cuenta de comercio con la que el punto entra a ver lo suyo, o la desvincula
    /// con `None` (permiso `puntos.puntos_modificar`, P-14).
    pub async fn vincular_cuenta(
        &self,
        actor: &Sujeto,
        punto_id: u64,
        usuario_id: Option<u64>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::PUNTOS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(punto_id),
                json!({ "cambio": "cuenta", "usuario_id": usuario_id }),
                permiso::PUNTOS_MODIFICAR,
            )
            .await);
        }
        let actual = repo::punto_por_id(&mut tx, punto_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if actual.usuario_id == usuario_id {
            return Err(ErrorNucleo::Conflicto(match usuario_id {
                Some(_) => "esa cuenta ya está vinculada a este punto".into(),
                None => "el punto no tiene ninguna cuenta vinculada".into(),
            }));
        }
        if let Some(usuario) = usuario_id {
            comprobar_cuenta(&mut tx, usuario).await?;
            if repo::punto_de_usuario(&mut tx, usuario)
                .await?
                .is_some_and(|otro| otro.id != punto_id)
            {
                return Err(duplicado("usuario_id"));
            }
        }
        repo::vincular_cuenta(&mut tx, punto_id, usuario_id, actor.usuario_id)
            .await
            .map_err(error_al_guardar)?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PUNTOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(punto_id)
                .con_departamento(departamento)
                .con_antes(json!({ "usuario_id": actual.usuario_id }))
                .con_despues(json!({ "usuario_id": usuario_id })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja un punto (permiso `puntos.puntos_dar_baja`; PI-98).
    ///
    /// La ficha se conserva y se puede reactivar. Mientras está de baja no es colaborador
    /// validado ni se ofrece a los clientes.
    pub async fn dar_de_baja_punto(
        &self,
        actor: &Sujeto,
        punto_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        self.cambiar_estado(actor, punto_id, true, motivo).await
    }

    /// Reactiva un punto dado de baja (permiso `puntos.puntos_dar_baja`; PI-98).
    pub async fn reactivar_punto(&self, actor: &Sujeto, punto_id: u64) -> Resultado<()> {
        self.cambiar_estado(actor, punto_id, false, None).await
    }

    async fn cambiar_estado(
        &self,
        actor: &Sujeto,
        punto_id: u64,
        baja: bool,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let accion = if baja { Accion::Baja } else { Accion::Alta };
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::PUNTOS_DAR_BAJA) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(punto_id),
                json!({ "cambio": if baja { "baja" } else { "reactivar" } }),
                permiso::PUNTOS_DAR_BAJA,
            )
            .await);
        }
        let motivo = dominio::opcional("motivo", motivo, 255)?;
        let actual = repo::punto_por_id(&mut tx, punto_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let esta_de_baja = actual.estado == EstadoPunto::Baja.como_texto();
        if baja == esta_de_baja {
            return Err(ErrorNucleo::Conflicto(if baja {
                "el punto ya está dado de baja".into()
            } else {
                "el punto no está dado de baja".into()
            }));
        }
        repo::cambiar_estado(&mut tx, punto_id, baja, motivo.as_deref(), actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PUNTOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(punto_id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": actual.estado }))
                .con_despues(json!({
                    "estado": if baja { "baja" } else { "alta" },
                    "motivo": motivo,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Elimina definitivamente un punto dado de baja, con su horario
    /// (permiso `puntos.puntos_eliminar`; PI-98, P-08).
    ///
    /// La solicitud de la que salió y su dirección se conservan en terceros. La ficha eliminada
    /// queda copiada en la auditoría (RNF-08).
    pub async fn eliminar_punto(&self, actor: &Sujeto, punto_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::PUNTOS_ELIMINAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(punto_id),
                json!({ "cambio": "eliminar" }),
                permiso::PUNTOS_ELIMINAR,
            )
            .await);
        }
        let actual = repo::punto_por_id(&mut tx, punto_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if actual.estado != EstadoPunto::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede eliminar un punto dado de baja".into(),
            ));
        }
        let horarios = turnos_de(repo::horarios_de(&mut tx, &[punto_id]).await?);
        let comision = importe_de(&actual)?;
        let mut antes = para_auditoria(&DatosPunto {
            nombre_comercio: &actual.nombre_comercio,
            documento_fiscal: &actual.documento_fiscal,
            persona_contacto: actual.persona_contacto.as_deref(),
            email: &actual.email,
            telefono: actual.telefono.as_deref(),
            capacidad_maxima: actual.capacidad_maxima,
            dias_custodia: actual.dias_custodia,
            comision,
        });
        antes["codigo"] = json!(actual.codigo);
        antes["solicitud"] = json!(actual.solicitud_id);
        antes["direccion_id"] = json!(actual.direccion_id);
        antes["usuario_id"] = json!(actual.usuario_id);
        antes["fecha_alta"] = json!(actual.fecha_alta.to_string());
        antes["fecha_baja"] = json!(actual.fecha_baja.map(|f| f.to_string()));
        antes["motivo_baja"] = json!(actual.motivo_baja);
        antes["horarios"] = horario_para_auditoria(&horarios);
        repo::eliminar_punto(&mut tx, punto_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PUNTOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(punto_id)
                .con_departamento(departamento)
                .con_antes(antes),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Completa la ficha con la dirección y el horario.
    async fn completar(
        &self,
        conexion: &mut sqlx::MySqlConnection,
        fila: FilaPunto,
    ) -> Resultado<Punto> {
        let direccion = terceros::interfaz::direccion(conexion, fila.direccion_id).await?;
        let horarios = turnos_de(repo::horarios_de(conexion, &[fila.id]).await?);
        ficha(fila, direccion, horarios)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_documento_se_enmascara_en_la_auditoria() {
        assert_eq!(enmascarar("B12345674"), "******674");
        assert_eq!(enmascarar("AB"), "AB");
    }

    #[test]
    fn cambios_vacios() {
        assert!(CambiosPunto::default().vacios());
        assert!(
            !CambiosPunto {
                horarios: Some(Vec::new()),
                ..Default::default()
            }
            .vacios()
        );
    }
}
