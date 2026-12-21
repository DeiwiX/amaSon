//! Lo que los demás módulos usan de identidad sin leer sus tablas (ADR-0004).
//!
//! Un módulo que necesita comprobar un permiso pide aquí la matriz vigente y pregunta con
//! [`MatrizPermisos::alcance`] o [`MatrizPermisos::puede`]. Un cambio de permisos vale al instante
//! (P-21): la matriz se recuerda unos segundos ([`crate::cache`]) y se olvida en cuanto cambia una
//! concesión o un rol.

use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::CODIGO;
use crate::cache;
use crate::permisos::{MatrizPermisos, RolAsignado, Sujeto};
use crate::repositorio::{self as repo, AltaUsuario, TipoUsuario};
use crate::servicio::normalizar_login;

/// Concesiones vigentes en este momento: de la memoria si está encendida ([`crate::cache`]) y, si
/// no, con la conexión (o la transacción) del llamante. Dentro de identidad se lee siempre de la BD.
pub async fn matriz_vigente(conexion: &mut MySqlConnection) -> Resultado<MatrizPermisos> {
    if let Some(concesiones) = cache::concesiones_vigentes().await? {
        return Ok(MatrizPermisos::new(concesiones));
    }
    Ok(MatrizPermisos::new(repo::concesiones(conexion).await?))
}

/// Identificador de un departamento de alta por su código, para anotarlo en la auditoría.
pub async fn id_de_departamento(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<u64>> {
    repo::departamento_de_alta(conexion, codigo).await
}

/// Trabajador de amaSón: una cuenta interna que no está de baja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trabajador {
    pub id: u64,
    /// Su correo corporativo, que es también su nombre de acceso (RF-95).
    pub correo: String,
    pub nombre: String,
}

fn trabajador((id, correo, nombre): (u64, String, String)) -> Trabajador {
    Trabajador { id, correo, nombre }
}

/// El trabajador con ese identificador, si existe y no está de baja.
pub async fn trabajador_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<Trabajador>> {
    Ok(repo::trabajador_por_id(conexion, id).await?.map(trabajador))
}

/// Login y nombre visible de varias cuentas, por su identificador (las que no existen no
/// salen). La usa `docs` para enseñar el propietario de cada documento (hoja del cliente,
/// bloque 3), también en el listado del SFTP.
pub async fn nombres_de_usuarios(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<std::collections::HashMap<u64, Trabajador>> {
    let mut unicos = ids.to_vec();
    unicos.sort_unstable();
    unicos.dedup();
    Ok(repo::nombres_de_usuarios(conexion, &unicos)
        .await?
        .into_iter()
        .map(|t| (t.0, trabajador(t)))
        .collect())
}

/// El trabajador con ese correo corporativo, si existe y no está de baja.
pub async fn trabajador_por_correo(
    conexion: &mut MySqlConnection,
    correo: &str,
) -> Resultado<Option<Trabajador>> {
    Ok(repo::trabajador_por_login(conexion, correo)
        .await?
        .map(trabajador))
}

/// Cuenta de comercio colaborador (usuario de tipo `comercio`) que no está de baja, con su login
/// y su nombre visible. La usa `puntos` para vincular la cuenta con la que el comercio entra a
/// ver su punto (P-14).
pub async fn comercio_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<(u64, String, String)>> {
    repo::comercio_por_id(conexion, id).await
}

/// Trabajadores cuyo nombre o correo contiene el texto, ordenados por nombre.
pub async fn buscar_trabajadores(
    conexion: &mut MySqlConnection,
    texto: Option<&str>,
    limite: u32,
) -> Resultado<Vec<Trabajador>> {
    Ok(repo::buscar_trabajadores(conexion, texto, limite)
        .await?
        .into_iter()
        .map(trabajador)
        .collect())
}

/// Departamento de amaSón, con su identificador y su código.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departamento {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    /// `false` si está dado de baja.
    pub de_alta: bool,
}

/// Todos los departamentos, de alta o no, por código. Sirve a los módulos que guardan el
/// identificador del departamento y comprueban los permisos por su código (P-16).
pub async fn departamentos(conexion: &mut MySqlConnection) -> Resultado<Vec<Departamento>> {
    Ok(repo::departamentos(conexion)
        .await?
        .into_iter()
        .map(|d| Departamento {
            id: d.id,
            codigo: d.codigo,
            nombre: d.nombre,
            de_alta: d.estado == "alta",
        })
        .collect())
}

/// Rol, con su identificador y su código.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rol {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    /// `false` si está dado de baja.
    pub de_alta: bool,
}

/// Todos los roles, de alta o no, por código. La usa `docs` para los privilegios por carpeta
/// que se dan a un rol (RF-149).
pub async fn roles(conexion: &mut MySqlConnection) -> Resultado<Vec<Rol>> {
    Ok(repo::roles(conexion)
        .await?
        .into_iter()
        .map(|r| Rol {
            id: r.id,
            codigo: r.codigo,
            nombre: r.nombre,
            de_alta: r.estado == "alta",
        })
        .collect())
}

/// Indica si existe una cuenta activa (ni bloqueada ni de baja) con ese identificador.
///
/// La usa `notif` para no dejar avisos a cuentas que no pueden leerlos.
pub async fn usuario_activo(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    repo::usuario_activo(conexion, id).await
}

/// Quién es una cuenta a efectos de permisos: sus roles vigentes y si está activa. `None` si no
/// existe. La usa `envios` para que la API para empresas actúe con la cuenta del portal de la
/// empresa y pase las mismas comprobaciones que su sesión (RF-147 [PROPUESTA · RL2]).
pub async fn sujeto_de_usuario(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<Sujeto>> {
    match repo::usuario_por_id(conexion, id).await? {
        Some(usuario) => Ok(Some(crate::servicio::sujeto_de(conexion, &usuario).await?)),
        None => Ok(None),
    }
}

/// Dirección de correo y nombre de una cuenta activa de un cliente o un comercio (gente de fuera
/// dada de alta), para escribirle los avisos automáticos (RN-20, excepción del 17 dic 2026).
/// `None` si la cuenta no existe, no está activa o es de un trabajador.
///
/// La usa `notif` para enviar por correo real los avisos que lo piden.
pub async fn contacto_externo(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<ContactoExterno>> {
    Ok(repo::contacto_externo(conexion, id)
        .await?
        .map(|(correo, nombre)| ContactoExterno { correo, nombre }))
}

/// Contacto de una cuenta de fuera (ver [`contacto_externo`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactoExterno {
    /// Su nombre de acceso, que es su dirección de correo.
    pub correo: String,
    pub nombre: String,
}

/// Cuentas activas con el rol de superadministrador vigente, ordenadas por identificador.
///
/// La usa `correo` para que el correo de fuera que no tiene a quién llegar lo reciban también
/// los rangos superiores (pedido del usuario del 15 dic 2026), además de quien tiene el permiso
/// por [`usuarios_con_permiso`], que no los incluye.
pub async fn superadministradores(conexion: &mut MySqlConnection) -> Resultado<Vec<u64>> {
    let mut ids: Vec<u64> = repo::roles_vigentes_de_activos(conexion)
        .await?
        .into_iter()
        .filter(|(_, rol, _)| rol == crate::permisos::ROL_SUPERADMIN)
        .map(|(usuario, _, _)| usuario)
        .collect();
    ids.dedup();
    Ok(ids)
}

/// Cuentas activas que tienen `permiso` concedido sobre un dato de `departamento`
/// (`None`: el dato no es de ningún departamento), ordenadas por identificador.
///
/// Sirve para avisar «a quien corresponda» (PI-100, RF-41) sin que el módulo que avisa tenga que
/// conocer roles ni departamentos: recibe el aviso quien puede ver el dato. El superadministrador
/// no se incluye aunque lo pueda todo: solo recibe avisos de grupo si tiene además un rol con el
/// permiso concedido (confirmado por el Product Owner el 14 dic 2026).
pub async fn usuarios_con_permiso(
    conexion: &mut MySqlConnection,
    permiso: &str,
    departamento: Option<&str>,
) -> Resultado<Vec<u64>> {
    let matriz = matriz_vigente(conexion).await?;
    let filas = repo::roles_vigentes_de_activos(conexion).await?;
    let mut usuarios = Vec::new();
    let mut i = 0;
    while i < filas.len() {
        let usuario_id = filas[i].0;
        let mut roles = Vec::new();
        while i < filas.len() && filas[i].0 == usuario_id {
            let (_, rol, dpto) = &filas[i];
            if rol != crate::permisos::ROL_SUPERADMIN {
                roles.push(RolAsignado::new(rol, dpto.as_deref()));
            }
            i += 1;
        }
        let sujeto = Sujeto {
            usuario_id,
            activo: true,
            roles,
        };
        if !sujeto.roles.is_empty() && matriz.puede(&sujeto, permiso, departamento) {
            usuarios.push(usuario_id);
        }
    }
    Ok(usuarios)
}

/// Rol que se da a la cuenta de un cliente del portal.
pub const ROL_CLIENTE: &str = "CLIENTE";

/// ¿Hay ya una cuenta, de cualquier tipo y estado, con ese correo como nombre de acceso?
pub async fn existe_cuenta(conexion: &mut MySqlConnection, correo: &str) -> Resultado<bool> {
    repo::existe_login(conexion, &normalizar_login(correo)).await
}

/// ¿Es esa dirección la de una cuenta de cliente del portal que no está de baja? La usa
/// `correo`: los clientes del portal no intervienen en el correo (RN-21), así que lo que
/// escriben de fuera no abre una solicitud de colaboración (QA-52).
pub async fn es_cliente_del_portal(
    conexion: &mut MySqlConnection,
    correo: &str,
) -> Resultado<bool> {
    repo::es_cliente_del_portal(conexion, &normalizar_login(correo)).await
}

/// Crea la cuenta de un cliente del portal con el rol `CLIENTE` y la contraseña que eligió al
/// pedir el alta (PI-68, precisión del 17 dic 2026: el cliente no se registra él mismo, lo da de
/// alta administración al aceptar su solicitud). Devuelve el identificador de la cuenta.
///
/// La llama `terceros` dentro de su transacción, después de comprobar el permiso de quien acepta
/// la solicitud. `clave_hash` es un hash de [`crate::contrasenas::generar_hash`]; como la eligió
/// el propio cliente, no se le obliga a cambiarla al entrar.
pub async fn crear_cuenta_de_cliente(
    conexion: &mut MySqlConnection,
    correo: &str,
    nombre_visible: &str,
    clave_hash: &str,
    creado_por: u64,
) -> Resultado<u64> {
    let login = normalizar_login(correo);
    if repo::existe_login(conexion, &login).await? {
        return Err(ErrorNucleo::Conflicto(
            "ya existe una cuenta con ese correo".into(),
        ));
    }
    let Some((rol_id, _)) = repo::ids_de_rol_y_departamento(conexion, ROL_CLIENTE, None).await?
    else {
        return Err(ErrorNucleo::Interno(
            "el rol de cliente no existe o está dado de baja".into(),
        ));
    };
    let id = repo::crear_usuario(
        conexion,
        &AltaUsuario {
            login: &login,
            tipo: TipoUsuario::Cliente,
            nombre_visible,
            clave_hash,
            creado_por: Some(creado_por),
        },
    )
    .await?;
    repo::no_debe_cambiar_clave(conexion, id).await?;
    repo::asignar_rol(conexion, id, rol_id, None, None, Some(creado_por)).await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Alta, "ident_usuario")
            .con_usuario(creado_por)
            .con_entidad_id(id)
            .con_despues(json!({
                "login": login,
                "tipo": TipoUsuario::Cliente.como_texto(),
                "rol": ROL_CLIENTE,
                "origen": "solicitud_alta_cliente",
            })),
    )
    .await?;
    Ok(id)
}
