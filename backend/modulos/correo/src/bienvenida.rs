//! Correo de bienvenida a los trabajadores (pedido del Product Owner del 18 dic 2026, RF-95,
//! RF-100, PI-68).
//!
//! Cuando un trabajador cambia por primera vez la contraseña inicial que le dio administración o
//! su jefatura, encuentra en su buzón corporativo un correo de bienvenida. A los clientes y
//! comercios se la da el módulo `notif`, por la campana y por la cuenta de Gmail (RN-20).
//!
//! Llega **una sola vez por cuenta**: el correo tiene un identificador fijo por usuario
//! (`<bienvenida-ID@amason>`), así que si más adelante le restablecen la contraseña no se repite.
//!
//! El correo lo deja el propio sistema en la bandeja de entrada, sin pasar por la cola del SMTP
//! propio ([`crate::interna`]): no lo envía ningún trabajador, así que no tiene copia en
//! «enviados» de nadie. Todo queda dentro del servidor (RNF-18).
//!
//! **[PROVISIONAL · RF-139]** El asunto y el texto están en el código hasta que `nucleo` sirva
//! los contenidos de la base de datos. **[PROPUESTA]** El remitente
//! [`REMITENTE`], que no es un buzón: si alguien le responde, la aplicación le dirá que esa
//! dirección no existe.

use chrono::Utc;
use ident::interfaz;
use nucleo::Resultado;

use crate::dominio;
use crate::mensajes::{CopiaRecibida, copiar_en_buzon};
use crate::repositorio as repo;
use crate::servicio::{ServicioCorreo, activo, asegurar_buzon};

/// Dirección con la que llega la bienvenida. **[PROPUESTA]**
pub const REMITENTE: &str = "no-responder@amason.es";
/// Nombre con el que llega la bienvenida. **[PROVISIONAL · RF-139]**
const NOMBRE_REMITENTE: &str = "amaSón";
/// Asunto del correo. **[PROVISIONAL · RF-139]**
pub const ASUNTO: &str = "Te damos la bienvenida a amaSón";

/// Identificador fijo del correo de bienvenida de un usuario.
pub fn message_id(usuario_id: u64) -> String {
    format!("<bienvenida-{usuario_id}@amason>")
}

/// Texto de la bienvenida para un trabajador. **[PROVISIONAL · RF-139]**
pub fn texto(nombre: &str, correo: &str) -> String {
    format!(
        "Hola, {nombre}:\n\n\
         Te damos la bienvenida a amaSón. Tu cuenta ya está lista: a partir de ahora entras con \
         tu correo corporativo ({correo}) y la contraseña que acabas de elegir.\n\n\
         En el panel verás las secciones que corresponden a tu rol y a tu departamento. Si \
         necesitas acceder a algo más, pídeselo a administración o a tu jefe de departamento.\n\n\
         Este es tu buzón corporativo: desde aquí te escribes con el resto de trabajadores y \
         con los colaboradores de amaSón.\n\n\
         Si no has sido tú quien ha cambiado la contraseña, avisa a administración cuanto \
         antes.\n\n\
         Un saludo,\n\
         amaSón"
    )
}

impl ServicioCorreo {
    /// Deja el correo de bienvenida en el buzón de un trabajador que acaba de cambiar su
    /// contraseña inicial. Si hace falta, crea su buzón (RF-95).
    ///
    /// Devuelve `false` si no le toca: no es un trabajador, su buzón no está activo o ya lo
    /// recibió.
    pub async fn dar_bienvenida(&self, usuario_id: u64) -> Resultado<bool> {
        let mut tx = self.pool.begin().await?;
        let Some(trabajador) = interfaz::trabajador_por_id(&mut tx, usuario_id).await? else {
            return Ok(false);
        };
        let buzon = asegurar_buzon(&mut tx, &trabajador, usuario_id).await?;
        let id = message_id(usuario_id);
        if !activo(&buzon) || repo::existe_message_id(&mut tx, buzon.id, &id).await? {
            tx.commit().await?;
            return Ok(false);
        }
        let cuerpo = dominio::cuerpo(&texto(&trabajador.nombre, &trabajador.correo))?;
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
                message_id: &id,
                hilo_id: &id,
                asunto: ASUNTO,
                cuerpo: &cuerpo,
                momento: Utc::now(),
                participantes: &participantes,
                adjuntos: &[],
                creado_por: None,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_bienvenida_tiene_un_identificador_fijo_y_valido() {
        assert_eq!(message_id(7), "<bienvenida-7@amason>");
        assert_eq!(dominio::message_id(&message_id(7)), Some(message_id(7)));
    }

    #[test]
    fn el_texto_cabe_y_saluda_por_su_nombre() {
        let t = texto("Irene Vidal", "irene.vidal@amason.es");
        assert!(t.starts_with("Hola, Irene Vidal:"));
        assert!(t.contains("(irene.vidal@amason.es)"));
        assert!(dominio::cuerpo(&t).is_ok());
        assert!(dominio::asunto(ASUNTO).is_ok());
    }
}
