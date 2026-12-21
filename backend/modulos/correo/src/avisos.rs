//! Correos internos automáticos para los trabajadores.
//!
//! - [`ServicioCorreo::enviar_aviso_por_smtp`]: el aviso sale del buzón de quien hace la
//!   operación y viaja por el SMTP propio como cualquier correo entre trabajadores
//!   ([`crate::interna`]), con su copia en «enviados» y la cola de entrega (nada se pierde si el
//!   SMTP no responde, RNF-08). Lo usa el aviso a Flota de una entrega fallida (hoja del cliente,
//!   21 dic 2026, bloque 6; RF-136).
//! - [`ServicioCorreo::dejar_aviso_interno`]: el propio sistema deja el aviso en los buzones,
//!   como la bienvenida ([`crate::bienvenida`]), sin pasar por el SMTP. Queda para cuando quien
//!   hace la operación no tiene buzón corporativo.
//!
//! Ninguno sale a Internet ni pasa por Gmail: todo queda dentro del servidor (RNF-18).
//!
//! **[PROVISIONAL · RF-139]** El asunto y el texto los pasa quien avisa.

use chrono::Utc;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::Resultado;

use crate::bienvenida::REMITENTE;
use crate::dominio;
use crate::mensajes::{CopiaRecibida, Envio, Fallo, copiar_en_buzon, entregar};
use crate::repositorio as repo;
use crate::servicio::{ServicioCorreo, activo, asegurar_buzon};

/// Cómo ha salido un aviso automático.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvisoEnviado {
    /// Por el SMTP propio, desde el buzón de quien hizo la operación, a tantos destinatarios.
    Smtp(usize),
    /// Dejado directamente en tantos buzones: quien hizo la operación no tiene buzón activo.
    Directo(usize),
    /// No había a quién enviarlo.
    Nadie,
}

/// Nombre con el que llegan los avisos del sistema. **[PROVISIONAL · RF-139]**
const NOMBRE_REMITENTE: &str = "amaSón · avisos";

impl ServicioCorreo {
    /// Envía un aviso automático a los trabajadores indicados por el SMTP propio, desde el buzón
    /// de `remitente` (quien hizo la operación que lo provoca). Es un correo normal: copia en sus
    /// «enviados», cola de entrega y entrega por SMTP, y apunte `envio` en la auditoría. No
    /// comprueba el permiso de correo de `remitente`: el aviso lo manda el sistema, no él.
    ///
    /// Quien no es trabajador o está de baja no lo recibe, ni el propio remitente. Si el
    /// remitente no tiene buzón corporativo activo, el aviso se deja directamente en los buzones
    /// ([`Self::dejar_aviso_interno`]) con `message_id`.
    pub async fn enviar_aviso_por_smtp(
        &self,
        remitente: &Sujeto,
        usuarios: &[u64],
        asunto: &str,
        texto: &str,
        message_id: &str,
    ) -> Resultado<AvisoEnviado> {
        let asunto_ok = dominio::asunto(asunto)?;
        let cuerpo = dominio::cuerpo(texto)?;
        let mut tx = self.pool.begin().await?;
        let yo = interfaz::trabajador_por_id(&mut tx, remitente.usuario_id).await?;
        let buzon = match &yo {
            Some(t) => Some(asegurar_buzon(&mut tx, t, remitente.usuario_id).await?),
            None => None,
        };
        let (Some(yo), Some(buzon)) = (yo, buzon.filter(activo)) else {
            tx.commit().await?;
            let n = self
                .dejar_aviso_interno(usuarios, asunto, texto, message_id)
                .await?;
            return Ok(if n == 0 {
                AvisoEnviado::Nadie
            } else {
                AvisoEnviado::Directo(n)
            });
        };
        let mut lista: Vec<(&'static str, String)> = Vec::new();
        for usuario_id in usuarios {
            if *usuario_id == remitente.usuario_id {
                continue;
            }
            if let Some(t) = interfaz::trabajador_por_id(&mut tx, *usuario_id).await? {
                let direccion = t.correo.to_lowercase();
                if !lista.iter().any(|(_, d)| *d == direccion) {
                    lista.push(("para", direccion));
                }
            }
        }
        if lista.is_empty() {
            tx.commit().await?;
            return Ok(AvisoEnviado::Nadie);
        }
        let n = lista.len();
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let envio = Envio {
            nombre: &yo.nombre,
            buzon: &buzon,
            asunto: &asunto_ok,
            cuerpo: &cuerpo,
            hilo: None,
            adjuntos: &[],
            admitido: None,
        };
        match entregar(&mut tx, &matriz, remitente, &envio, lista, self.por_smtp()).await {
            Ok(_) => {
                tx.commit().await?;
                self.despachar_entregas();
                Ok(AvisoEnviado::Smtp(n))
            }
            Err(Fallo::Error(e)) => Err(e),
            // Todos los destinatarios son de dentro: no se pide ningún permiso de fuera.
            Err(Fallo::Denegado(p)) => Err(nucleo::ErrorNucleo::Prohibido {
                permiso: p.to_string(),
            }),
        }
    }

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
