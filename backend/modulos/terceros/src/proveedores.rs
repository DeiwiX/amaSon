//! Fichas de proveedores (RF-112; PI-97, PI-98).
//!
//! - Consultan, crean, modifican y dan de baja quienes tienen el permiso
//!   `terceros.proveedores_*` sobre compras, el departamento responsable de los proveedores
//!   (matriz de permisos).
//! - La ficha lleva razón social, documento fiscal, correo, teléfono, domicilio y, si se quiere,
//!   las condiciones comerciales. El documento fiscal y el correo no se repiten (PI-97).
//! - La baja conserva la ficha y admite un alta posterior (PI-98).
//!
//! La eliminación definitiva tiene su propio permiso y llega con su caso de uso. En la
//! auditoría, el documento fiscal aparece solo con sus tres últimos caracteres (provisional,
//! PI-112).

use chrono::NaiveDate;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};

use crate::clientes::{DatosDireccion, enmascarar};
use crate::dominio::{self, Direccion, EstadoFicha};
use crate::repositorio::{self as repo, DatosProveedor, FilaDireccion, FiltroProveedores};
use crate::servicio::{
    DEPARTAMENTO_PROVEEDORES, Pagina, ServicioTerceros, denegar, permitido, validar_paginacion,
};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "terceros_proveedor";
const ESTADO_BAJA: &str = "baja";
/// Longitud máxima de las condiciones comerciales.
const MAXIMO_CONDICIONES: usize = 5000;

/// Datos para dar de alta un proveedor.
#[derive(Debug, Clone)]
pub struct NuevoProveedor<'a> {
    pub razon_social: &'a str,
    /// CIF, o DNI o NIE si es un autónomo.
    pub documento_fiscal: &'a str,
    pub email: &'a str,
    pub telefono: &'a str,
    /// Domicilio.
    pub direccion: DatosDireccion<'a>,
    /// Condiciones comerciales, en texto libre.
    pub condiciones: Option<&'a str>,
}

/// Cambios en una ficha. Lo que va a `None` no se toca.
#[derive(Debug, Clone, Default)]
pub struct CambiosProveedor<'a> {
    pub razon_social: Option<&'a str>,
    pub documento_fiscal: Option<&'a str>,
    pub email: Option<&'a str>,
    pub telefono: Option<&'a str>,
    pub direccion: Option<DatosDireccion<'a>>,
    /// Una cadena vacía borra las condiciones.
    pub condiciones: Option<&'a str>,
}

/// Filtros y página del listado de proveedores.
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub estado: Option<EstadoFicha>,
    /// Texto contenido en la razón social, el correo, el código o el documento fiscal.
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
            buscar: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Proveedor tal como se muestra en los listados.
#[derive(Debug, Clone)]
pub struct ResumenProveedor {
    pub id: u64,
    pub codigo: String,
    pub razon_social: String,
    pub email: String,
    pub telefono: String,
    pub estado: String,
}

/// Ficha completa de un proveedor.
#[derive(Debug, Clone)]
pub struct Proveedor {
    pub id: u64,
    pub codigo: String,
    pub razon_social: String,
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: String,
    pub condiciones: Option<String>,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
    /// Domicilio.
    pub direccion: Option<Direccion>,
}

fn direccion_de(d: FilaDireccion) -> Direccion {
    Direccion {
        linea1: d.linea1,
        linea2: d.linea2,
        codigo_postal: d.codigo_postal,
        localidad: d.localidad,
        provincia: d.provincia,
        pais: d.pais,
    }
}

fn condiciones(texto: Option<&str>) -> Resultado<Option<String>> {
    match texto.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.chars().count() <= MAXIMO_CONDICIONES => Ok(Some(t.to_string())),
        Some(_) => Err(ErrorNucleo::validacion(
            "condiciones",
            format!("admiten hasta {MAXIMO_CONDICIONES} caracteres"),
        )),
    }
}

fn duplicado(campo: &'static str) -> ErrorNucleo {
    ErrorNucleo::Conflicto(match campo {
        "documento_fiscal" => "ya existe un proveedor con ese documento fiscal".into(),
        _ => "ya existe un proveedor con ese correo".into(),
    })
}

fn para_auditoria(d: &DatosProveedor<'_>, direccion: Option<&Direccion>) -> Value {
    json!({
        "razon_social": d.razon_social,
        "documento_fiscal": enmascarar(d.documento_fiscal),
        "email": d.email,
        "telefono": d.telefono,
        "condiciones": d.condiciones,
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
    /// Lista proveedores (permiso `terceros.proveedores_ver`).
    pub async fn listar_proveedores(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<ResumenProveedor>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_PROVEEDORES)?;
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
        if !permitido(
            &matriz,
            actor,
            permiso::PROVEEDORES_VER,
            DEPARTAMENTO_PROVEEDORES,
        ) {
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::PROVEEDORES_VER.to_string(),
            });
        }
        let (filas, total) = repo::listar_proveedores(
            &mut conexion,
            &FiltroProveedores {
                orden,
                estado: filtro.estado.map(EstadoFicha::como_texto),
                buscar,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: filas
                .into_iter()
                .map(|f| ResumenProveedor {
                    id: f.id,
                    codigo: f.codigo,
                    razon_social: f.razon_social,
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

    /// Devuelve la ficha completa de un proveedor (permiso `terceros.proveedores_ver`).
    pub async fn consultar_proveedor(
        &self,
        actor: &Sujeto,
        proveedor_id: u64,
    ) -> Resultado<Proveedor> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PROVEEDORES_VER,
            DEPARTAMENTO_PROVEEDORES,
        ) {
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::PROVEEDORES_VER.to_string(),
            });
        }
        let f = repo::proveedor_por_id(&mut conexion, proveedor_id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("proveedor".into()))?;
        let direccion = repo::direccion_por_id(&mut conexion, f.direccion_id).await?;
        // PI-94: el acceso a la ficha queda en la auditoría, sin copiar su contenido.
        let departamento =
            interfaz::id_de_departamento(&mut conexion, DEPARTAMENTO_PROVEEDORES).await?;
        auditoria::registrar(
            &mut conexion,
            &Apunte::new(CODIGO, Accion::Consulta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(proveedor_id)
                .con_departamento(departamento),
        )
        .await?;
        Ok(Proveedor {
            id: f.id,
            codigo: f.codigo,
            razon_social: f.razon_social,
            documento_fiscal: f.documento_fiscal,
            email: f.email,
            telefono: f.telefono,
            condiciones: f.condiciones,
            estado: f.estado,
            fecha_alta: f.fecha_alta,
            fecha_baja: f.fecha_baja,
            motivo_baja: f.motivo_baja,
            direccion: direccion.map(direccion_de),
        })
    }

    /// Da de alta un proveedor con su domicilio (permiso `terceros.proveedores_crear`).
    ///
    /// Devuelve su identificador y su código (`PRV-000045`).
    pub async fn crear_proveedor(
        &self,
        actor: &Sujeto,
        datos: &NuevoProveedor<'_>,
    ) -> Resultado<(u64, String)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PROVEEDORES_CREAR,
            DEPARTAMENTO_PROVEEDORES,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "cambio": "alta" }),
                permiso::PROVEEDORES_CREAR,
            )
            .await);
        }
        let razon_social = dominio::texto("razon_social", datos.razon_social, 150)?;
        let documento = dominio::documento_fiscal(datos.documento_fiscal)?;
        let email = dominio::email(datos.email)?;
        let telefono = dominio::telefono(datos.telefono)?;
        let direccion = datos.direccion.comprobar()?;
        let condiciones = condiciones(datos.condiciones)?;
        if let Some(campo) = repo::duplicado_de_proveedor(&mut tx, &documento, &email, None).await?
        {
            return Err(duplicado(campo));
        }
        let guardar = DatosProveedor {
            razon_social: &razon_social,
            documento_fiscal: &documento,
            email: &email,
            telefono: &telefono,
            condiciones: condiciones.as_deref(),
        };
        let direccion_id = repo::crear_direccion(&mut tx, &direccion, actor.usuario_id).await?;
        let (id, codigo) =
            repo::crear_proveedor(&mut tx, &guardar, direccion_id, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PROVEEDORES).await?;
        let mut despues = para_auditoria(&guardar, Some(&direccion));
        despues["codigo"] = json!(codigo);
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

    /// Modifica la ficha de un proveedor (permiso `terceros.proveedores_modificar`).
    ///
    /// El código no cambia. Si se envía una dirección, sustituye al domicilio.
    pub async fn modificar_proveedor(
        &self,
        actor: &Sujeto,
        proveedor_id: u64,
        cambios: &CambiosProveedor<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PROVEEDORES_MODIFICAR,
            DEPARTAMENTO_PROVEEDORES,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(proveedor_id),
                json!({ "cambio": "modificar" }),
                permiso::PROVEEDORES_MODIFICAR,
            )
            .await);
        }
        let sin_cambios = cambios.razon_social.is_none()
            && cambios.documento_fiscal.is_none()
            && cambios.email.is_none()
            && cambios.telefono.is_none()
            && cambios.direccion.is_none()
            && cambios.condiciones.is_none();
        if sin_cambios {
            return Err(ErrorNucleo::validacion(
                "razon_social",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::proveedor_por_id(&mut tx, proveedor_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("proveedor".into()))?;
        let razon_social = match cambios.razon_social {
            Some(r) => dominio::texto("razon_social", r, 150)?,
            None => actual.razon_social.clone(),
        };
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
        let nuevas_condiciones = match cambios.condiciones {
            Some(c) => condiciones(Some(c))?,
            None => actual.condiciones.clone(),
        };
        let direccion_nueva = cambios
            .direccion
            .as_ref()
            .map(DatosDireccion::comprobar)
            .transpose()?;
        if (documento != actual.documento_fiscal || email != actual.email)
            && let Some(campo) =
                repo::duplicado_de_proveedor(&mut tx, &documento, &email, Some(proveedor_id))
                    .await?
        {
            return Err(duplicado(campo));
        }

        let antes = DatosProveedor {
            razon_social: &actual.razon_social,
            documento_fiscal: &actual.documento_fiscal,
            email: &actual.email,
            telefono: &actual.telefono,
            condiciones: actual.condiciones.as_deref(),
        };
        let despues = DatosProveedor {
            razon_social: &razon_social,
            documento_fiscal: &documento,
            email: &email,
            telefono: &telefono,
            condiciones: nuevas_condiciones.as_deref(),
        };
        repo::modificar_proveedor(&mut tx, proveedor_id, &despues, actor.usuario_id).await?;
        let mut anterior = None;
        if let Some(nueva) = &direccion_nueva {
            anterior = repo::direccion_por_id(&mut tx, actual.direccion_id)
                .await?
                .map(direccion_de);
            repo::modificar_direccion(&mut tx, actual.direccion_id, nueva, actor.usuario_id)
                .await?;
        }
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PROVEEDORES).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(proveedor_id)
                .con_departamento(departamento)
                .con_antes(para_auditoria(&antes, anterior.as_ref()))
                .con_despues(para_auditoria(&despues, direccion_nueva.as_ref())),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja a un proveedor (permiso `terceros.proveedores_dar_baja`; PI-98).
    ///
    /// La ficha se conserva y se puede reactivar.
    pub async fn dar_de_baja_proveedor(
        &self,
        actor: &Sujeto,
        proveedor_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        self.cambiar_estado_proveedor(actor, proveedor_id, true, motivo)
            .await
    }

    /// Reactiva a un proveedor dado de baja (permiso `terceros.proveedores_dar_baja`; PI-98).
    pub async fn reactivar_proveedor(&self, actor: &Sujeto, proveedor_id: u64) -> Resultado<()> {
        self.cambiar_estado_proveedor(actor, proveedor_id, false, None)
            .await
    }

    async fn cambiar_estado_proveedor(
        &self,
        actor: &Sujeto,
        proveedor_id: u64,
        baja: bool,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let accion = if baja { Accion::Baja } else { Accion::Alta };
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PROVEEDORES_DAR_BAJA,
            DEPARTAMENTO_PROVEEDORES,
        ) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(proveedor_id),
                json!({ "cambio": if baja { "baja" } else { "reactivar" } }),
                permiso::PROVEEDORES_DAR_BAJA,
            )
            .await);
        }
        let motivo = match motivo.map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => Some(dominio::texto("motivo", m, 255)?),
            None => None,
        };
        let actual = repo::proveedor_por_id(&mut tx, proveedor_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("proveedor".into()))?;
        let esta_de_baja = actual.estado == ESTADO_BAJA;
        if baja == esta_de_baja {
            return Err(ErrorNucleo::Conflicto(if baja {
                "el proveedor ya está dado de baja".into()
            } else {
                "el proveedor no está dado de baja".into()
            }));
        }
        repo::cambiar_estado_proveedor(
            &mut tx,
            proveedor_id,
            baja,
            motivo.as_deref(),
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PROVEEDORES).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(proveedor_id)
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
