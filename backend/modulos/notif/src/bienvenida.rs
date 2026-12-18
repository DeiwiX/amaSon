//! Bienvenida a los clientes y comercios dados de alta (pedido del Product Owner del 18 dic 2026,
//! RN-20, PI-68, ADR-0025).
//!
//! Cuando un cliente o un comercio cambia por primera vez la contraseña inicial que le dio
//! administración, recibe un aviso de bienvenida en la aplicación y, por la cola de correo real
//! ([`crate::correo`]), el mismo texto en su correo. A los trabajadores la bienvenida les llega a
//! su buzón interno desde el módulo `correo`, no por aquí.
//!
//! Llega **una sola vez por cuenta**: si más adelante le restablecen la contraseña, no se repite.
//! Lo que lo marca es el propio aviso, con el evento [`EVENTO`] sobre el registro del usuario.
//!
//! **[PROVISIONAL · RF-139]** El título y el texto están en el código hasta que `nucleo` sirva
//! los contenidos de la base de datos.

use ident::interfaz as ident_interfaz;
use nucleo::Resultado;

use crate::dominio::{Destino, NuevoAviso};
use crate::interfaz;
use crate::repositorio as repo;
use crate::servicio::ServicioNotif;

/// Evento del aviso de bienvenida.
pub const EVENTO: &str = "ident.bienvenida";
/// Registro al que se refiere el aviso: la cuenta del usuario.
const ENTIDAD: &str = "ident_usuario";
/// Título del aviso y asunto del correo. **[PROVISIONAL · RF-139]**
pub const TITULO: &str = "Te damos la bienvenida a amaSón";

/// Texto de la bienvenida para un cliente o un comercio. **[PROVISIONAL · RF-139]**
pub fn texto(nombre: &str, correo: &str) -> String {
    format!(
        "{nombre}, tu cuenta de amaSón ya está lista. A partir de ahora entras con tu correo \
         ({correo}) y la contraseña que acabas de elegir.\n\n\
         Desde tu cuenta puedes comprar en el Marketplace, contratar envíos y seguir tus pedidos \
         y tus envíos. Te avisaremos por aquí y por correo de los momentos importantes de cada \
         compra y cada envío.\n\n\
         Si no has sido tú quien ha cambiado la contraseña, avisa a amaSón cuanto antes."
    )
}

impl ServicioNotif {
    /// Da la bienvenida a un cliente o un comercio que acaba de cambiar su contraseña inicial.
    ///
    /// Devuelve el identificador del aviso creado, o `None` si no le toca: no es un cliente ni
    /// un comercio activo, o ya la recibió. Quien llama anuncia el aviso en el bus de eventos
    /// ([`interfaz::anunciar`]) para que salga al momento.
    pub async fn dar_bienvenida(&self, usuario_id: u64) -> Resultado<Option<u64>> {
        let mut tx = self.pool.begin().await?;
        let Some(contacto) = ident_interfaz::contacto_externo(&mut tx, usuario_id).await? else {
            return Ok(None);
        };
        let ya_la_tiene = repo::avisos_de_entidad(&mut tx, ENTIDAD, usuario_id)
            .await?
            .iter()
            .any(|a| a.evento == EVENTO && a.usuario_id == Some(usuario_id));
        if ya_la_tiene {
            return Ok(None);
        }
        let cuerpo = texto(&contacto.nombre, &contacto.correo);
        let aviso = NuevoAviso::new(EVENTO, TITULO)
            .con_cuerpo(&cuerpo)
            .sobre(ENTIDAD, usuario_id)
            .por(usuario_id)
            .tambien_por_correo();
        let id = interfaz::avisar(&mut tx, &Destino::Usuario(usuario_id), &aviso).await?;
        tx.commit().await?;
        Ok(Some(id))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_texto_lleva_el_nombre_y_el_correo() {
        let t = texto("Lucía", "lucia@example.com");
        assert!(t.starts_with("Lucía, tu cuenta"));
        assert!(t.contains("(lucia@example.com)"));
        assert!(t.len() < crate::dominio::MAXIMO_CUERPO);
    }
}
