//! Cola única de solicitudes de colaboración (RF-98; RN-16, RN-20, RN-21; PI-89).
//!
//! - El correo de un remitente no registrado no se entrega: abre una solicitud. Mientras está
//!   pendiente, lo que vuelva a escribir se añade a su conversación (una pendiente por
//!   remitente).
//! - Consultan la cola quienes tienen `terceros.solicitudes_ver` y la resuelven quienes tienen
//!   `terceros.solicitudes_resolver`: administración, los jefes de departamento y el
//!   superadministrador. Pueden responder al solicitante dentro de la solicitud.
//! - Aceptar una solicitud da de alta al remitente como empresa cliente o como proveedor, con lo
//!   que pasa a ser colaborador validado (PI-114) y los trabajadores ya pueden escribirle
//!   (RF-95). Rechazarla exige un motivo. Siempre lo decide una persona (RN-16).
//!
//! El resultado queda escrito en la conversación; el aviso al solicitante saldrá por el módulo
//! de notificaciones cuando exista. Las solicitudes de puntos de recogida se aceptan desde el
//! módulo `puntos`, que da de alta el punto en la misma operación (RN-13; ver [`crate::interfaz`]).

use chrono::{DateTime, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::clientes::{DatosDireccion, enmascarar};
use crate::dominio;
use crate::repositorio::{
    self as repo, DatosCliente, DatosProveedor, DatosSolicitudDeCorreo, FilaSolicitud,
    FiltroSolicitudes,
};
use crate::servicio::{Pagina, ServicioTerceros, denegar, validar_paginacion};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "terceros_solicitud";
const PENDIENTE: &str = "pendiente";
/// Departamento que figura en la auditoría de las solicitudes.
const DEPARTAMENTO_SOLICITUDES: &str = "ADM";
/// Lo que se escribe al solicitante al aceptar su solicitud como cliente o proveedor.
pub const MENSAJE_ACEPTADA: &str =
    "Tu solicitud ha sido aceptada. Ya puedes escribir a los trabajadores de amaSón.";
/// Lo que se escribe al solicitante al aceptarlo como punto de recogida.
pub const MENSAJE_ACEPTADA_PUNTO: &str = "Tu solicitud ha sido aceptada: ya eres punto de recogida de amaSón y puedes escribir a \
     nuestros trabajadores.";

/// Lo que se escribe al solicitante al rechazar su solicitud.
pub fn mensaje_de_rechazo(motivo: &str) -> String {
    format!(
        "Tu solicitud no ha sido aceptada. Motivo: {}",
        motivo.trim()
    )
}

/// Longitud máxima del texto de un correo recibido o de una respuesta.
const MAXIMO_TEXTO: usize = 10_000;
/// Mensajes que un solicitante puede añadir a su solicitud mientras está pendiente.
const MAXIMO_MENSAJES_DEL_SOLICITANTE: u64 = 20;

/// Correo que un remitente no registrado ha escrito a un trabajador.
#[derive(Debug, Clone)]
pub struct CorreoDeNoRegistrado<'a> {
    pub nombre: &'a str,
    pub email: &'a str,
    pub telefono: Option<&'a str>,
    /// Trabajador al que escribió, si existe.
    pub destinatario_usuario_id: Option<u64>,
    pub destinatario_email: &'a str,
    pub asunto: &'a str,
    pub texto: &'a str,
}

/// Estado de una solicitud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoSolicitud {
    Pendiente,
    Aprobada,
    Rechazada,
}

impl EstadoSolicitud {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoSolicitud::Pendiente => "pendiente",
            EstadoSolicitud::Aprobada => "aprobada",
            EstadoSolicitud::Rechazada => "rechazada",
        }
    }
}

/// Qué se concede al aceptar una solicitud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoSolicitud {
    /// Empresa que usa los servicios de amaSón.
    Cliente,
    /// Empresa que vende sus productos a través de amaSón.
    Proveedor,
    /// Comercio que quiere ser punto de recogida o entrega.
    PuntoRecogida,
}

impl TipoSolicitud {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoSolicitud::Cliente => "cliente",
            TipoSolicitud::Proveedor => "proveedor",
            TipoSolicitud::PuntoRecogida => "punto_recogida",
        }
    }
}

/// Filtros y página de la cola.
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub estado: Option<EstadoSolicitud>,
    /// Texto contenido en el nombre, el correo o el asunto.
    pub buscar: Option<&'a str>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListado<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            estado: None,
            buscar: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Mensaje de la conversación de una solicitud.
#[derive(Debug, Clone)]
pub struct MensajeDeSolicitud {
    /// `solicitante` o `amason`.
    pub autor: String,
    /// Trabajador que respondió.
    pub autor_usuario_id: Option<u64>,
    pub texto: String,
    pub momento: DateTime<Utc>,
}

/// Solicitud de colaboración.
#[derive(Debug, Clone)]
pub struct Solicitud {
    pub id: u64,
    /// `correo` o `alta`.
    pub origen: String,
    /// `cliente`, `proveedor` o `punto_recogida`, cuando ya se ha decidido.
    pub tipo: Option<String>,
    pub nombre: String,
    pub email: String,
    pub telefono: Option<String>,
    /// Buzón al que escribió.
    pub destinatario_email: Option<String>,
    pub asunto: Option<String>,
    /// Texto del correo; en los listados no viene.
    pub texto: Option<String>,
    pub estado: String,
    pub motivo_resolucion: Option<String>,
    pub revisada_por: Option<u64>,
    pub revisada_en: Option<DateTime<Utc>>,
    pub recibida_en: DateTime<Utc>,
    /// Conversación; en los listados va vacía.
    pub mensajes: Vec<MensajeDeSolicitud>,
    /// Datos que trae una solicitud de alta como cliente (PI-68); en los listados no vienen.
    pub alta_cliente: Option<crate::alta_clientes::DatosDeAltaCliente>,
}

fn solicitud_de(f: FilaSolicitud, entera: bool) -> Solicitud {
    Solicitud {
        id: f.id,
        origen: f.origen,
        tipo: f.tipo,
        nombre: f.nombre,
        email: f.email,
        telefono: f.telefono,
        destinatario_email: f.destinatario_email,
        asunto: f.asunto,
        texto: if entera { f.texto } else { None },
        estado: f.estado,
        motivo_resolucion: f.motivo_resolucion,
        revisada_por: f.revisada_por,
        revisada_en: f.revisada_en,
        recibida_en: f.creado_en,
        mensajes: Vec::new(),
        alta_cliente: None,
    }
}

/// Datos con los que se acepta una solicitud y se da de alta al colaborador.
#[derive(Debug, Clone)]
pub struct Aprobacion<'a> {
    pub tipo: TipoSolicitud,
    /// Razón social; si no se indica, el nombre con el que escribió.
    pub nombre: Option<&'a str>,
    /// CIF, o DNI o NIE si es un autónomo.
    pub documento_fiscal: &'a str,
    /// Si no se indica, el teléfono que dio al escribir.
    pub telefono: Option<&'a str>,
    /// Domicilio o dirección de facturación.
    pub direccion: DatosDireccion<'a>,
    /// Criterio aplicado.
    pub motivo: Option<&'a str>,
}

/// Ficha creada al aceptar una solicitud.
#[derive(Debug, Clone)]
pub struct Alta {
    /// `cliente` o `proveedor`.
    pub tipo: &'static str,
    pub ficha_id: u64,
    /// Código de la ficha (`CLI-000123` o `PRV-000045`).
    pub codigo: String,
}

fn texto_largo(campo: &'static str, valor: &str) -> Resultado<String> {
    let t = valor.trim();
    if t.is_empty() {
        return Err(ErrorNucleo::validacion(campo, "no puede ir vacío"));
    }
    if t.chars().count() > MAXIMO_TEXTO {
        return Err(ErrorNucleo::validacion(
            campo,
            format!("admite hasta {MAXIMO_TEXTO} caracteres"),
        ));
    }
    Ok(t.to_string())
}

fn sin_permiso(permiso: &str) -> ErrorNucleo {
    ErrorNucleo::Prohibido {
        permiso: permiso.to_string(),
    }
}

impl ServicioTerceros {
    /// Registra el correo de un remitente no registrado como solicitud de colaboración (RF-98).
    ///
    /// Si el remitente ya tiene una solicitud pendiente, el correo se añade a su conversación.
    /// Devuelve el identificador de la solicitud. No comprueba permisos: lo llama el correo
    /// cuando recibe un mensaje de fuera.
    pub async fn recibir_correo_de_no_registrado(
        &self,
        correo: &CorreoDeNoRegistrado<'_>,
    ) -> Resultado<u64> {
        let nombre = dominio::texto("nombre", correo.nombre, 150)?;
        let email = dominio::email(correo.email)?;
        let telefono = match correo.telefono.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => Some(dominio::telefono(t)?),
            None => None,
        };
        let asunto = correo.asunto.trim();
        if asunto.chars().count() > 255 {
            return Err(ErrorNucleo::validacion(
                "asunto",
                "admite hasta 255 caracteres",
            ));
        }
        let texto = texto_largo("texto", correo.texto)?;

        let mut tx = self.pool.begin().await?;
        let pendiente = match repo::solicitud_pendiente_de(&mut tx, &email).await? {
            Some(id) => Some(id),
            None => {
                let nueva = repo::crear_solicitud_de_correo(
                    &mut tx,
                    &DatosSolicitudDeCorreo {
                        nombre: &nombre,
                        email: &email,
                        telefono: telefono.as_deref(),
                        destinatario_usuario_id: correo.destinatario_usuario_id,
                        destinatario_email: correo.destinatario_email,
                        asunto,
                        texto: &texto,
                    },
                )
                .await?;
                match nueva {
                    Some(id) => {
                        let departamento =
                            interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_SOLICITUDES).await?;
                        auditoria::registrar(
                            &mut tx,
                            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                                .con_entidad_id(id)
                                .con_departamento(departamento)
                                .con_despues(json!({ "origen": "correo", "email": email })),
                        )
                        .await?;
                        tx.commit().await?;
                        return Ok(id);
                    }
                    // Otra petición del mismo remitente la ha abierto a la vez.
                    None => repo::solicitud_pendiente_de(&mut tx, &email).await?,
                }
            }
        };
        let id = pendiente.ok_or_else(|| {
            ErrorNucleo::Conflicto("no se ha podido registrar el correo; inténtalo de nuevo".into())
        })?;
        if repo::contar_mensajes_del_solicitante(&mut tx, id).await?
            >= MAXIMO_MENSAJES_DEL_SOLICITANTE
        {
            return Err(ErrorNucleo::Conflicto(
                "ya tenemos tu solicitud; espera a que la revisemos".into(),
            ));
        }
        let mensaje = if asunto.is_empty() {
            texto
        } else {
            format!("{asunto}\n\n{texto}")
        };
        repo::crear_mensaje_de_solicitud(&mut tx, id, None, &mensaje).await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Lista la cola de solicitudes, de la más reciente a la más antigua
    /// (permiso `terceros.solicitudes_ver`).
    pub async fn listar_solicitudes(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<Solicitud>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_SOLICITUDES)?;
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
        if !matriz.puede(actor, permiso::SOLICITUDES_VER, None) {
            return Err(sin_permiso(permiso::SOLICITUDES_VER));
        }
        let (filas, total) = repo::listar_solicitudes(
            &mut conexion,
            &FiltroSolicitudes {
                orden,
                estado: filtro.estado.map(EstadoSolicitud::como_texto),
                buscar,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: filas.into_iter().map(|f| solicitud_de(f, false)).collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Devuelve una solicitud con el correo recibido y su conversación
    /// (permiso `terceros.solicitudes_ver`).
    pub async fn consultar_solicitud(&self, actor: &Sujeto, id: u64) -> Resultado<Solicitud> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::SOLICITUDES_VER, None) {
            return Err(sin_permiso(permiso::SOLICITUDES_VER));
        }
        let fila = repo::solicitud_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("solicitud".into()))?;
        let alta_cliente = Self::datos_de_alta_cliente(&mut conexion, &fila).await?;
        let mut solicitud = solicitud_de(fila, true);
        solicitud.alta_cliente = alta_cliente;
        solicitud.mensajes = repo::mensajes_de_solicitud(&mut conexion, id)
            .await?
            .into_iter()
            .map(|m| MensajeDeSolicitud {
                autor: m.autor,
                autor_usuario_id: m.autor_usuario_id,
                texto: m.texto,
                momento: m.momento,
            })
            .collect();
        Ok(solicitud)
    }

    /// Responde al solicitante dentro de una solicitud pendiente
    /// (permiso `terceros.solicitudes_resolver`).
    pub async fn responder_solicitud(&self, actor: &Sujeto, id: u64, texto: &str) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::SOLICITUDES_RESOLVER, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "responder" }),
                permiso::SOLICITUDES_RESOLVER,
            )
            .await);
        }
        let texto = texto_largo("texto", texto)?;
        self.pendiente(&mut tx, id).await?;
        repo::crear_mensaje_de_solicitud(&mut tx, id, Some(actor.usuario_id), &texto).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Rechaza una solicitud pendiente, con su motivo (permiso `terceros.solicitudes_resolver`).
    pub async fn rechazar_solicitud(&self, actor: &Sujeto, id: u64, motivo: &str) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::SOLICITUDES_RESOLVER, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "rechazar" }),
                permiso::SOLICITUDES_RESOLVER,
            )
            .await);
        }
        let motivo = dominio::texto("motivo", motivo, 500)?;
        self.pendiente(&mut tx, id).await?;
        repo::resolver_solicitud(
            &mut tx,
            id,
            EstadoSolicitud::Rechazada.como_texto(),
            None,
            Some(&motivo),
            actor.usuario_id,
        )
        .await?;
        repo::olvidar_clave_de_solicitud(&mut tx, id).await?;
        repo::crear_mensaje_de_solicitud(
            &mut tx,
            id,
            Some(actor.usuario_id),
            &mensaje_de_rechazo(&motivo),
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_SOLICITUDES).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": PENDIENTE }))
                .con_despues(json!({ "estado": "rechazada", "motivo": motivo })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Acepta una solicitud pendiente y da de alta al remitente como empresa cliente o como
    /// proveedor (permiso `terceros.solicitudes_resolver`).
    ///
    /// La ficha lleva el correo con el que escribió. Desde ese momento es un colaborador
    /// validado (PI-114).
    pub async fn aprobar_solicitud(
        &self,
        actor: &Sujeto,
        id: u64,
        aprobacion: &Aprobacion<'_>,
    ) -> Resultado<Alta> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::SOLICITUDES_RESOLVER, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "aprobar" }),
                permiso::SOLICITUDES_RESOLVER,
            )
            .await);
        }
        if aprobacion.tipo == TipoSolicitud::PuntoRecogida {
            return Err(ErrorNucleo::Conflicto(
                "los puntos de recogida se aceptan desde el módulo de puntos de recogida".into(),
            ));
        }
        let solicitud = self.pendiente(&mut tx, id).await?;
        if solicitud.origen == "alta" && solicitud.tipo.as_deref() == Some("cliente") {
            return Err(ErrorNucleo::Conflicto(
                "es una solicitud de alta como cliente: acéptala con «Aceptar alta», que crea \
                 también su cuenta"
                    .into(),
            ));
        }
        let nombre = dominio::texto(
            "nombre",
            aprobacion.nombre.unwrap_or(&solicitud.nombre),
            150,
        )?;
        let documento = dominio::documento_fiscal(aprobacion.documento_fiscal)?;
        let telefono = match aprobacion.telefono.or(solicitud.telefono.as_deref()) {
            Some(t) => dominio::telefono(t)?,
            None => {
                return Err(ErrorNucleo::validacion(
                    "telefono",
                    "la solicitud no trae teléfono: indícalo",
                ));
            }
        };
        let direccion = aprobacion.direccion.comprobar()?;
        let motivo = match aprobacion.motivo.map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => Some(dominio::texto("motivo", m, 500)?),
            None => None,
        };

        let (tipo, entidad_ficha, ficha_id, codigo) = match aprobacion.tipo {
            TipoSolicitud::Proveedor => {
                if let Some(campo) =
                    repo::duplicado_de_proveedor(&mut tx, &documento, &solicitud.email, None)
                        .await?
                {
                    return Err(ErrorNucleo::Conflicto(format!(
                        "ya existe un proveedor con ese {}",
                        if campo == "email" {
                            "correo"
                        } else {
                            "documento fiscal"
                        }
                    )));
                }
                let direccion_id =
                    repo::crear_direccion(&mut tx, &direccion, actor.usuario_id).await?;
                let (ficha_id, codigo) = repo::crear_proveedor(
                    &mut tx,
                    &DatosProveedor {
                        razon_social: &nombre,
                        documento_fiscal: &documento,
                        email: &solicitud.email,
                        telefono: &telefono,
                        condiciones: None,
                    },
                    direccion_id,
                    actor.usuario_id,
                )
                .await?;
                ("proveedor", "terceros_proveedor", ficha_id, codigo)
            }
            _ => {
                if let Some(campo) =
                    repo::duplicado_de_cliente(&mut tx, &documento, &solicitud.email, None).await?
                {
                    return Err(ErrorNucleo::Conflicto(format!(
                        "ya existe un cliente con ese {}",
                        if campo == "email" {
                            "correo"
                        } else {
                            "documento fiscal"
                        }
                    )));
                }
                let (ficha_id, codigo) = repo::crear_cliente(
                    &mut tx,
                    "empresa",
                    &DatosCliente {
                        nombre: &nombre,
                        apellidos: None,
                        documento_fiscal: &documento,
                        email: &solicitud.email,
                        telefono: &telefono,
                        es_comercial: true,
                        es_logistico: false,
                    },
                    actor.usuario_id,
                )
                .await?;
                repo::crear_direccion_de_facturacion(
                    &mut tx,
                    ficha_id,
                    &direccion,
                    actor.usuario_id,
                )
                .await?;
                ("cliente", "terceros_cliente", ficha_id, codigo)
            }
        };

        repo::resolver_solicitud(
            &mut tx,
            id,
            EstadoSolicitud::Aprobada.como_texto(),
            Some(tipo),
            motivo.as_deref(),
            actor.usuario_id,
        )
        .await?;
        repo::crear_mensaje_de_solicitud(&mut tx, id, Some(actor.usuario_id), MENSAJE_ACEPTADA)
            .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_SOLICITUDES).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, entidad_ficha)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(ficha_id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "codigo": codigo,
                    "nombre": nombre,
                    "documento_fiscal": enmascarar(&documento),
                    "email": solicitud.email,
                    "solicitud": id,
                })),
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": PENDIENTE }))
                .con_despues(json!({
                    "estado": "aprobada",
                    "tipo": tipo,
                    "ficha": codigo,
                    "motivo": motivo,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(Alta {
            tipo,
            ficha_id,
            codigo,
        })
    }

    /// Carga una solicitud bloqueada y comprueba que sigue pendiente.
    async fn pendiente(
        &self,
        conexion: &mut sqlx::MySqlConnection,
        id: u64,
    ) -> Resultado<FilaSolicitud> {
        let fila = repo::solicitud_por_id(conexion, id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("solicitud".into()))?;
        if fila.estado != PENDIENTE {
            return Err(ErrorNucleo::Conflicto(
                "la solicitud ya está resuelta".into(),
            ));
        }
        Ok(fila)
    }
}

#[cfg(test)]
mod pruebas {
    use super::{EstadoSolicitud, PENDIENTE};

    // T-TERC-A03. Las transiciones se comprueban por HTTP en terceros_casos_real.rs.
    #[test]
    fn rf98_los_estados_tienen_un_codigo_estable() {
        assert_eq!(PENDIENTE, "pendiente");
        assert_eq!(EstadoSolicitud::Pendiente.como_texto(), PENDIENTE);
        assert_eq!(EstadoSolicitud::Aprobada.como_texto(), "aprobada");
        assert_eq!(EstadoSolicitud::Rechazada.como_texto(), "rechazada");
    }
}
