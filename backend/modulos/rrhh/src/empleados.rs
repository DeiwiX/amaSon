//! Fichas de empleado (RF-04; RN-16; PI-03, PI-97, PI-98; P-05, P-08, P-18).
//!
//! - La ficha lleva los datos de un cliente (nombre, documento de identidad, contacto y
//!   dirección), más el departamento, el sector, el puesto y el estado alta/baja (PI-03). Si el
//!   empleado reparte, se indica su permiso de conducir (RN-01).
//! - Solo la gestiona quien tiene los permisos sensibles `rrhh.empleados_*` (administración,
//!   P-05, P-18). Cada consulta de una ficha queda en la auditoría, y el documento de identidad
//!   aparece en ella enmascarado (provisional, PI-112).
//! - La ficha puede enlazarse con la cuenta interna con la que el empleado entra en la
//!   aplicación (`ident`); son cosas distintas: dar de baja la ficha **no** cierra la cuenta
//!   (RN-16), que se da de baja aparte en «Gestión de cuentas».
//! - La baja conserva la ficha y admite reactivar (PI-98). Solo una ficha de baja se puede
//!   eliminar definitivamente, y no si tiene documentos archivados o asignaciones de vehículos.
//!
//! Todo lo deciden personas (RN-16): no hay altas, bajas ni cambios automáticos.

use chrono::NaiveDate;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use terceros::clientes::DatosDireccion;
use terceros::dominio::{self as reglas, Direccion};

use crate::dominio::{self, EstadoEmpleado};
use crate::repositorio::{self as repo, DatosEmpleado, FilaEmpleado, FiltroEmpleados};
use crate::servicio::{
    Departamentos, Pagina, ServicioRrhh, denegar, opcional, permitido, sin_permiso,
    validar_paginacion,
};
use crate::{CODIGO, permiso};

pub(crate) const ENTIDAD: &str = "rrhh_empleado";

/// Datos para dar de alta una ficha de empleado.
#[derive(Debug, Clone)]
pub struct NuevoEmpleado<'a> {
    pub nombre: &'a str,
    pub apellidos: &'a str,
    /// DNI o NIE, con su letra de control (PI-97).
    pub documento_identidad: &'a str,
    pub email_corporativo: &'a str,
    pub telefono: &'a str,
    pub direccion: DatosDireccion<'a>,
    /// Código del departamento (`ADM`, `LOG`…).
    pub departamento: &'a str,
    pub sector: Option<&'a str>,
    pub puesto: Option<&'a str>,
    pub es_repartidor: bool,
    /// Obligatorio si reparte (RN-01).
    pub permiso_conducir: Option<&'a str>,
    /// Cuenta interna con la que entra en la aplicación.
    pub usuario_id: Option<u64>,
}

/// Cambios en una ficha. Lo que va a `None` no se toca; un texto vacío en un dato opcional
/// (sector, puesto, permiso de conducir) lo borra. `usuario_id: Some(None)` desenlaza la cuenta.
#[derive(Debug, Clone, Default)]
pub struct CambiosEmpleado<'a> {
    pub nombre: Option<&'a str>,
    pub apellidos: Option<&'a str>,
    pub documento_identidad: Option<&'a str>,
    pub email_corporativo: Option<&'a str>,
    pub telefono: Option<&'a str>,
    pub direccion: Option<DatosDireccion<'a>>,
    pub departamento: Option<&'a str>,
    pub sector: Option<&'a str>,
    pub puesto: Option<&'a str>,
    pub es_repartidor: Option<bool>,
    pub permiso_conducir: Option<&'a str>,
    pub usuario_id: Option<Option<u64>>,
}

impl CambiosEmpleado<'_> {
    fn vacios(&self) -> bool {
        self.nombre.is_none()
            && self.apellidos.is_none()
            && self.documento_identidad.is_none()
            && self.email_corporativo.is_none()
            && self.telefono.is_none()
            && self.direccion.is_none()
            && self.departamento.is_none()
            && self.sector.is_none()
            && self.puesto.is_none()
            && self.es_repartidor.is_none()
            && self.permiso_conducir.is_none()
            && self.usuario_id.is_none()
    }
}

/// Filtros y página del listado de fichas.
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    /// Código del departamento.
    pub departamento: Option<&'a str>,
    pub estado: Option<EstadoEmpleado>,
    pub es_repartidor: Option<bool>,
    /// Solo la ficha enlazada a esta cuenta (para abrirla desde «Gestión de cuentas»).
    pub usuario_id: Option<u64>,
    /// Texto contenido en el código, el nombre, los apellidos, el correo o el puesto.
    pub buscar: Option<&'a str>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListado<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            departamento: None,
            estado: None,
            es_repartidor: None,
            usuario_id: None,
            buscar: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Ficha tal como se muestra en los listados: sin documento de identidad ni dirección.
#[derive(Debug, Clone)]
pub struct ResumenEmpleado {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub apellidos: String,
    pub email_corporativo: String,
    pub telefono: String,
    /// Código del departamento.
    pub departamento: String,
    pub departamento_nombre: String,
    pub sector: Option<String>,
    pub puesto: Option<String>,
    pub es_repartidor: bool,
    pub usuario_id: Option<u64>,
    pub estado: String,
}

/// Ficha completa de un empleado.
#[derive(Debug, Clone)]
pub struct Empleado {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub apellidos: String,
    pub documento_identidad: String,
    pub email_corporativo: String,
    pub telefono: String,
    pub direccion: Option<Direccion>,
    /// Código del departamento.
    pub departamento: String,
    pub departamento_nombre: String,
    pub sector: Option<String>,
    pub puesto: Option<String>,
    pub es_repartidor: bool,
    pub permiso_conducir: Option<String>,
    pub usuario_id: Option<u64>,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
}

pub(crate) fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("empleado".into())
}

fn duplicado(campo: &str) -> ErrorNucleo {
    ErrorNucleo::Conflicto(match campo {
        "documento_identidad" => "ya existe un empleado con ese documento de identidad".into(),
        "email_corporativo" => "ya existe un empleado con ese correo corporativo".into(),
        _ => "esa cuenta ya está enlazada a la ficha de otro empleado".into(),
    })
}

/// Documento de identidad de un empleado: DNI o NIE válido, nunca un CIF.
fn documento_identidad(texto: &str) -> Resultado<String> {
    let limpio = reglas::documento_fiscal(texto).map_err(|_| {
        ErrorNucleo::validacion(
            "documento_identidad",
            "debe ser un DNI o NIE válido, con su letra de control",
        )
    })?;
    let primero = limpio.chars().next().unwrap_or(' ');
    if primero.is_ascii_digit() || matches!(primero, 'X' | 'Y' | 'Z') {
        Ok(limpio)
    } else {
        Err(ErrorNucleo::validacion(
            "documento_identidad",
            "debe ser un DNI o NIE válido, con su letra de control",
        ))
    }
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

/// Comprueba que la cuenta existe, es interna y no está de baja.
async fn comprobar_cuenta(conexion: &mut sqlx::MySqlConnection, usuario_id: u64) -> Resultado<()> {
    match interfaz::trabajador_por_id(conexion, usuario_id).await? {
        Some(_) => Ok(()),
        None => Err(ErrorNucleo::validacion(
            "usuario_id",
            "no es una cuenta interna activa",
        )),
    }
}

/// Departamento de alta por su código.
fn departamento_de(departamentos: &Departamentos, codigo: &str) -> Resultado<u64> {
    departamentos
        .id_de_alta(codigo.trim())
        .ok_or_else(|| ErrorNucleo::validacion("departamento", "no es un departamento de alta"))
}

/// Datos de la ficha para la auditoría, con el documento enmascarado (PI-112).
fn para_auditoria(d: &DatosEmpleado<'_>, direccion: Option<&Direccion>) -> Value {
    json!({
        "nombre": d.nombre,
        "apellidos": d.apellidos,
        "documento_identidad": dominio::enmascarar(d.documento_identidad),
        "email_corporativo": d.email_corporativo,
        "telefono": d.telefono,
        "departamento_id": d.departamento_id,
        "sector": d.sector,
        "puesto": d.puesto,
        "es_repartidor": d.es_repartidor,
        "permiso_conducir": d.permiso_conducir,
        "usuario_id": d.usuario_id,
        "direccion": direccion.map(|d| json!({
            "linea1": d.linea1,
            "linea2": d.linea2,
            "codigo_postal": d.codigo_postal,
            "localidad": d.localidad,
            "provincia": d.provincia,
            "pais": d.pais,
        })),
    })
}

fn datos_de(f: &FilaEmpleado) -> DatosEmpleado<'_> {
    DatosEmpleado {
        nombre: &f.nombre,
        apellidos: &f.apellidos,
        documento_identidad: &f.documento_identidad,
        email_corporativo: &f.email_corporativo,
        telefono: &f.telefono,
        departamento_id: f.departamento_id,
        sector: f.sector.as_deref(),
        puesto: f.puesto.as_deref(),
        es_repartidor: f.es_repartidor,
        permiso_conducir: f.permiso_conducir.as_deref(),
        usuario_id: f.usuario_id,
    }
}

pub(crate) fn resumen(f: FilaEmpleado, departamentos: &Departamentos) -> ResumenEmpleado {
    ResumenEmpleado {
        departamento: departamentos
            .codigo(f.departamento_id)
            .unwrap_or_default()
            .to_string(),
        departamento_nombre: departamentos.nombre(f.departamento_id),
        id: f.id,
        codigo: f.codigo,
        nombre: f.nombre,
        apellidos: f.apellidos,
        email_corporativo: f.email_corporativo,
        telefono: f.telefono,
        sector: f.sector,
        puesto: f.puesto,
        es_repartidor: f.es_repartidor,
        usuario_id: f.usuario_id,
        estado: f.estado,
    }
}

pub(crate) fn ficha(
    f: FilaEmpleado,
    direccion: Option<Direccion>,
    departamentos: &Departamentos,
) -> Empleado {
    Empleado {
        departamento: departamentos
            .codigo(f.departamento_id)
            .unwrap_or_default()
            .to_string(),
        departamento_nombre: departamentos.nombre(f.departamento_id),
        id: f.id,
        codigo: f.codigo,
        nombre: f.nombre,
        apellidos: f.apellidos,
        documento_identidad: f.documento_identidad,
        email_corporativo: f.email_corporativo,
        telefono: f.telefono,
        direccion,
        sector: f.sector,
        puesto: f.puesto,
        es_repartidor: f.es_repartidor,
        permiso_conducir: f.permiso_conducir,
        usuario_id: f.usuario_id,
        estado: f.estado,
        fecha_alta: f.fecha_alta,
        fecha_baja: f.fecha_baja,
        motivo_baja: f.motivo_baja,
    }
}

/// Comprueba que quien reparte tiene permiso de conducir (RN-01) y lo devuelve limpio.
fn conducir(es_repartidor: bool, permiso: Option<&str>) -> Resultado<Option<String>> {
    let permiso = match permiso.map(str::trim).filter(|t| !t.is_empty()) {
        Some(p) => Some(dominio::permiso_conducir(p)?),
        None => None,
    };
    if es_repartidor && permiso.is_none() {
        return Err(ErrorNucleo::validacion(
            "permiso_conducir",
            "es obligatorio para un repartidor (RN-01)",
        ));
    }
    Ok(permiso)
}

impl ServicioRrhh {
    /// Lista las fichas de empleado (permiso sensible `rrhh.empleados_ver`). Quien lo tenga solo
    /// para su departamento ve solo las fichas de su departamento.
    pub async fn listar_empleados(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<ResumenEmpleado>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_EMPLEADOS)?;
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
        let alcance = matriz.alcance(actor, permiso::EMPLEADOS_VER);
        if alcance == ident::permisos::Alcance::Ninguno {
            return Err(sin_permiso(permiso::EMPLEADOS_VER));
        }
        let departamentos = Departamentos::leer(&mut conexion).await?;
        let mut ids = departamentos.ids_del_alcance(&alcance);
        if let Some(codigo) = filtro.departamento.map(str::trim).filter(|t| !t.is_empty()) {
            let Some(id) = departamentos.id_de_alta(codigo) else {
                return Err(ErrorNucleo::validacion(
                    "departamento",
                    "no es un departamento de alta",
                ));
            };
            ids = Some(match ids {
                None => vec![id],
                Some(v) => v.into_iter().filter(|d| *d == id).collect(),
            });
        }
        let (filas, total) = repo::listar_empleados(
            &mut conexion,
            &FiltroEmpleados {
                orden,
                departamentos: ids.as_deref(),
                estado: filtro.estado.map(EstadoEmpleado::como_texto),
                es_repartidor: filtro.es_repartidor,
                usuario_id: filtro.usuario_id,
                buscar,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: filas
                .into_iter()
                .map(|f| resumen(f, &departamentos))
                .collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Ficha completa de un empleado (permiso sensible `rrhh.empleados_ver`). La consulta queda
    /// en la auditoría (P-05).
    pub async fn consultar_empleado(
        &self,
        actor: &Sujeto,
        empleado_id: u64,
    ) -> Resultado<Empleado> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let fila = repo::empleado_por_id(&mut tx, empleado_id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::EMPLEADOS_VER,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(sin_permiso(permiso::EMPLEADOS_VER));
        }
        let direccion = terceros::interfaz::direccion(&mut tx, fila.direccion_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Consulta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(fila.id)
                .con_departamento(Some(fila.departamento_id)),
        )
        .await?;
        tx.commit().await?;
        Ok(ficha(fila, direccion, &departamentos))
    }

    /// Da de alta una ficha de empleado (permiso sensible `rrhh.empleados_crear`; RF-04).
    ///
    /// Devuelve su identificador y su código (`EMP-000012`).
    pub async fn crear_empleado(
        &self,
        actor: &Sujeto,
        datos: &NuevoEmpleado<'_>,
    ) -> Resultado<(u64, String)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        let codigo_dpto = datos.departamento.trim();
        if !permitido(
            &matriz,
            actor,
            permiso::EMPLEADOS_CREAR,
            Some(codigo_dpto).filter(|c| !c.is_empty()),
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "departamento": codigo_dpto }),
                permiso::EMPLEADOS_CREAR,
            )
            .await);
        }
        let departamento_id = departamento_de(&departamentos, codigo_dpto)?;
        let nombre = reglas::texto("nombre", datos.nombre, 100)?;
        let apellidos = reglas::texto("apellidos", datos.apellidos, 150)?;
        let documento = documento_identidad(datos.documento_identidad)?;
        let email = reglas::email(datos.email_corporativo).map_err(|_| {
            ErrorNucleo::validacion("email_corporativo", "debe ser una dirección de correo")
        })?;
        let telefono = reglas::telefono(datos.telefono)?;
        comprobar_direccion(&datos.direccion)?;
        let sector = opcional("sector", datos.sector, 80)?;
        let puesto = opcional("puesto", datos.puesto, 80)?;
        let permiso_conducir = conducir(datos.es_repartidor, datos.permiso_conducir)?;
        if let Some(usuario) = datos.usuario_id {
            comprobar_cuenta(&mut tx, usuario).await?;
        }
        if let Some(campo) =
            repo::duplicado(&mut tx, &documento, &email, datos.usuario_id, None).await?
        {
            return Err(duplicado(campo));
        }
        let guardar = DatosEmpleado {
            nombre: &nombre,
            apellidos: &apellidos,
            documento_identidad: &documento,
            email_corporativo: &email,
            telefono: &telefono,
            departamento_id,
            sector: sector.as_deref(),
            puesto: puesto.as_deref(),
            es_repartidor: datos.es_repartidor,
            permiso_conducir: permiso_conducir.as_deref(),
            usuario_id: datos.usuario_id,
        };
        let (direccion_id, direccion) =
            terceros::interfaz::crear_direccion(&mut tx, &datos.direccion, actor.usuario_id)
                .await?;
        let (id, codigo) =
            repo::crear_empleado(&mut tx, &guardar, direccion_id, actor.usuario_id).await?;
        let mut despues = para_auditoria(&guardar, Some(&direccion));
        despues["codigo"] = json!(codigo);
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(Some(departamento_id))
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok((id, codigo))
    }

    /// Modifica una ficha (permiso sensible `rrhh.empleados_modificar`). Si cambia de
    /// departamento, hace falta el permiso sobre los dos.
    pub async fn modificar_empleado(
        &self,
        actor: &Sujeto,
        empleado_id: u64,
        cambios: &CambiosEmpleado<'_>,
    ) -> Resultado<()> {
        if cambios.vacios() {
            return Err(ErrorNucleo::validacion(
                "cambios",
                "no hay nada que cambiar",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let fila = repo::empleado_por_id(&mut tx, empleado_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        let actual = departamentos
            .codigo(fila.departamento_id)
            .map(str::to_string);
        let nuevo = cambios.departamento.map(str::trim);
        let puede = permitido(
            &matriz,
            actor,
            permiso::EMPLEADOS_MODIFICAR,
            actual.as_deref(),
        ) && nuevo
            .is_none_or(|n| permitido(&matriz, actor, permiso::EMPLEADOS_MODIFICAR, Some(n)));
        if !puede {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(empleado_id),
                json!({ "departamento": nuevo }),
                permiso::EMPLEADOS_MODIFICAR,
            )
            .await);
        }
        if fila.estado == EstadoEmpleado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "la ficha está de baja: reactívala antes de modificarla".into(),
            ));
        }
        let nombre = match cambios.nombre {
            Some(t) => reglas::texto("nombre", t, 100)?,
            None => fila.nombre.clone(),
        };
        let apellidos = match cambios.apellidos {
            Some(t) => reglas::texto("apellidos", t, 150)?,
            None => fila.apellidos.clone(),
        };
        let documento = match cambios.documento_identidad {
            Some(t) => documento_identidad(t)?,
            None => fila.documento_identidad.clone(),
        };
        let email = match cambios.email_corporativo {
            Some(t) => reglas::email(t).map_err(|_| {
                ErrorNucleo::validacion("email_corporativo", "debe ser una dirección de correo")
            })?,
            None => fila.email_corporativo.clone(),
        };
        let telefono = match cambios.telefono {
            Some(t) => reglas::telefono(t)?,
            None => fila.telefono.clone(),
        };
        let departamento_id = match nuevo {
            Some(c) => departamento_de(&departamentos, c)?,
            None => fila.departamento_id,
        };
        let sector = match cambios.sector {
            Some(t) => opcional("sector", Some(t), 80)?,
            None => fila.sector.clone(),
        };
        let puesto = match cambios.puesto {
            Some(t) => opcional("puesto", Some(t), 80)?,
            None => fila.puesto.clone(),
        };
        let es_repartidor = cambios.es_repartidor.unwrap_or(fila.es_repartidor);
        let permiso_conducir = conducir(
            es_repartidor,
            cambios
                .permiso_conducir
                .or(fila.permiso_conducir.as_deref()),
        )?;
        let usuario_id = match cambios.usuario_id {
            Some(nueva) => nueva,
            None => fila.usuario_id,
        };
        if let Some(u) = usuario_id.filter(|u| Some(*u) != fila.usuario_id) {
            comprobar_cuenta(&mut tx, u).await?;
        }
        let direccion = match &cambios.direccion {
            Some(d) => Some(comprobar_direccion(d)?),
            None => None,
        };
        if let Some(campo) =
            repo::duplicado(&mut tx, &documento, &email, usuario_id, Some(empleado_id)).await?
        {
            return Err(duplicado(campo));
        }
        let guardar = DatosEmpleado {
            nombre: &nombre,
            apellidos: &apellidos,
            documento_identidad: &documento,
            email_corporativo: &email,
            telefono: &telefono,
            departamento_id,
            sector: sector.as_deref(),
            puesto: puesto.as_deref(),
            es_repartidor,
            permiso_conducir: permiso_conducir.as_deref(),
            usuario_id,
        };
        let antes = para_auditoria(&datos_de(&fila), None);
        repo::modificar_empleado(&mut tx, empleado_id, &guardar, actor.usuario_id).await?;
        if let Some(d) = &direccion {
            terceros::interfaz::modificar_direccion_comprobada(
                &mut tx,
                fila.direccion_id,
                d,
                actor.usuario_id,
            )
            .await?;
        }
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(empleado_id)
                .con_departamento(Some(departamento_id))
                .con_antes(antes)
                .con_despues(para_auditoria(&guardar, direccion.as_ref())),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja una ficha, con un motivo opcional (permiso sensible `rrhh.empleados_dar_baja`;
    /// PI-98). La cuenta de acceso, si la tiene, sigue como estaba (RN-16).
    pub async fn dar_de_baja_empleado(
        &self,
        actor: &Sujeto,
        empleado_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let motivo = opcional("motivo", motivo, 255)?;
        self.cambiar_estado(actor, empleado_id, true, motivo.as_deref())
            .await
    }

    /// Reactiva una ficha dada de baja (permiso sensible `rrhh.empleados_dar_baja`; PI-98).
    pub async fn reactivar_empleado(&self, actor: &Sujeto, empleado_id: u64) -> Resultado<()> {
        self.cambiar_estado(actor, empleado_id, false, None).await
    }

    async fn cambiar_estado(
        &self,
        actor: &Sujeto,
        empleado_id: u64,
        baja: bool,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let fila = repo::empleado_por_id(&mut tx, empleado_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        let accion = if baja {
            Accion::Baja
        } else {
            Accion::Modificacion
        };
        if !permitido(
            &matriz,
            actor,
            permiso::EMPLEADOS_DAR_BAJA,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(empleado_id),
                json!({ "baja": baja }),
                permiso::EMPLEADOS_DAR_BAJA,
            )
            .await);
        }
        let de_baja = fila.estado == EstadoEmpleado::Baja.como_texto();
        if baja && de_baja {
            return Err(ErrorNucleo::Conflicto("la ficha ya está de baja".into()));
        }
        if !baja && !de_baja {
            return Err(ErrorNucleo::Conflicto("la ficha no está de baja".into()));
        }
        repo::cambiar_estado(&mut tx, empleado_id, baja, motivo, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(empleado_id)
                .con_departamento(Some(fila.departamento_id))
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

    /// Elimina definitivamente una ficha dada de baja, con su horario y sus ausencias (permiso
    /// sensible `rrhh.empleados_eliminar`; PI-98, P-08). No se puede si tiene documentos
    /// archivados o vehículos asignados (RNF-08).
    pub async fn eliminar_empleado(&self, actor: &Sujeto, empleado_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let fila = repo::empleado_por_id(&mut tx, empleado_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::EMPLEADOS_ELIMINAR,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(empleado_id),
                Value::Null,
                permiso::EMPLEADOS_ELIMINAR,
            )
            .await);
        }
        if fila.estado != EstadoEmpleado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede eliminar una ficha dada de baja".into(),
            ));
        }
        if !repo::eliminar_empleado(&mut tx, empleado_id).await? {
            return Err(ErrorNucleo::Conflicto(
                "la ficha tiene documentos archivados o vehículos asignados: no se puede eliminar"
                    .into(),
            ));
        }
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(empleado_id)
                .con_departamento(Some(fila.departamento_id))
                .con_antes(json!({
                    "codigo": fila.codigo,
                    "nombre": fila.nombre,
                    "apellidos": fila.apellidos,
                    "documento_identidad": dominio::enmascarar(&fila.documento_identidad),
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
    fn el_documento_de_identidad_es_dni_o_nie() {
        assert_eq!(documento_identidad("12345678-z").expect("DNI"), "12345678Z");
        assert!(documento_identidad("X1234567L").is_ok());
        assert!(documento_identidad("B12345674").is_err());
        assert!(documento_identidad("12345678A").is_err());
    }

    #[test]
    fn el_repartidor_necesita_permiso_de_conducir() {
        assert!(conducir(true, None).is_err());
        assert!(conducir(true, Some("  ")).is_err());
        assert_eq!(
            conducir(true, Some("b")).expect("válido").as_deref(),
            Some("B")
        );
        assert_eq!(conducir(false, None).expect("válido"), None);
    }
}
