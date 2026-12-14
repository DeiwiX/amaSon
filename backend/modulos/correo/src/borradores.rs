//! Borradores: correos que el trabajador guarda sin enviar (PI-88, RF-95).
//!
//! Un borrador es una copia en la carpeta «borradores» del buzón de quien lo escribe. Se puede
//! guardar a medias: los destinatarios solo se comprueban al enviarlo, con las mismas reglas que
//! un correo nuevo (RN-19, RN-20). Al enviarlo, el correo queda en «enviados» y el borrador
//! desaparece. Descartarlo es enviarlo a la papelera, de donde se puede restaurar (RNF-08).

use chrono::Utc;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::{ErrorNucleo, Resultado};

use crate::dominio::{self, Carpeta, MAXIMO_CUERPO, MAXIMO_DESTINATARIOS};
use crate::mensajes::{
    Envio, Fallo, destinatarios, entregar, es_borrador, exigir_activo, hilo_de_respuesta,
    nuevo_id_de_borrador,
};
use crate::permiso;
use crate::repositorio::{self as repo, DatosMensaje, FilaMensaje};
use crate::servicio::{
    ServicioCorreo, asegurar_buzon, denegar_envio, puede_usar_su_buzon, sin_buzon,
    trabajador_actual,
};

/// Contenido de un borrador. Todo puede ir vacío.
#[derive(Debug, Clone, Default)]
pub struct Borrador<'a> {
    pub para: &'a [String],
    pub cc: &'a [String],
    pub asunto: &'a str,
    pub cuerpo: &'a str,
    /// Correo del propio buzón al que responde.
    pub responde_a: Option<u64>,
}

/// Destinatarios de un borrador: con formato válido, sin repetir y sin exigir ninguno.
fn destinatarios_de_borrador(b: &Borrador<'_>) -> Resultado<Vec<(&'static str, String)>> {
    let mut lista: Vec<(&'static str, String)> = Vec::new();
    for (papel, direcciones) in [("para", b.para), ("cc", b.cc)] {
        for texto in direcciones {
            let d = dominio::direccion(papel, texto)?;
            if !lista.iter().any(|(_, otra)| *otra == d) {
                lista.push((papel, d));
            }
        }
    }
    if lista.len() > MAXIMO_DESTINATARIOS {
        return Err(ErrorNucleo::validacion(
            "para",
            format!("un correo admite hasta {MAXIMO_DESTINATARIOS} destinatarios"),
        ));
    }
    Ok(lista)
}

/// Texto de un borrador: puede ir vacío, con el mismo máximo que un correo.
fn cuerpo_de_borrador(texto: &str) -> Resultado<String> {
    let c = texto.trim_end();
    if c.chars().count() > MAXIMO_CUERPO {
        return Err(ErrorNucleo::validacion(
            "cuerpo",
            format!("admite hasta {MAXIMO_CUERPO} caracteres"),
        ));
    }
    Ok(c.to_string())
}

impl ServicioCorreo {
    /// Guarda un borrador nuevo y devuelve su identificador (permiso `correo.mi_buzon_usar`).
    pub async fn crear_borrador(&self, actor: &Sujeto, b: &Borrador<'_>) -> Resultado<u64> {
        let asunto = dominio::asunto(b.asunto)?;
        let cuerpo = cuerpo_de_borrador(b.cuerpo)?;
        let lista = destinatarios_de_borrador(b)?;
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !puede_usar_su_buzon(&matriz, actor) {
            return Err(sin_buzon());
        }
        let yo = trabajador_actual(&mut tx, actor).await?;
        let buzon = asegurar_buzon(&mut tx, &yo, actor.usuario_id).await?;
        exigir_activo(&buzon)?;
        let hilo = hilo_de_respuesta(&mut tx, buzon.id, b.responde_a).await?;
        let message_id = nuevo_id_de_borrador()?;
        let id = repo::crear_mensaje(
            &mut tx,
            &DatosMensaje {
                buzon_id: buzon.id,
                sentido: crate::mensajes::SALIENTE,
                message_id: &message_id,
                hilo_id: hilo.as_deref().unwrap_or(&message_id),
                asunto: &asunto,
                cuerpo: &cuerpo,
                momento: Utc::now(),
                carpeta: Carpeta::Borradores.como_texto(),
                leido: true,
                puntuacion_spam: None,
                creado_por: Some(actor.usuario_id),
            },
        )
        .await?;
        guardar_participantes(&mut tx, id, &buzon.direccion, &yo.nombre, &lista).await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Sustituye el contenido de un borrador (permiso `correo.mi_buzon_usar`).
    pub async fn modificar_borrador(
        &self,
        actor: &Sujeto,
        mensaje_id: u64,
        b: &Borrador<'_>,
    ) -> Resultado<()> {
        let asunto = dominio::asunto(b.asunto)?;
        let cuerpo = cuerpo_de_borrador(b.cuerpo)?;
        let lista = destinatarios_de_borrador(b)?;
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !puede_usar_su_buzon(&matriz, actor) {
            return Err(sin_buzon());
        }
        let yo = trabajador_actual(&mut tx, actor).await?;
        let buzon = asegurar_buzon(&mut tx, &yo, actor.usuario_id).await?;
        let fila = borrador_del_buzon(&mut tx, buzon.id, mensaje_id).await?;
        let hilo = match b.responde_a {
            Some(_) => hilo_de_respuesta(&mut tx, buzon.id, b.responde_a).await?,
            None => None,
        };
        repo::actualizar_borrador(
            &mut tx,
            fila.id,
            &asunto,
            &cuerpo,
            Some(hilo.as_deref().unwrap_or(&fila.message_id)),
            Utc::now(),
            actor.usuario_id,
        )
        .await?;
        repo::borrar_participantes(&mut tx, fila.id).await?;
        guardar_participantes(&mut tx, fila.id, &buzon.direccion, &yo.nombre, &lista).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Envía un borrador (permiso `correo.mi_buzon_usar`). Se comprueba como un correo nuevo;
    /// si algo no se admite, el borrador sigue como estaba. Devuelve el identificador de la
    /// copia que queda en «enviados».
    pub async fn enviar_borrador(&self, actor: &Sujeto, mensaje_id: u64) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !puede_usar_su_buzon(&matriz, actor) {
            return Err(denegar_envio(tx, actor, permiso::MI_BUZON_USAR).await);
        }
        let yo = trabajador_actual(&mut tx, actor).await?;
        let buzon = asegurar_buzon(&mut tx, &yo, actor.usuario_id).await?;
        exigir_activo(&buzon)?;
        let fila = borrador_del_buzon(&mut tx, buzon.id, mensaje_id).await?;
        let participantes = repo::participantes(&mut tx, &[fila.id]).await?;
        let por_papel = |papel: &str| -> Vec<String> {
            participantes
                .iter()
                .filter(|p| p.tipo == papel)
                .map(|p| p.email.clone())
                .collect()
        };
        let lista = destinatarios(&por_papel("para"), &por_papel("cc"))?;
        let asunto = dominio::asunto(&fila.asunto)?;
        let cuerpo = dominio::cuerpo(&fila.cuerpo)?;
        // Si el borrador no responde a nada, su hilo es su propio identificador.
        let hilo = fila.hilo_id.clone().filter(|h| *h != fila.message_id);
        let envio = Envio {
            yo: &yo,
            buzon: &buzon,
            asunto: &asunto,
            cuerpo: &cuerpo,
            hilo,
        };
        match entregar(&mut tx, &matriz, actor, &envio, lista).await {
            Ok(id) => {
                repo::borrar_mensaje(&mut tx, fila.id).await?;
                tx.commit().await?;
                Ok(id)
            }
            Err(Fallo::Denegado(p)) => Err(denegar_envio(tx, actor, p).await),
            Err(Fallo::Error(e)) => Err(e),
        }
    }
}

/// El borrador `mensaje_id` del buzón, bloqueado. 404 si no existe; 409 si no es un borrador.
async fn borrador_del_buzon(
    conexion: &mut sqlx::MySqlConnection,
    buzon_id: u64,
    mensaje_id: u64,
) -> Resultado<FilaMensaje> {
    let fila = repo::mensaje_de_buzon(conexion, buzon_id, mensaje_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
    if !es_borrador(&fila) || fila.carpeta != Carpeta::Borradores.como_texto() {
        return Err(ErrorNucleo::Conflicto(
            "ese correo no es un borrador (o está en la papelera)".into(),
        ));
    }
    Ok(fila)
}

async fn guardar_participantes(
    conexion: &mut sqlx::MySqlConnection,
    mensaje_id: u64,
    direccion: &str,
    nombre: &str,
    lista: &[(&'static str, String)],
) -> Resultado<()> {
    let mut participantes: Vec<(&str, &str, Option<&str>)> = vec![("de", direccion, Some(nombre))];
    for (papel, d) in lista {
        participantes.push((papel, d, None));
    }
    repo::crear_participantes(conexion, mensaje_id, &participantes).await
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_borrador_puede_ir_vacio() {
        let b = Borrador::default();
        assert!(destinatarios_de_borrador(&b).expect("vacío").is_empty());
        assert_eq!(cuerpo_de_borrador("").ok().as_deref(), Some(""));
        let para = vec!["sin-arroba".to_string()];
        assert!(
            destinatarios_de_borrador(&Borrador {
                para: &para,
                ..Borrador::default()
            })
            .is_err()
        );
    }
}
