//! Lo que los demás módulos usan para avisar, sin leer las tablas `notif_*` (ADR-0004).
//!
//! Todas las funciones trabajan con la conexión o la **transacción del módulo que avisa**: si su
//! operación se deshace, el aviso también. No comprueban permisos: el módulo que avisa ya ha
//! comprobado los suyos al hacer la operación que provoca el aviso, y el aviso solo lo ve su
//! destinatario. Tampoco apuntan en la auditoría: el aviso guarda quién y cuándo lo provocó, y la
//! operación que lo provoca la audita su módulo (RF-106).
//!
//! Ejemplos de uso, cuando existan esos módulos:
//!
//! - `envios` avisa al cliente de un cambio de estado (RF-88): [`avisar`] con
//!   `Destino::Usuario` si tiene cuenta o `Destino::Externo` si no.
//! - `reparto` avisa al repartidor de una cancelación (RF-55):
//!   `NuevoAviso::new(...).critico().con_confirmacion()`, y luego consulta con [`avisos_de`] si
//!   ya la ha confirmado (PI-107: si no, se le vuelve a avisar o se le llama).
//! - `almacen` avisa del stock bajo a los departamentos (PI-100): [`avisar_a_quien_puede`] con el
//!   permiso de ver el stock y el departamento del almacén.
//!
//! Para que el aviso llegue **al momento** por el canal WebSocket `/api/v1/eventos` (RNF-12),
//! después de confirmar la transacción se llama a [`anunciar`] con los destinatarios (el bus está
//! en `EstadoApp::eventos`). Si no se llama, llega igual unos segundos más tarde.

use ident::interfaz as ident_interfaz;
use nucleo::eventos::{BusEventos, EventoDominio};
use nucleo::{ErrorNucleo, Resultado};
use sqlx::MySqlConnection;

use crate::dominio::{self, Canal, MAXIMO_DESTINATARIOS};
use crate::repositorio::{self as repo, Para};
use crate::servicio::Aviso;

pub use crate::dominio::{Adjunto, Destino, NuevoAviso, Prioridad, rellenar};

/// Deja un aviso a un destinatario. Devuelve su identificador.
///
/// - A un usuario: tiene que ser una cuenta activa; lo verá en la aplicación. Si el aviso lleva
///   [`NuevoAviso::tambien_por_correo`] y el usuario es un cliente o un comercio, se deja además
///   en la cola de correo real ([`crate::correo`]; PI-86 y RN-20, decisión del 17 dic 2026).
/// - A una dirección externa: queda registrado como enviado por correo, pero **no sale**: el
///   correo real solo va a quien está dado de alta (RN-20). No puede pedir confirmación, porque
///   nadie podría darla.
pub async fn avisar(
    conexion: &mut MySqlConnection,
    destino: &Destino,
    aviso: &NuevoAviso<'_>,
) -> Resultado<u64> {
    let valido = dominio::validar(aviso)?;
    let canal = dominio::canal_de(destino);
    let id = match destino {
        Destino::Usuario(usuario_id) => {
            if !ident_interfaz::usuario_activo(conexion, *usuario_id).await? {
                return Err(ErrorNucleo::validacion(
                    "usuario_id",
                    "no es una cuenta activa",
                ));
            }
            let ids =
                repo::insertar(conexion, &[Para::Usuario(*usuario_id)], canal, &valido).await?;
            encolar_correos(conexion, &[*usuario_id], &ids, &valido).await?;
            ids
        }
        Destino::Externo(correo) => {
            if valido.requiere_confirmacion {
                return Err(ErrorNucleo::validacion(
                    "requiere_confirmacion",
                    "solo un usuario con cuenta puede confirmar un aviso",
                ));
            }
            let correo = dominio::correo_externo(correo)?;
            repo::insertar(conexion, &[Para::Externo(&correo)], Canal::Correo, &valido).await?
        }
    };
    id.first()
        .copied()
        .ok_or_else(|| ErrorNucleo::Interno("el aviso no se ha guardado".into()))
}

/// Deja el mismo aviso a varios usuarios. Los repetidos cuentan una vez y las cuentas que no
/// están activas se saltan. Devuelve los identificadores de los avisos creados.
pub async fn avisar_a_usuarios(
    conexion: &mut MySqlConnection,
    usuarios: &[u64],
    aviso: &NuevoAviso<'_>,
) -> Resultado<Vec<u64>> {
    let valido = dominio::validar(aviso)?;
    let mut unicos: Vec<u64> = usuarios.to_vec();
    unicos.sort_unstable();
    unicos.dedup();
    if unicos.len() > MAXIMO_DESTINATARIOS {
        return Err(ErrorNucleo::validacion(
            "usuarios",
            format!("como mucho {MAXIMO_DESTINATARIOS} destinatarios por aviso"),
        ));
    }
    let mut destinos = Vec::with_capacity(unicos.len());
    for id in unicos {
        if ident_interfaz::usuario_activo(conexion, id).await? {
            destinos.push(Para::Usuario(id));
        }
    }
    let ids = repo::insertar(conexion, &destinos, Canal::App, &valido).await?;
    let usuarios: Vec<u64> = destinos
        .iter()
        .filter_map(|d| match d {
            Para::Usuario(id) => Some(*id),
            Para::Externo(_) => None,
        })
        .collect();
    encolar_correos(conexion, &usuarios, &ids, &valido).await?;
    Ok(ids)
}

/// Deja en la cola de correo real los avisos que lo piden, solo para los usuarios que son
/// clientes o comercios dados de alta (RN-20, excepción del 17 dic 2026). `usuarios` e `ids`
/// van en el mismo orden.
async fn encolar_correos(
    conexion: &mut MySqlConnection,
    usuarios: &[u64],
    ids: &[u64],
    aviso: &dominio::AvisoValido,
) -> Resultado<()> {
    if !aviso.por_correo {
        return Ok(());
    }
    for (usuario_id, aviso_id) in usuarios.iter().zip(ids) {
        if let Some(contacto) = ident_interfaz::contacto_externo(conexion, *usuario_id).await? {
            let Ok(destino) = dominio::correo_externo(&contacto.correo) else {
                // Un nombre de acceso que no es una dirección válida: el aviso se queda en la
                // aplicación.
                continue;
            };
            repo::encolar_correo(conexion, *aviso_id, &destino, aviso.adjunto.as_ref()).await?;
        }
    }
    Ok(())
}

/// Avisa a quien tiene `permiso` sobre un dato de `departamento` (`None`: dato sin
/// departamento): por ejemplo, el stock bajo a quien puede ver el stock de ese almacén
/// (PI-100) o una desviación de ruta al personal responsable (RF-41).
///
/// El superadministrador (confirmado el 14 dic 2026) no recibe estos avisos de grupo salvo que tenga además
/// un rol con el permiso (ver `ident::interfaz::usuarios_con_permiso`).
pub async fn avisar_a_quien_puede(
    conexion: &mut MySqlConnection,
    permiso: &str,
    departamento: Option<&str>,
    aviso: &NuevoAviso<'_>,
) -> Resultado<Vec<u64>> {
    dominio::validar(aviso)?;
    let usuarios = ident_interfaz::usuarios_con_permiso(conexion, permiso, departamento).await?;
    avisar_a_usuarios(conexion, &usuarios, aviso).await
}

/// Avisos que se han dejado sobre un registro, del más antiguo al más reciente: para saber si
/// el repartidor ha confirmado un cambio de ruta (PI-107) o mostrar el historial de avisos de un
/// envío. El módulo que llama decide quién puede verlos.
pub async fn avisos_de(
    conexion: &mut MySqlConnection,
    entidad: &str,
    entidad_id: u64,
) -> Resultado<Vec<Aviso>> {
    Ok(repo::avisos_de_entidad(conexion, entidad, entidad_id)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Cómo va el envío por correo real de un aviso: `None` si no se dejó en la cola (no lo pedía o
/// el destinatario no es un cliente ni un comercio), o `pendiente`, `enviado` o `error`.
pub async fn estado_correo(
    conexion: &mut MySqlConnection,
    aviso_id: u64,
) -> Resultado<Option<String>> {
    repo::estado_correo(conexion, aviso_id).await
}

/// Tipo del evento del bus que anuncia avisos nuevos a sus destinatarios.
pub const EVENTO_AVISOS_NUEVOS: &str = "avisos_nuevos";
/// Tipo del evento del bus que anuncia que han cambiado los avisos de un usuario (leídos o
/// confirmados), para que sus otras pantallas abiertas se pongan al día.
pub const EVENTO_AVISOS_CAMBIADOS: &str = "avisos_cambiados";

/// Anuncia en el bus de eventos que hay avisos nuevos para estos usuarios, para que el canal
/// `/api/v1/eventos` se los envíe **al momento** (RNF-12).
///
/// Se llama **después de confirmar la transacción** que creó los avisos: si se anuncia antes, el
/// canal puede buscarlos y no verlos todavía. Si no se llama, los avisos llegan igual con la
/// comprobación periódica del canal, unos segundos más tarde.
pub fn anunciar(bus: &BusEventos, usuarios: &[u64]) {
    anunciar_evento(bus, EVENTO_AVISOS_NUEVOS, usuarios);
}

/// Anuncia que han cambiado los avisos de estos usuarios (leídos o confirmados).
pub fn anunciar_cambios(bus: &BusEventos, usuarios: &[u64]) {
    anunciar_evento(bus, EVENTO_AVISOS_CAMBIADOS, usuarios);
}

fn anunciar_evento(bus: &BusEventos, tipo: &'static str, usuarios: &[u64]) {
    if usuarios.is_empty() {
        return;
    }
    let usuarios: Vec<String> = usuarios.iter().map(u64::to_string).collect();
    bus.publicar(EventoDominio::new(
        crate::CODIGO,
        tipo,
        serde_json::json!({ "usuarios": usuarios }),
    ));
}
