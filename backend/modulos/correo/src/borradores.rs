//! Borradores: correos que el trabajador guarda sin enviar (PI-88, RF-95).
//!
//! Un borrador es una copia en la carpeta «borradores» del buzón de quien lo escribe. Se puede
//! guardar a medias: los destinatarios solo se comprueban al enviarlo, con las mismas reglas que
//! un correo nuevo (RN-19, RN-20). Al enviarlo, el correo queda en «enviados» y el borrador
//! desaparece. Descartarlo es enviarlo a la papelera, de donde se puede restaurar (RNF-08).

use chrono::Utc;
use docs::almacen::Almacen;
use docs::interfaz::{FichaDocumento, FicheroAjeno};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::{ErrorNucleo, Resultado};

use crate::dominio::{self, Carpeta, MAXIMO_CUERPO, MAXIMO_DESTINATARIOS};
use crate::mensajes::{
    Envio, Fallo, cargar_adjuntos, destinatarios, entregar, es_borrador, hilo_de_respuesta,
    nuevo_id_de_borrador,
};
use crate::repositorio::{self as repo, DatosMensaje, FilaMensaje};
use crate::servicio::{ServicioCorreo, buzon_para_escribir, denegar_envio, trabajador_actual};

/// Contenido de un borrador. Todo puede ir vacío.
#[derive(Debug, Clone, Default)]
pub struct Borrador<'a> {
    pub para: &'a [String],
    pub cc: &'a [String],
    pub asunto: &'a str,
    pub cuerpo: &'a str,
    /// Correo del buzón al que responde.
    pub responde_a: Option<u64>,
    /// Buzón de departamento en el que se guarda; `None` = el propio (RF-93).
    pub desde: Option<u64>,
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
        let yo = trabajador_actual(&mut tx, actor).await?;
        let (buzon, nombre) = buzon_para_escribir(&mut tx, &matriz, actor, &yo, b.desde).await?;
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
        guardar_participantes(&mut tx, id, &buzon.direccion, &nombre, &lista).await?;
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
        let yo = trabajador_actual(&mut tx, actor).await?;
        let (buzon, nombre) = buzon_para_escribir(&mut tx, &matriz, actor, &yo, b.desde).await?;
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
        guardar_participantes(&mut tx, fila.id, &buzon.direccion, &nombre, &lista).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Envía un borrador (permiso `correo.mi_buzon_usar`). Se comprueba como un correo nuevo;
    /// si algo no se admite, el borrador sigue como estaba. Devuelve el identificador de la
    /// copia que queda en «enviados».
    pub async fn enviar_borrador(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let yo = trabajador_actual(&mut tx, actor).await?;
        let (buzon, nombre) = match buzon_para_escribir(&mut tx, &matriz, actor, &yo, buzon).await {
            Ok(b) => b,
            Err(ErrorNucleo::Prohibido { permiso }) => {
                return Err(denegar_envio(tx, actor, &permiso).await);
            }
            Err(e) => return Err(e),
        };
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
        let adjuntos: Vec<u64> = repo::adjuntos_de(&mut tx, &[fila.id])
            .await?
            .into_iter()
            .map(|(_, d)| d)
            .collect();
        let envio = Envio {
            adjuntos: &adjuntos,
            nombre: &nombre,
            buzon: &buzon,
            asunto: &asunto,
            cuerpo: &cuerpo,
            hilo,
            admitido: None,
        };
        match entregar(&mut tx, &matriz, actor, &envio, lista, self.por_smtp()).await {
            Ok(id) => {
                repo::borrar_mensaje(&mut tx, fila.id).await?;
                tx.commit().await?;
                self.despachar_entregas();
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

/// Tamaño máximo de los adjuntos de un correo, sumados (25 MiB), como Gmail (PI-88, validado por
/// el Product Owner el 16 dic 2026).
pub const MAXIMO_ADJUNTOS_BYTES: u64 = 25 * 1024 * 1024;
/// Número máximo de adjuntos de un correo (PI-88, validado el 16 dic 2026).
pub const MAXIMO_ADJUNTOS: usize = 20;

/// Fichero que se adjunta a un borrador.
#[derive(Debug, Clone)]
pub struct FicheroAdjunto<'a> {
    pub nombre: &'a str,
    pub tipo_mime: Option<&'a str>,
    pub contenido: &'a [u8],
}

impl ServicioCorreo {
    /// Adjunta un fichero a un borrador y devuelve el identificador de su documento
    /// (permiso `correo.mi_buzon_usar`, o `correo.buzon_departamento_usar` con `buzon`).
    ///
    /// El fichero se guarda en la gestión documental (`correo_adjunto` → `docs_documento`); al
    /// enviar el borrador, todas las copias enlazan el mismo documento.
    pub async fn adjuntar(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
        almacen: &Almacen,
        fichero: &FicheroAdjunto<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let yo = trabajador_actual(&mut tx, actor).await?;
        let (buzon, _) = buzon_para_escribir(&mut tx, &matriz, actor, &yo, buzon).await?;
        let fila = borrador_del_buzon(&mut tx, buzon.id, mensaje_id).await?;
        let actuales = cargar_adjuntos(&mut tx, &[fila.id]).await?;
        if actuales.len() >= MAXIMO_ADJUNTOS {
            return Err(ErrorNucleo::validacion(
                "adjunto",
                format!("un correo admite hasta {MAXIMO_ADJUNTOS} adjuntos"),
            ));
        }
        let ocupado: u64 = actuales.iter().map(|(_, a)| a.tamano_bytes).sum();
        if ocupado + fichero.contenido.len() as u64 > MAXIMO_ADJUNTOS_BYTES {
            return Err(ErrorNucleo::validacion(
                "adjunto",
                "los adjuntos de un correo no pueden pasar de 25 MB en total",
            ));
        }
        let documento = docs::interfaz::guardar_documento(
            &mut tx,
            almacen,
            &FicheroAjeno {
                modulo: crate::CODIGO,
                nombre: fichero.nombre,
                tipo_mime: fichero.tipo_mime,
                contenido: fichero.contenido,
                subido_por: Some(actor.usuario_id),
                departamento_id: buzon.departamento_id,
            },
        )
        .await?;
        repo::crear_adjunto(&mut tx, fila.id, documento).await?;
        tx.commit().await?;
        Ok(documento)
    }

    /// Quita un adjunto de un borrador. El documento se conserva (RNF-08).
    pub async fn quitar_adjunto(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
        documento_id: u64,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let yo = trabajador_actual(&mut tx, actor).await?;
        let (buzon, _) = buzon_para_escribir(&mut tx, &matriz, actor, &yo, buzon).await?;
        let fila = borrador_del_buzon(&mut tx, buzon.id, mensaje_id).await?;
        if !repo::quitar_adjunto(&mut tx, fila.id, documento_id).await? {
            return Err(ErrorNucleo::NoEncontrado("adjunto".into()));
        }
        tx.commit().await?;
        Ok(())
    }

    /// Descarga un adjunto de un correo del buzón (quien ve el correo ve sus adjuntos).
    /// Comprueba la huella del fichero (RNF-08).
    pub async fn descargar_adjunto(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
        documento_id: u64,
        almacen: &Almacen,
    ) -> Resultado<(FichaDocumento, Vec<u8>)> {
        let mut conexion = self.pool.acquire().await?;
        let no_existe = || ErrorNucleo::NoEncontrado("adjunto".into());
        let buzon_id = self
            .buzon_existente(&mut conexion, actor, buzon)
            .await?
            .ok_or_else(no_existe)?;
        repo::mensaje_de_buzon(&mut conexion, buzon_id, mensaje_id, false)
            .await?
            .ok_or_else(no_existe)?;
        if !repo::adjuntos_de(&mut conexion, &[mensaje_id])
            .await?
            .iter()
            .any(|(_, d)| *d == documento_id)
        {
            return Err(no_existe());
        }
        docs::interfaz::contenido_documento(&mut conexion, almacen, documento_id).await
    }
}
