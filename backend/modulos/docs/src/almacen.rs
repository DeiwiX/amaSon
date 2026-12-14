//! Almacén de los ficheros de los documentos.
//!
//! La base de datos guarda la ficha y las versiones; el contenido de cada versión se guarda aquí
//! con la clave de `docs_version.clave_objeto` (D-08).
//!
//! **[PROVISIONAL] (D-08, PI-96):** de momento los ficheros se guardan en un directorio del
//! servidor (`AMASON_DOCS_DIRECTORIO`). El destino acordado es MinIO, compatible con S3, que ya
//! está en `despliegue/docker-compose.yml`; cuando se añada su adaptador, esta interfaz no cambia
//! y basta con copiar el directorio al cubo con las mismas claves.
//!
//! Para no perder nada (RNF-08), cada fichero se escribe primero con otro nombre, se vuelca a
//! disco y solo entonces se renombra; un fichero existente nunca se sobrescribe.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use nucleo::{ErrorNucleo, Resultado};

/// Directorio por defecto, relativo al directorio desde el que se arranca el servidor.
pub const DIRECTORIO_POR_DEFECTO: &str = "datos/documentos";

/// Almacén de ficheros. Se clona barato: comparte la ruta.
#[derive(Debug, Clone)]
pub struct Almacen {
    raiz: Arc<PathBuf>,
}

impl Almacen {
    /// Almacén en el directorio indicado. El directorio se crea al guardar el primer fichero.
    pub fn new(raiz: impl Into<PathBuf>) -> Self {
        Self {
            raiz: Arc::new(raiz.into()),
        }
    }

    /// Directorio raíz del almacén.
    pub fn raiz(&self) -> &Path {
        &self.raiz
    }

    /// Ruta del fichero de una clave. Las claves las genera el módulo
    /// ([`crate::dominio::clave_objeto`]), pero se comprueban igualmente para que nunca salgan
    /// del directorio del almacén.
    fn ruta(&self, clave: &str) -> Resultado<PathBuf> {
        let valida = !clave.is_empty()
            && clave.split('/').all(|parte| {
                !parte.is_empty()
                    && parte != "."
                    && parte != ".."
                    && parte
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            });
        if !valida {
            return Err(ErrorNucleo::Interno(format!(
                "clave de almacén no válida: {clave}"
            )));
        }
        Ok(self.raiz.join(clave))
    }

    /// Guarda un fichero nuevo. Falla si ya existe uno con esa clave.
    pub async fn guardar(&self, clave: &str, contenido: Vec<u8>) -> Resultado<()> {
        let ruta = self.ruta(clave)?;
        en_hilo(move || guardar_en_disco(&ruta, &contenido)).await
    }

    /// Lee el contenido completo de un fichero.
    pub async fn leer(&self, clave: &str) -> Resultado<Vec<u8>> {
        let ruta = self.ruta(clave)?;
        en_hilo(move || {
            std::fs::read(&ruta).map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => ErrorNucleo::Interno(format!(
                    "falta en el almacén el fichero {}",
                    ruta.display()
                )),
                _ => ErrorNucleo::NoDisponible(format!("almacén de documentos: {e}")),
            })
        })
        .await
    }

    /// Borra un fichero. Si ya no existe, no es un error.
    pub async fn borrar(&self, clave: &str) -> Resultado<()> {
        let ruta = self.ruta(clave)?;
        en_hilo(move || match std::fs::remove_file(&ruta) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(ErrorNucleo::NoDisponible(format!(
                "almacén de documentos: {e}"
            ))),
        })
        .await
    }
}

/// Ejecuta una operación de disco fuera de los hilos que atienden peticiones.
async fn en_hilo<T: Send + 'static>(
    f: impl FnOnce() -> Resultado<T> + Send + 'static,
) -> Resultado<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| ErrorNucleo::Interno(format!("almacén de documentos: {e}")))?
}

fn guardar_en_disco(ruta: &Path, contenido: &[u8]) -> Resultado<()> {
    let no_disponible =
        |e: std::io::Error| ErrorNucleo::NoDisponible(format!("almacén de documentos: {e}"));
    if let Some(carpeta) = ruta.parent() {
        std::fs::create_dir_all(carpeta).map_err(no_disponible)?;
    }
    if ruta.exists() {
        return Err(ErrorNucleo::Interno(format!(
            "ya existe en el almacén el fichero {}",
            ruta.display()
        )));
    }
    let mut parcial = ruta.as_os_str().to_owned();
    parcial.push(".parcial");
    let parcial = PathBuf::from(parcial);
    let resultado = (|| {
        let mut fichero = std::fs::File::create(&parcial)?;
        fichero.write_all(contenido)?;
        fichero.sync_all()?;
        std::fs::rename(&parcial, ruta)
    })();
    if let Err(e) = resultado {
        let _ = std::fs::remove_file(&parcial);
        return Err(no_disponible(e));
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn temporal(nombre: &str) -> PathBuf {
        let ruta = std::env::temp_dir().join(format!(
            "amason-docs-almacen-{nombre}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&ruta);
        ruta
    }

    #[tokio::test]
    async fn guarda_lee_y_borra() {
        let raiz = temporal("ciclo");
        let almacen = Almacen::new(&raiz);
        almacen
            .guardar("documentos/1/v1-abc", b"hola".to_vec())
            .await
            .expect("guarda");
        assert_eq!(
            almacen.leer("documentos/1/v1-abc").await.expect("lee"),
            b"hola"
        );
        // Nunca se sobrescribe un fichero.
        assert!(
            almacen
                .guardar("documentos/1/v1-abc", b"otro".to_vec())
                .await
                .is_err()
        );
        almacen.borrar("documentos/1/v1-abc").await.expect("borra");
        almacen
            .borrar("documentos/1/v1-abc")
            .await
            .expect("borrar dos veces no falla");
        assert!(almacen.leer("documentos/1/v1-abc").await.is_err());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[tokio::test]
    async fn rechaza_claves_que_salen_del_directorio() {
        let almacen = Almacen::new(temporal("claves"));
        for mala in ["", "../fuera", "a/../../b", "/absoluta", "a//b", "a b"] {
            assert!(almacen.leer(mala).await.is_err(), "{mala}");
        }
    }
}
