//! Fichas de clientes (RF-03; PI-02, PI-97, PI-98).
//!
//! - Consultan, crean, modifican y dan de baja quienes tienen el permiso `terceros.clientes_*`
//!   sobre ventas, el departamento responsable de los clientes (matriz de permisos).
//! - La ficha lleva los datos de PI-02: nombre, apellidos, documento fiscal, correo, teléfono y
//!   dirección. El documento fiscal y el correo no se repiten (PI-97).
//! - La baja conserva la ficha y admite un alta posterior (PI-98).
//!
//! Las condiciones de facturación y de pago, la foto y la eliminación definitiva tienen sus
//! propios permisos y llegan con sus casos de uso.
//!
//! En la auditoría, el documento fiscal aparece solo con sus tres últimos caracteres
//! (provisional, PI-112).

use chrono::NaiveDate;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};

use crate::dominio::{self, Direccion, EstadoFicha, TipoCliente};
use crate::repositorio::{self as repo, DatosCliente, FilaCliente, FilaDireccion, FiltroClientes};
use crate::servicio::{
    DEPARTAMENTO_CLIENTES, Pagina, ServicioTerceros, denegar, permitido, validar_paginacion,
};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "terceros_cliente";
const ESTADO_BAJA: &str = "baja";

/// Dirección que se recibe para una ficha.
#[derive(Debug, Clone)]
pub struct DatosDireccion<'a> {
    /// Calle y número.
    pub linea1: &'a str,
    /// Piso, puerta...
    pub linea2: Option<&'a str>,
    pub codigo_postal: &'a str,
    pub localidad: &'a str,
    pub provincia: &'a str,
    /// Código ISO de dos letras; España si no se indica.
    pub pais: Option<&'a str>,
}

impl DatosDireccion<'_> {
    pub(crate) fn comprobar(&self) -> Resultado<Direccion> {
        dominio::direccion(
            self.linea1,
            self.linea2,
            self.codigo_postal,
            self.localidad,
            self.provincia,
            self.pais,
        )
    }
}

/// Datos para dar de alta un cliente.
#[derive(Debug, Clone)]
pub struct NuevoCliente<'a> {
    pub tipo: TipoCliente,
    /// Nombre, o razón social si es una empresa.
    pub nombre: &'a str,
    /// Obligatorios en particulares; las empresas no los llevan.
    pub apellidos: Option<&'a str>,
    /// DNI, NIE o CIF.
    pub documento_fiscal: &'a str,
    pub email: &'a str,
    pub telefono: &'a str,
    /// Dirección de facturación.
    pub direccion: DatosDireccion<'a>,
    /// Compra en la distribución. Por defecto, sí.
    pub es_comercial: Option<bool>,
    /// Contrata envíos. Por defecto, no.
    pub es_logistico: Option<bool>,
}

/// Cambios en una ficha. Lo que va a `None` no se toca.
#[derive(Debug, Clone, Default)]
pub struct CambiosCliente<'a> {
    pub nombre: Option<&'a str>,
    pub apellidos: Option<&'a str>,
    pub documento_fiscal: Option<&'a str>,
    pub email: Option<&'a str>,
    pub telefono: Option<&'a str>,
    pub direccion: Option<DatosDireccion<'a>>,
    pub es_comercial: Option<bool>,
    pub es_logistico: Option<bool>,
}

/// Filtros y página del listado de clientes.
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub estado: Option<EstadoFicha>,
    pub tipo: Option<TipoCliente>,
    /// Texto contenido en el nombre, los apellidos, el correo, el código o el documento fiscal.
    pub buscar: Option<&'a str>,
    /// Localidad de una dirección del cliente.
    pub poblacion: Option<&'a str>,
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
            tipo: None,
            buscar: None,
            poblacion: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Cliente tal como se muestra en los listados.
#[derive(Debug, Clone)]
pub struct ResumenCliente {
    pub id: u64,
    pub codigo: String,
    pub tipo: String,
    pub nombre: String,
    pub apellidos: Option<String>,
    pub email: String,
    pub telefono: String,
    pub estado: String,
}

/// Ficha completa de un cliente.
#[derive(Debug, Clone)]
pub struct Cliente {
    pub id: u64,
    pub codigo: String,
    pub tipo: String,
    pub nombre: String,
    pub apellidos: Option<String>,
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: String,
    pub es_comercial: bool,
    pub es_logistico: bool,
    /// Tiene cuenta en el portal.
    pub tiene_cuenta: bool,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
    /// Dirección de facturación.
    pub direccion: Option<Direccion>,
}

fn ficha(f: FilaCliente, d: Option<FilaDireccion>) -> Cliente {
    Cliente {
        id: f.id,
        codigo: f.codigo,
        tipo: f.tipo,
        nombre: f.nombre,
        apellidos: f.apellidos,
        documento_fiscal: f.documento_fiscal,
        email: f.email,
        telefono: f.telefono,
        es_comercial: f.es_comercial,
        es_logistico: f.es_logistico,
        tiene_cuenta: f.usuario_id.is_some(),
        estado: f.estado,
        fecha_alta: f.fecha_alta,
        fecha_baja: f.fecha_baja,
        motivo_baja: f.motivo_baja,
        direccion: d.map(|d| Direccion {
            linea1: d.linea1,
            linea2: d.linea2,
            codigo_postal: d.codigo_postal,
            localidad: d.localidad,
            provincia: d.provincia,
            pais: d.pais,
        }),
    }
}

/// Nombre y apellidos según la clase de cliente: obligatorios en particulares, sin apellidos en
/// empresas.
pub(crate) fn nombre_y_apellidos(
    es_empresa: bool,
    nombre: &str,
    apellidos: Option<&str>,
) -> Resultado<(String, Option<String>)> {
    let nombre = dominio::texto("nombre", nombre, 150)?;
    let apellidos = apellidos.map(str::trim).filter(|a| !a.is_empty());
    match (es_empresa, apellidos) {
        (true, Some(_)) => Err(ErrorNucleo::validacion(
            "apellidos",
            "una empresa no lleva apellidos",
        )),
        (true, None) => Ok((nombre, None)),
        (false, Some(a)) => Ok((nombre, Some(dominio::texto("apellidos", a, 150)?))),
        (false, None) => Err(ErrorNucleo::validacion(
            "apellidos",
            "son obligatorios en un particular",
        )),
    }
}

fn usos(es_comercial: bool, es_logistico: bool) -> Resultado<()> {
    if es_comercial || es_logistico {
        Ok(())
    } else {
        Err(ErrorNucleo::validacion(
            "es_comercial",
            "el cliente debe ser comercial, logístico o las dos cosas",
        ))
    }
}

pub(crate) fn duplicado(campo: &'static str) -> ErrorNucleo {
    ErrorNucleo::Conflicto(match campo {
        "documento_fiscal" => "ya existe un cliente con ese documento fiscal".into(),
        _ => "ya existe un cliente con ese correo".into(),
    })
}

/// Deja a la vista solo los tres últimos caracteres del documento fiscal.
pub(crate) fn enmascarar(documento: &str) -> String {
    let visibles = documento.len().saturating_sub(3);
    format!("{}{}", "*".repeat(visibles), &documento[visibles..])
}

fn para_auditoria(d: &DatosCliente<'_>, direccion: Option<&Direccion>) -> Value {
    json!({
        "nombre": d.nombre,
        "apellidos": d.apellidos,
        "documento_fiscal": enmascarar(d.documento_fiscal),
        "email": d.email,
        "telefono": d.telefono,
        "es_comercial": d.es_comercial,
        "es_logistico": d.es_logistico,
        "direccion": direccion.map(|x| json!({
            "linea1": x.linea1,
            "linea2": x.linea2,
            "codigo_postal": x.codigo_postal,
            "localidad": x.localidad,
            "provincia": x.provincia,
            "pais": x.pais,
        })),
    })
}

impl ServicioTerceros {
    /// Lista clientes (permiso `terceros.clientes_ver`).
    pub async fn listar_clientes(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<ResumenCliente>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_CLIENTES)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = filtro.buscar.map(str::trim).filter(|t| !t.is_empty());
        if buscar.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "buscar",
                "admite hasta 100 caracteres",
            ));
        }
        let poblacion = filtro.poblacion.map(str::trim).filter(|t| !t.is_empty());
        if poblacion.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "poblacion",
                "admite hasta 100 caracteres",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::CLIENTES_VER, DEPARTAMENTO_CLIENTES) {
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::CLIENTES_VER.to_string(),
            });
        }
        let (filas, total) = repo::listar_clientes(
            &mut conexion,
            &FiltroClientes {
                orden,
                estado: filtro.estado.map(EstadoFicha::como_texto),
                tipo: filtro.tipo.map(TipoCliente::como_texto),
                buscar,
                poblacion,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: filas
                .into_iter()
                .map(|f| ResumenCliente {
                    id: f.id,
                    codigo: f.codigo,
                    tipo: f.tipo,
                    nombre: f.nombre,
                    apellidos: f.apellidos,
                    email: f.email,
                    telefono: f.telefono,
                    estado: f.estado,
                })
                .collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Devuelve la ficha completa de un cliente (permiso `terceros.clientes_ver`). La consulta
    /// queda en la auditoría (PI-94).
    pub async fn consultar_cliente(&self, actor: &Sujeto, cliente_id: u64) -> Resultado<Cliente> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::CLIENTES_VER, DEPARTAMENTO_CLIENTES) {
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::CLIENTES_VER.to_string(),
            });
        }
        let fila = repo::cliente_por_id(&mut conexion, cliente_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("cliente".into()))?;
        let direccion = repo::direccion_de_facturacion(&mut conexion, cliente_id).await?;
        // PI-94: los accesos a datos personales quedan en la auditoría. Solo se apunta qué
        // ficha se abrió, no su contenido.
        let departamento =
            interfaz::id_de_departamento(&mut conexion, DEPARTAMENTO_CLIENTES).await?;
        auditoria::registrar(
            &mut conexion,
            &Apunte::new(CODIGO, Accion::Consulta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(cliente_id)
                .con_departamento(departamento),
        )
        .await?;
        Ok(ficha(fila, direccion))
    }

    /// Da de alta un cliente con su dirección de facturación (permiso `terceros.clientes_crear`).
    ///
    /// Devuelve su identificador y su código (`CLI-000123`).
    pub async fn crear_cliente(
        &self,
        actor: &Sujeto,
        datos: &NuevoCliente<'_>,
    ) -> Resultado<(u64, String)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::CLIENTES_CREAR,
            DEPARTAMENTO_CLIENTES,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "tipo": datos.tipo.como_texto() }),
                permiso::CLIENTES_CREAR,
            )
            .await);
        }
        let (nombre, apellidos) = nombre_y_apellidos(
            datos.tipo == TipoCliente::Empresa,
            datos.nombre,
            datos.apellidos,
        )?;
        let documento = dominio::documento_fiscal(datos.documento_fiscal)?;
        let email = dominio::email(datos.email)?;
        let telefono = dominio::telefono(datos.telefono)?;
        let direccion = datos.direccion.comprobar()?;
        let es_comercial = datos.es_comercial.unwrap_or(true);
        let es_logistico = datos.es_logistico.unwrap_or(false);
        usos(es_comercial, es_logistico)?;
        if let Some(campo) = repo::duplicado_de_cliente(&mut tx, &documento, &email, None).await? {
            return Err(duplicado(campo));
        }
        let guardar = DatosCliente {
            nombre: &nombre,
            apellidos: apellidos.as_deref(),
            documento_fiscal: &documento,
            email: &email,
            telefono: &telefono,
            es_comercial,
            es_logistico,
        };
        let (id, codigo) =
            repo::crear_cliente(&mut tx, datos.tipo.como_texto(), &guardar, actor.usuario_id)
                .await?;
        repo::crear_direccion_de_facturacion(&mut tx, id, &direccion, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_CLIENTES).await?;
        let mut despues = para_auditoria(&guardar, Some(&direccion));
        despues["codigo"] = json!(codigo);
        despues["tipo"] = json!(datos.tipo.como_texto());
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

    /// Modifica la ficha de un cliente (permiso `terceros.clientes_modificar`).
    ///
    /// La clase de cliente y el código no cambian. Si se envía una dirección, sustituye a la de
    /// facturación.
    pub async fn modificar_cliente(
        &self,
        actor: &Sujeto,
        cliente_id: u64,
        cambios: &CambiosCliente<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::CLIENTES_MODIFICAR,
            DEPARTAMENTO_CLIENTES,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(cliente_id),
                json!({ "cambio": "modificar" }),
                permiso::CLIENTES_MODIFICAR,
            )
            .await);
        }
        let sin_cambios = cambios.nombre.is_none()
            && cambios.apellidos.is_none()
            && cambios.documento_fiscal.is_none()
            && cambios.email.is_none()
            && cambios.telefono.is_none()
            && cambios.direccion.is_none()
            && cambios.es_comercial.is_none()
            && cambios.es_logistico.is_none();
        if sin_cambios {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::cliente_por_id_bloqueando(&mut tx, cliente_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("cliente".into()))?;
        let es_empresa = actual.tipo == TipoCliente::Empresa.como_texto();
        let (nombre, apellidos) = nombre_y_apellidos(
            es_empresa,
            cambios.nombre.unwrap_or(&actual.nombre),
            match cambios.apellidos {
                Some(a) => Some(a),
                None => actual.apellidos.as_deref(),
            },
        )?;
        let documento = match cambios.documento_fiscal {
            Some(d) => dominio::documento_fiscal(d)?,
            None => actual.documento_fiscal.clone(),
        };
        let email = match cambios.email {
            Some(e) => dominio::email(e)?,
            None => actual.email.clone(),
        };
        let telefono = match cambios.telefono {
            Some(t) => dominio::telefono(t)?,
            None => actual.telefono.clone(),
        };
        let es_comercial = cambios.es_comercial.unwrap_or(actual.es_comercial);
        let es_logistico = cambios.es_logistico.unwrap_or(actual.es_logistico);
        usos(es_comercial, es_logistico)?;
        let direccion_nueva = cambios
            .direccion
            .as_ref()
            .map(DatosDireccion::comprobar)
            .transpose()?;
        if (documento != actual.documento_fiscal || email != actual.email)
            && let Some(campo) =
                repo::duplicado_de_cliente(&mut tx, &documento, &email, Some(cliente_id)).await?
        {
            return Err(duplicado(campo));
        }

        let antes = DatosCliente {
            nombre: &actual.nombre,
            apellidos: actual.apellidos.as_deref(),
            documento_fiscal: &actual.documento_fiscal,
            email: &actual.email,
            telefono: &actual.telefono,
            es_comercial: actual.es_comercial,
            es_logistico: actual.es_logistico,
        };
        let despues = DatosCliente {
            nombre: &nombre,
            apellidos: apellidos.as_deref(),
            documento_fiscal: &documento,
            email: &email,
            telefono: &telefono,
            es_comercial,
            es_logistico,
        };
        repo::modificar_cliente(&mut tx, cliente_id, &despues, actor.usuario_id).await?;
        let direccion_anterior = repo::direccion_de_facturacion(&mut tx, cliente_id).await?;
        if let Some(nueva) = &direccion_nueva {
            match &direccion_anterior {
                Some(d) => {
                    repo::modificar_direccion(&mut tx, d.id, nueva, actor.usuario_id).await?
                }
                None => {
                    repo::crear_direccion_de_facturacion(
                        &mut tx,
                        cliente_id,
                        nueva,
                        actor.usuario_id,
                    )
                    .await?;
                }
            }
        }
        let anterior = direccion_anterior.map(|d| Direccion {
            linea1: d.linea1,
            linea2: d.linea2,
            codigo_postal: d.codigo_postal,
            localidad: d.localidad,
            provincia: d.provincia,
            pais: d.pais,
        });
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_CLIENTES).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(cliente_id)
                .con_departamento(departamento)
                .con_antes(para_auditoria(
                    &antes,
                    direccion_nueva.as_ref().and(anterior.as_ref()),
                ))
                .con_despues(para_auditoria(&despues, direccion_nueva.as_ref())),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja a un cliente (permiso `terceros.clientes_dar_baja`; PI-98).
    ///
    /// La ficha se conserva y se puede reactivar.
    pub async fn dar_de_baja_cliente(
        &self,
        actor: &Sujeto,
        cliente_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        self.cambiar_estado_cliente(actor, cliente_id, true, motivo)
            .await
    }

    /// Reactiva a un cliente dado de baja (permiso `terceros.clientes_dar_baja`; PI-98).
    pub async fn reactivar_cliente(&self, actor: &Sujeto, cliente_id: u64) -> Resultado<()> {
        self.cambiar_estado_cliente(actor, cliente_id, false, None)
            .await
    }

    async fn cambiar_estado_cliente(
        &self,
        actor: &Sujeto,
        cliente_id: u64,
        baja: bool,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let accion = if baja { Accion::Baja } else { Accion::Alta };
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::CLIENTES_DAR_BAJA,
            DEPARTAMENTO_CLIENTES,
        ) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(cliente_id),
                json!({ "cambio": if baja { "baja" } else { "reactivar" } }),
                permiso::CLIENTES_DAR_BAJA,
            )
            .await);
        }
        let motivo = match motivo.map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => Some(dominio::texto("motivo", m, 255)?),
            None => None,
        };
        let actual = repo::cliente_por_id_bloqueando(&mut tx, cliente_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("cliente".into()))?;
        let esta_de_baja = actual.estado == ESTADO_BAJA;
        if baja == esta_de_baja {
            return Err(ErrorNucleo::Conflicto(if baja {
                "el cliente ya está dado de baja".into()
            } else {
                "el cliente no está dado de baja".into()
            }));
        }
        repo::cambiar_estado_cliente(
            &mut tx,
            cliente_id,
            baja,
            motivo.as_deref(),
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_CLIENTES).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(cliente_id)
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
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_segun_la_clase_de_cliente() {
        assert!(nombre_y_apellidos(false, "Ana", Some("López")).is_ok());
        assert!(nombre_y_apellidos(false, "Ana", None).is_err());
        assert!(nombre_y_apellidos(false, "Ana", Some("  ")).is_err());
        assert!(nombre_y_apellidos(true, "Comercial Ejemplo, S. L.", None).is_ok());
        assert!(nombre_y_apellidos(true, "Comercial Ejemplo, S. L.", Some("López")).is_err());
        assert!(nombre_y_apellidos(true, " ", None).is_err());
    }

    #[test]
    fn el_documento_se_enmascara_en_la_auditoria() {
        assert_eq!(enmascarar("12345678Z"), "******78Z");
        assert_eq!(enmascarar("AB"), "AB");
    }
}
