//! Solicitud de alta como cliente del portal (PI-68, precisión del 17 dic 2026; RN-21).
//!
//! El cliente no se registra él mismo: rellena un formulario público con sus datos, su dirección y
//! la contraseña que quiere usar, y la petición entra en la cola única de solicitudes (RF-98) con
//! origen `alta` y tipo `cliente`. Quien tiene `terceros.solicitudes_resolver` (administración,
//! jefatura o superadministración) la acepta o la rechaza; siempre lo decide una persona (RN-16).
//!
//! Al aceptarla se crean, en la misma transacción, la ficha de cliente (con su dirección de
//! facturación), la cuenta con el rol `CLIENTE` y el vínculo entre las dos, así que el cliente ya
//! puede entrar y comprar en el Marketplace (RF-142) o contratar envíos sin que nadie enlace nada
//! a mano. La contraseña solo se guarda como hash Argon2id (ADR-0009) y se borra al resolver.

use ident::contrasenas;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::clientes::{DatosDireccion, duplicado, enmascarar, nombre_y_apellidos};
use crate::dominio::{self, TipoCliente};
use crate::repositorio::{self as repo, DatosCliente, DatosSolicitudDeAlta};
use crate::servicio::{ServicioTerceros, denegar};
use crate::solicitudes::EstadoSolicitud;
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "terceros_solicitud";
const DEPARTAMENTO_SOLICITUDES: &str = "ADM";
/// Asunto con el que la solicitud aparece en la cola.
pub const ASUNTO: &str = "Solicitud de alta como cliente";
/// Lo que se escribe al solicitante al aceptar su alta.
pub const MENSAJE_ALTA_ACEPTADA: &str = "Tu solicitud de alta como cliente ha sido aceptada. Ya puedes entrar en amaSón con tu \
     correo y la contraseña que elegiste al pedir el alta.";
/// Longitud máxima del comentario que puede dejar el solicitante.
const MAXIMO_COMENTARIO: usize = 2_000;

/// Datos del formulario público «Solicitar alta como cliente».
#[derive(Debug, Clone)]
pub struct SolicitudDeAltaCliente<'a> {
    pub tipo: TipoCliente,
    /// Nombre, o razón social si es una empresa.
    pub nombre: &'a str,
    /// Obligatorios en particulares; las empresas no los llevan.
    pub apellidos: Option<&'a str>,
    /// DNI, NIE o CIF.
    pub documento_fiscal: &'a str,
    pub email: &'a str,
    pub telefono: &'a str,
    /// Dirección de facturación, que también se usa para los envíos.
    pub direccion: DatosDireccion<'a>,
    /// Contraseña con la que entrará cuando se acepte el alta.
    pub contrasena: &'a str,
    /// Lo que quiera contar a amaSón.
    pub comentario: Option<&'a str>,
}

/// Datos que trae una solicitud de alta como cliente, para que quien la revisa los vea.
#[derive(Debug, Clone)]
pub struct DatosDeAltaCliente {
    /// `particular` o `empresa`.
    pub tipo_cliente: String,
    pub apellidos: Option<String>,
    pub documento_fiscal: String,
    pub direccion: dominio::Direccion,
}

/// Ficha y cuenta creadas al aceptar una solicitud de alta.
#[derive(Debug, Clone)]
pub struct AltaDeCliente {
    pub ficha_id: u64,
    /// `CLI-000123`.
    pub codigo: String,
    pub usuario_id: u64,
}

fn tipo_de(texto: &str) -> TipoCliente {
    if texto == "empresa" {
        TipoCliente::Empresa
    } else {
        TipoCliente::Particular
    }
}

impl ServicioTerceros {
    /// Registra una solicitud de alta como cliente desde el formulario público, sin sesión.
    ///
    /// No crea ni la ficha ni la cuenta: solo deja la petición en la cola. Devuelve el
    /// identificador de la solicitud. Un mismo correo solo puede tener una solicitud pendiente, y
    /// no se admite si ya hay una cuenta o una ficha de cliente con ese correo o documento.
    pub async fn solicitar_alta_de_cliente(
        &self,
        datos: &SolicitudDeAltaCliente<'_>,
    ) -> Resultado<u64> {
        let (nombre, apellidos) = nombre_y_apellidos(
            datos.tipo == TipoCliente::Empresa,
            datos.nombre,
            datos.apellidos,
        )?;
        let documento = dominio::documento_fiscal(datos.documento_fiscal)?;
        let email = dominio::email(datos.email)?;
        let telefono = dominio::telefono(datos.telefono)?;
        let direccion = datos.direccion.comprobar()?;
        contrasenas::validar_politica(datos.contrasena, &email)?;
        let comentario = match datos.comentario.map(str::trim).filter(|c| !c.is_empty()) {
            Some(c) if c.chars().count() > MAXIMO_COMENTARIO => {
                return Err(ErrorNucleo::validacion(
                    "comentario",
                    format!("admite hasta {MAXIMO_COMENTARIO} caracteres"),
                ));
            }
            Some(c) => Some(c.to_string()),
            None => None,
        };
        // El hash se calcula antes de abrir la transacción: Argon2id tarda a propósito.
        let clave_hash = contrasenas::generar_hash_aparte(datos.contrasena).await?;

        let mut tx = self.pool.begin().await?;
        if interfaz::existe_cuenta(&mut tx, &email).await? {
            return Err(ErrorNucleo::Conflicto(
                "ya hay una cuenta con ese correo: entra con ella o pide a amaSón que te ayude"
                    .into(),
            ));
        }
        if let Some(campo) = repo::duplicado_de_cliente(&mut tx, &documento, &email, None).await? {
            return Err(ErrorNucleo::Conflicto(match campo {
                "documento_fiscal" => {
                    "ya hay un cliente con ese documento: pide a amaSón que te dé acceso".into()
                }
                _ => "ya hay un cliente con ese correo: pide a amaSón que te dé acceso".into(),
            }));
        }
        if repo::solicitud_pendiente_de(&mut tx, &email)
            .await?
            .is_some()
        {
            return Err(ErrorNucleo::Conflicto(
                "ya tenemos una solicitud con ese correo; espera a que la revisemos".into(),
            ));
        }
        // Sin sesión: la dirección la «crea» el propio solicitante, que aún no tiene cuenta.
        let direccion_id = repo::crear_direccion(&mut tx, &direccion, None).await?;
        let extra = json!({
            "tipo_cliente": datos.tipo.como_texto(),
            "apellidos": apellidos,
        });
        let id = repo::crear_solicitud_de_alta(
            &mut tx,
            &DatosSolicitudDeAlta {
                nombre: &nombre,
                documento_fiscal: &documento,
                email: &email,
                telefono: &telefono,
                direccion_id,
                datos: &extra,
                clave_hash: &clave_hash,
                asunto: ASUNTO,
                texto: comentario.as_deref(),
            },
        )
        .await?
        .ok_or_else(|| {
            ErrorNucleo::Conflicto(
                "ya tenemos una solicitud con ese correo; espera a que la revisemos".into(),
            )
        })?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_SOLICITUDES).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "origen": "alta",
                    "tipo": "cliente",
                    "tipo_cliente": datos.tipo.como_texto(),
                    "email": email,
                    "documento_fiscal": enmascarar(&documento),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Datos de alta que trae una solicitud, si es una solicitud de alta como cliente.
    pub(crate) async fn datos_de_alta_cliente(
        conexion: &mut sqlx::MySqlConnection,
        fila: &repo::FilaSolicitud,
    ) -> Resultado<Option<DatosDeAltaCliente>> {
        if fila.origen != "alta" || fila.tipo.as_deref() != Some("cliente") {
            return Ok(None);
        }
        let alta = repo::datos_de_alta(conexion, fila.id).await?;
        let extra: serde_json::Value = alta
            .datos
            .as_deref()
            .and_then(|d| serde_json::from_str(d).ok())
            .unwrap_or_default();
        let Some(direccion_id) = alta.direccion_id else {
            return Ok(None);
        };
        let Some(d) = repo::direccion_por_id(conexion, direccion_id).await? else {
            return Ok(None);
        };
        Ok(Some(DatosDeAltaCliente {
            tipo_cliente: extra["tipo_cliente"]
                .as_str()
                .unwrap_or("particular")
                .to_string(),
            apellidos: extra["apellidos"].as_str().map(str::to_string),
            documento_fiscal: fila.documento_fiscal.clone().unwrap_or_default(),
            direccion: dominio::Direccion {
                linea1: d.linea1,
                linea2: d.linea2,
                codigo_postal: d.codigo_postal,
                localidad: d.localidad,
                provincia: d.provincia,
                pais: d.pais,
            },
        }))
    }

    /// Acepta una solicitud de alta como cliente (permiso `terceros.solicitudes_resolver`).
    ///
    /// Crea la ficha de cliente con los datos de la solicitud, su cuenta con el rol `CLIENTE` y
    /// la contraseña que eligió, y las deja vinculadas. El cliente compra en la distribución y
    /// puede contratar envíos (comercial y logístico).
    pub async fn aprobar_alta_de_cliente(
        &self,
        actor: &Sujeto,
        id: u64,
        motivo: Option<&str>,
    ) -> Resultado<AltaDeCliente> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::SOLICITUDES_RESOLVER, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "aprobar_alta_cliente" }),
                permiso::SOLICITUDES_RESOLVER,
            )
            .await);
        }
        let solicitud = repo::solicitud_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("solicitud".into()))?;
        if solicitud.estado != EstadoSolicitud::Pendiente.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "la solicitud ya está resuelta".into(),
            ));
        }
        let Some(alta) = Self::datos_de_alta_cliente(&mut tx, &solicitud).await? else {
            return Err(ErrorNucleo::Conflicto(
                "no es una solicitud de alta como cliente: acéptala como colaborador".into(),
            ));
        };
        let Some(clave_hash) = repo::datos_de_alta(&mut tx, id).await?.cuenta_clave_hash else {
            return Err(ErrorNucleo::Conflicto(
                "la solicitud no guarda la contraseña del cliente; recházala y que la pida de nuevo"
                    .into(),
            ));
        };
        let motivo = match motivo.map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => Some(dominio::texto("motivo", m, 500)?),
            None => None,
        };
        let documento = alta.documento_fiscal.clone();
        let telefono = solicitud.telefono.clone().unwrap_or_default();
        if let Some(campo) =
            repo::duplicado_de_cliente(&mut tx, &documento, &solicitud.email, None).await?
        {
            return Err(duplicado(campo));
        }
        let tipo = tipo_de(&alta.tipo_cliente);
        let guardar = DatosCliente {
            nombre: &solicitud.nombre,
            apellidos: alta.apellidos.as_deref(),
            documento_fiscal: &documento,
            email: &solicitud.email,
            telefono: &telefono,
            es_comercial: true,
            es_logistico: true,
        };
        let (ficha_id, codigo) =
            repo::crear_cliente(&mut tx, tipo.como_texto(), &guardar, actor.usuario_id).await?;
        repo::crear_direccion_de_facturacion(&mut tx, ficha_id, &alta.direccion, actor.usuario_id)
            .await?;
        let nombre_visible = match &alta.apellidos {
            Some(a) => format!("{} {a}", solicitud.nombre),
            None => solicitud.nombre.clone(),
        };
        let usuario_id = interfaz::crear_cuenta_de_cliente(
            &mut tx,
            &solicitud.email,
            &nombre_visible,
            &clave_hash,
            actor.usuario_id,
        )
        .await?;
        repo::vincular_cuenta_de_cliente(&mut tx, ficha_id, usuario_id, actor.usuario_id).await?;
        repo::resolver_solicitud(
            &mut tx,
            id,
            EstadoSolicitud::Aprobada.como_texto(),
            Some("cliente"),
            motivo.as_deref(),
            actor.usuario_id,
        )
        .await?;
        repo::olvidar_clave_de_solicitud(&mut tx, id).await?;
        repo::crear_mensaje_de_solicitud(
            &mut tx,
            id,
            Some(actor.usuario_id),
            MENSAJE_ALTA_ACEPTADA,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_SOLICITUDES).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, "terceros_cliente")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(ficha_id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "codigo": codigo,
                    "tipo": tipo.como_texto(),
                    "email": solicitud.email,
                    "documento_fiscal": enmascarar(&documento),
                    "usuario_id": usuario_id,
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
                .con_antes(json!({ "estado": "pendiente" }))
                .con_despues(json!({
                    "estado": "aprobada",
                    "tipo": "cliente",
                    "ficha": codigo,
                    "cuenta": usuario_id,
                    "motivo": motivo,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(AltaDeCliente {
            ficha_id,
            codigo,
            usuario_id,
        })
    }
}
