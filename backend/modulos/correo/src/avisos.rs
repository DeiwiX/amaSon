//! Correos internos que deja el propio sistema en los buzones de los trabajadores, como la
//! bienvenida ([`crate::bienvenida`]): por ejemplo, el aviso a Flota de una entrega fallida
//! (hoja del cliente, 21 dic 2026; RF-136). No pasan por el SMTP propio ni por Gmail: todo queda
//! dentro del servidor (RNF-18).
//!
//! **[PROVISIONAL · RF-139]** El asunto y el texto los pasa quien avisa.

use chrono::Utc;
use ident::interfaz;
use nucleo::Resultado;

use crate::bienvenida::REMITENTE;
use crate::dominio;
use crate::mensajes::{CopiaRecibida, copiar_en_buzon};
use crate::repositorio as repo;
use crate::servicio::{ServicioCorreo, activo, asegurar_buzon};

/// Nombre con el que llegan los avisos del sistema. **[PROVISIONAL · RF-139]**
const NOMBRE_REMITENTE: &str = "amaSón · avisos";

impl ServicioCorreo {
    /// Deja un aviso en el buzón corporativo de cada trabajador indicado (crea el buzón si hace
    /// falta). Quien no es trabajador o tiene el buzón inactivo se salta, y quien ya tiene un
    /// correo con ese `message_id` no lo recibe otra vez. Devuelve a cuántos les ha llegado.
    pub async fn dejar_aviso_interno(
        &self,
        usuarios: &[u64],
        asunto: &str,
        texto: &str,
        message_id: &str,
    ) -> Resultado<usize> {
        let asunto = dominio::asunto(asunto)?;
        let cuerpo = dominio::cuerpo(texto)?;
        let mut entregados = 0;
        let mut tx = self.pool.begin().await?;
        for usuario_id in usuarios {
            let Some(trabajador) = interfaz::trabajador_por_id(&mut tx, *usuario_id).await? else {
                continue;
            };
            let buzon = asegurar_buzon(&mut tx, &trabajador, *usuario_id).await?;
            if !activo(&buzon) || repo::existe_message_id(&mut tx, buzon.id, message_id).await? {
                continue;
            }
            let participantes = [
                ("de", REMITENTE, Some(NOMBRE_REMITENTE)),
                (
                    "para",
                    buzon.direccion.as_str(),
                    Some(trabajador.nombre.as_str()),
                ),
            ];
            copiar_en_buzon(
                &mut tx,
                &CopiaRecibida {
                    buzon_id: buzon.id,
                    message_id,
                    hilo_id: message_id,
                    asunto: &asunto,
                    cuerpo: &cuerpo,
                    momento: Utc::now(),
                    participantes: &participantes,
                    adjuntos: &[],
                    creado_por: None,
                },
            )
            .await?;
            entregados += 1;
        }
        tx.commit().await?;
        Ok(entregados)
    }
}
