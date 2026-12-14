//! Lo que necesitan los programas de correo que leen el buzón por POP3 o IMAP (RNF-17, RF-95).
//!
//! Casos de uso para el servidor POP3 e IMAP del crate `pop3imap`, que solo traduce el
//! protocolo: aquí se comprueban los permisos (`correo.mi_buzon_usar`, como en la aplicación) y
//! se reutilizan las mismas operaciones que la API (marcar, mover, papelera). Solo se ofrece el
//! buzón personal; **[PROPUESTA]** los de departamento quedan para más adelante.

use docs::almacen::Almacen;
use ident::permisos::Sujeto;
use nucleo::{ErrorNucleo, Resultado};

use crate::dominio::Carpeta;
use crate::mensajes::{Mensaje, completar_pub};
use crate::repositorio::{self as repo, FilaIndice};
use crate::servicio::ServicioCorreo;

/// Una carpeta tal como la ve un programa de correo.
#[derive(Debug, Clone)]
pub struct CarpetaRemota {
    /// Valor de `UIDVALIDITY`: el identificador del buzón, que no cambia.
    pub validez: u32,
    /// Valor de `UIDNEXT`.
    pub siguiente_uid: u32,
    /// Correos por UID, de menor a mayor.
    pub correos: Vec<FilaIndice>,
}

impl ServicioCorreo {
    /// Comprueba que el trabajador puede usar su buzón y lo crea si aún no lo tiene (lo mismo
    /// que al abrirlo en la aplicación). Devuelve su dirección.
    pub async fn abrir_buzon_remoto(&self, actor: &Sujeto) -> Resultado<String> {
        Ok(self.mi_buzon(actor).await?.direccion)
    }

    async fn buzon_remoto(
        &self,
        conexion: &mut sqlx::MySqlConnection,
        actor: &Sujeto,
    ) -> Resultado<u64> {
        self.buzon_existente(conexion, actor, None)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("buzón".into()))
    }

    /// Correos de una carpeta del buzón personal (permiso `correo.mi_buzon_usar`).
    pub async fn carpeta_remota(
        &self,
        actor: &Sujeto,
        carpeta: Carpeta,
    ) -> Resultado<CarpetaRemota> {
        let mut conexion = self.pool.acquire().await?;
        let buzon = self.buzon_remoto(&mut conexion, actor).await?;
        let correos = repo::indice_carpeta(&mut conexion, buzon, carpeta.como_texto()).await?;
        let siguiente_uid = repo::siguiente_uid(&mut conexion, buzon)
            .await?
            .max(correos.last().map_or(1, |c| c.uid_imap.saturating_add(1)));
        Ok(CarpetaRemota {
            validez: u32::try_from(buzon).unwrap_or(u32::MAX),
            siguiente_uid,
            correos,
        })
    }

    /// Varios correos del buzón personal con su texto completo, en el orden de `ids`
    /// (permiso `correo.mi_buzon_usar`). Los que ya no están en el buzón no vienen.
    pub async fn correos_remotos(&self, actor: &Sujeto, ids: &[u64]) -> Resultado<Vec<Mensaje>> {
        let mut conexion = self.pool.acquire().await?;
        let buzon = self.buzon_remoto(&mut conexion, actor).await?;
        let mut todos = Vec::with_capacity(ids.len());
        // En tandas, para no armar consultas enormes.
        for tanda in ids.chunks(200) {
            let filas = repo::mensajes_de_buzon(&mut conexion, buzon, tanda).await?;
            todos.extend(completar_pub(&mut conexion, filas).await?);
        }
        todos.sort_by_key(|m| ids.iter().position(|i| *i == m.id));
        Ok(todos)
    }

    /// Contenido de los adjuntos de un correo del buzón personal, en el orden pedido.
    pub async fn adjuntos_remotos(
        &self,
        actor: &Sujeto,
        mensaje_id: u64,
        documentos: &[u64],
        almacen: &Almacen,
    ) -> Resultado<Vec<Vec<u8>>> {
        let mut contenidos = Vec::with_capacity(documentos.len());
        for d in documentos {
            let (_, bytes) = self
                .descargar_adjunto(actor, None, mensaje_id, *d, almacen)
                .await?;
            contenidos.push(bytes);
        }
        Ok(contenidos)
    }
}
