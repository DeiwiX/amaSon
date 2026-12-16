//! Conexión a MariaDB, migraciones y estado de los módulos.
//!
//! - Un único pool compartido (sqlx), dimensionado por configuración.
//! - Migraciones versionadas: primero las del núcleo y luego las de cada módulo activo en orden de
//!   dependencias. Todas comparten la tabla `_sqlx_migrations`; por eso cada fichero lleva prefijo
//!   de fecha y hora y cada migrador ignora las migraciones de los demás.
//! - Las consultas usan siempre parámetros (nunca texto concatenado).
//! - Cada conexión activa el modo SQL estricto, diga lo que diga el servidor: un dato que no
//!   cabe o no es válido da error en lugar de guardarse recortado (RNF-08). También fija la
//!   collation de la sesión en la de las tablas (`utf8mb4_unicode_ci`).

use std::time::Duration;

use sqlx::migrate::Migrator;
use sqlx::mysql::MySqlPoolOptions;
use sqlx::{Connection, Executor, MySqlPool};

use crate::config::ConfigBd;
use crate::errores::{ErrorNucleo, Resultado};
use crate::modulo::DescriptorModulo;
use crate::registro::ModuloActivo;

/// Migraciones propias del núcleo.
pub static MIGRACIONES_NUCLEO: Migrator = sqlx::migrate!("./migraciones");

/// Activa el modo estricto en la sesión, conservando el resto de modos del servidor.
///
/// Sin él, MariaDB recorta los textos largos y ajusta los valores fuera de rango con un simple
/// aviso, y el dato se pierde sin que nadie se entere (RNF-08).
const SQL_MODO_ESTRICTO: &str = "SET SESSION sql_mode = \
     IF(@@SESSION.sql_mode = '', 'STRICT_ALL_TABLES', \
     CONCAT(@@SESSION.sql_mode, ',STRICT_ALL_TABLES'))";

/// Fija el juego de caracteres y la collation de la sesión en los de las tablas, para que los
/// literales y los parámetros se comparen igual en cualquier servidor (los hay con otra collation
/// por defecto, como `utf8mb4_uca1400_ai_ci`).
const SQL_COLLATION: &str = "SET NAMES utf8mb4 COLLATE utf8mb4_unicode_ci";

/// Conexiones que el pool mantiene abiertas aunque no haya peticiones (sin pasar del máximo).
///
/// La BD está fuera de la red local (RNF-18) y abrir una conexión cuesta varios viajes (TCP, TLS,
/// usuario y los `SET` de sesión); con unas pocas siempre abiertas, la primera pantalla tras un
/// rato sin uso no paga ese coste.
const CONEXIONES_ABIERTAS: u32 = 2;

/// Una conexión que lleva más tiempo que esto sin usarse se comprueba (ping) antes de darla, por
/// si el servidor de BD la ha cerrado. Las que se acaban de usar se dan sin comprobar: así cada
/// consulta no paga un viaje de más a la BD remota.
const COMPROBAR_SI_INACTIVA: Duration = Duration::from_secs(30);

/// Las conexiones sin uso se cierran a los 5 minutos (salvo las [`CONEXIONES_ABIERTAS`]).
const CERRAR_SI_INACTIVA: Duration = Duration::from_secs(5 * 60);

/// Crea el pool sin abrir conexiones todavía: el servidor arranca aunque la BD tarde en estar
/// disponible, y `/api/v1/salud` lo refleja.
pub fn crear_pool(cfg: &ConfigBd) -> Resultado<MySqlPool> {
    MySqlPoolOptions::new()
        .max_connections(cfg.max_conexiones)
        .min_connections(CONEXIONES_ABIERTAS.min(cfg.max_conexiones))
        .acquire_timeout(Duration::from_secs(cfg.segundos_espera))
        .idle_timeout(CERRAR_SI_INACTIVA)
        .test_before_acquire(false)
        .before_acquire(|conexion, meta| {
            Box::pin(async move {
                if meta.idle_for < COMPROBAR_SI_INACTIVA {
                    return Ok(true);
                }
                // Si el ping falla, sqlx descarta la conexión y abre otra.
                Ok(conexion.ping().await.is_ok())
            })
        })
        .after_connect(|conexion, _| {
            Box::pin(async move {
                conexion.execute(SQL_MODO_ESTRICTO).await?;
                conexion.execute(SQL_COLLATION).await?;
                Ok(())
            })
        })
        .connect_lazy(&cfg.url)
        .map_err(|e| ErrorNucleo::validacion("AMASON_BD_URL", e.to_string()))
}

/// Comprueba que la BD responde.
pub async fn comprobar(pool: &MySqlPool) -> Resultado<()> {
    sqlx::query("SELECT 1").execute(pool).await?;
    Ok(())
}

async fn aplicar(pool: &MySqlPool, nombre: &str, migrador: &Migrator) -> Resultado<()> {
    // Copia del migrador que ignora las migraciones aplicadas por otros módulos.
    let mut m = Migrator::with_migrations(migrador.iter().cloned().collect());
    m.set_ignore_missing(true);
    m.run(pool)
        .await
        .map_err(|e| ErrorNucleo::Interno(format!("migraciones de {nombre}: {e}")))?;
    tracing::info!(modulo = nombre, "migraciones aplicadas");
    Ok(())
}

/// Aplica las migraciones del núcleo y de los módulos activos, en orden de dependencias.
pub async fn migrar(pool: &MySqlPool, activos: &[ModuloActivo]) -> Resultado<()> {
    aplicar(pool, "nucleo", &MIGRACIONES_NUCLEO).await?;
    for a in activos {
        if let Some(m) = a.modulo.migraciones() {
            aplicar(pool, a.descriptor.codigo, m).await?;
        }
    }
    Ok(())
}

/// Guarda en `nucleo_modulo` qué módulos están registrados y cuáles activos.
/// Desactivar solo pone `activo = FALSE`; no se borra nada.
pub async fn guardar_estado_modulos(
    pool: &MySqlPool,
    registrados: &[DescriptorModulo],
    activos: &[ModuloActivo],
) -> Resultado<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE nucleo_modulo SET activo = FALSE")
        .execute(&mut *tx)
        .await?;
    for d in registrados {
        let activo = activos.iter().any(|a| a.descriptor.codigo == d.codigo);
        sqlx::query(
            "INSERT INTO nucleo_modulo (codigo, nombre, version, activo) VALUES (?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE nombre = VALUES(nombre), version = VALUES(version), \
             activo = VALUES(activo)",
        )
        .bind(d.codigo)
        .bind(d.nombre)
        .bind(d.version.to_string())
        .bind(activo)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}
