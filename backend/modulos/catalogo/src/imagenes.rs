//! Fotos de los artículos **[PROPUESTA · RF-142]**.
//!
//! - Cada artículo tiene como mucho una foto, que se ve en el escaparate del Marketplace, en el
//!   carrito y en la ficha del catálogo. Los requisitos no piden fotos de producto: es una
//!   propuesta para el escaparate de RL2 (RF-142).
//! - La pone o la quita quien puede modificar el artículo (`catalogo.articulos_modificar`).
//! - El formato se reconoce por el contenido (PNG, JPEG, WebP o SVG sin guiones) y el tamaño
//!   máximo es el de las imágenes de contenidos (`contenidos.imagen_max_bytes`, 2 MB).
//! - Verla es público, como el escaparate: la sirve la API sin sesión.
//! - Cada cambio queda en la auditoría con la huella anterior y la nueva (RNF-08).

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::contenidos::{analizar_imagen, imagen_max_bytes, normalizar_texto_alternativo};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::articulos::ENTIDAD;
use crate::repositorio::{self as repo, DatosImagenArticulo};
use crate::servicio::{DEPARTAMENTO_ARTICULOS, ServicioCatalogo, denegar, permitido};
use crate::{CODIGO, permiso};

/// Foto de un artículo, lista para servirla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagenArticulo {
    pub tipo_mime: String,
    /// SHA-256 del contenido, en hexadecimal.
    pub huella: String,
    pub texto_alternativo: String,
    pub datos: Vec<u8>,
}

impl ServicioCatalogo {
    /// Foto de un artículo (público). `NoEncontrado` si el artículo no tiene.
    pub async fn imagen_de_articulo(&self, articulo_id: u64) -> Resultado<ImagenArticulo> {
        let mut conexion = self.pool.acquire().await?;
        let f = repo::imagen_de_articulo(&mut conexion, articulo_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("foto del artículo".into()))?;
        Ok(ImagenArticulo {
            tipo_mime: f.tipo_mime,
            huella: f.huella,
            texto_alternativo: f.texto_alternativo,
            datos: f.datos,
        })
    }

    /// Pone o sustituye la foto de un artículo (permiso `catalogo.articulos_modificar`).
    ///
    /// Sin texto alternativo se usa el nombre del artículo. Devuelve los 16 primeros caracteres
    /// de la huella, que la aplicación pone en la URL para no usar una copia antigua.
    pub async fn poner_imagen_de_articulo(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        datos: &[u8],
        texto_alternativo: Option<&str>,
    ) -> Resultado<String> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_MODIFICAR,
            DEPARTAMENTO_ARTICULOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(articulo_id),
                json!({ "cambio": "foto" }),
                permiso::ARTICULOS_MODIFICAR,
            )
            .await);
        }
        let articulo = repo::articulo_por_id(&mut tx, articulo_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("artículo".into()))?;
        let maximo = imagen_max_bytes(&mut tx).await?;
        let analizada = analizar_imagen(datos, maximo)?;
        let alternativo = normalizar_texto_alternativo(
            texto_alternativo
                .filter(|t| !t.trim().is_empty())
                .unwrap_or(&articulo.nombre),
        )?;
        let anterior = repo::huella_de_imagen(&mut tx, articulo_id).await?;
        repo::guardar_imagen(
            &mut tx,
            articulo_id,
            &DatosImagenArticulo {
                datos,
                tipo_mime: analizada.tipo_mime,
                ancho: analizada.ancho,
                alto: analizada.alto,
                huella: &analizada.huella,
                texto_alternativo: &alternativo,
            },
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ARTICULOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(articulo_id)
                .con_departamento(departamento)
                .con_antes(json!({ "foto_huella": anterior }))
                .con_despues(json!({
                    "foto_huella": analizada.huella,
                    "foto_tipo": analizada.tipo_mime,
                    "foto_bytes": datos.len(),
                    "foto_texto_alternativo": alternativo,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(analizada.huella.chars().take(16).collect())
    }

    /// Quita la foto de un artículo (permiso `catalogo.articulos_modificar`).
    pub async fn quitar_imagen_de_articulo(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_MODIFICAR,
            DEPARTAMENTO_ARTICULOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(articulo_id),
                json!({ "cambio": "quitar_foto" }),
                permiso::ARTICULOS_MODIFICAR,
            )
            .await);
        }
        let anterior = repo::huella_de_imagen(&mut tx, articulo_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("foto del artículo".into()))?;
        repo::quitar_imagen(&mut tx, articulo_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ARTICULOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(articulo_id)
                .con_departamento(departamento)
                .con_antes(json!({ "foto_huella": anterior }))
                .con_despues(json!({ "foto_huella": null })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
