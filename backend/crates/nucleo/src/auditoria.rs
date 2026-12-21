//! Registro de auditoría de cambios y accesos (RF-106, RNF-08).
//!
//! Cada módulo anota aquí lo que hace, dentro de la misma transacción que el cambio, para que no
//! pueda quedar un cambio sin su apunte. La tabla `nucleo_auditoria` solo admite inserciones y
//! los apuntes se conservan un año (parámetro `auditoria.retencion_dias`, PI-94).
//!
//! Cada apunte puede llevar el departamento del dato afectado, para que un jefe consulte la
//! auditoría de su departamento (requisitos §8.1, regla 11). Quién puede consultar qué lo decide
//! el módulo de identidad; aquí [`consultar`] solo aplica el filtro que recibe.
//!
//! En los apuntes nunca se guardan contraseñas, tokens ni sus hashes.

use chrono::{DateTime, Utc};
use sqlx::{MySql, MySqlConnection, QueryBuilder};

use crate::errores::Resultado;
use crate::orden::{CampoOrden, Orden};

const ORDEN_AUDITORIA: &[CampoOrden] = &[
    CampoOrden {
        nombre: "momento",
        columna: "momento",
    },
    CampoOrden {
        nombre: "modulo",
        columna: "modulo",
    },
    CampoOrden {
        nombre: "accion",
        columna: "accion",
    },
    CampoOrden {
        nombre: "resultado",
        columna: "resultado",
    },
];

/// Qué se hizo. Coincide con el `ENUM` de la columna `accion`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    Acceso,
    Consulta,
    Alta,
    Modificacion,
    Baja,
    Eliminacion,
    Descarga,
    Permiso,
    InicioSesion,
    FalloSesion,
    /// Cierre de sesión, en la aplicación o por SFTP (hoja del cliente, bloque 4).
    CierreSesion,
    /// Correo enviado (hoja del cliente, bloque 4).
    Envio,
    /// Correo recibido (hoja del cliente, bloque 4).
    Recepcion,
}

impl Accion {
    pub fn como_texto(self) -> &'static str {
        match self {
            Accion::Acceso => "acceso",
            Accion::Consulta => "consulta",
            Accion::Alta => "alta",
            Accion::Modificacion => "modificacion",
            Accion::Baja => "baja",
            Accion::Eliminacion => "eliminacion",
            Accion::Descarga => "descarga",
            Accion::Permiso => "permiso",
            Accion::InicioSesion => "inicio_sesion",
            Accion::FalloSesion => "fallo_sesion",
            Accion::CierreSesion => "cierre_sesion",
            Accion::Envio => "envio",
            Accion::Recepcion => "recepcion",
        }
    }

    /// Interpreta el valor guardado en la base de datos.
    pub fn desde_texto(t: &str) -> Option<Self> {
        [
            Accion::Acceso,
            Accion::Consulta,
            Accion::Alta,
            Accion::Modificacion,
            Accion::Baja,
            Accion::Eliminacion,
            Accion::Descarga,
            Accion::Permiso,
            Accion::InicioSesion,
            Accion::FalloSesion,
            Accion::CierreSesion,
            Accion::Envio,
            Accion::Recepcion,
        ]
        .into_iter()
        .find(|a| a.como_texto() == t)
    }
}

/// Cómo terminó. Coincide con el `ENUM` de la columna `resultado`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResultadoAccion {
    #[default]
    Ok,
    Denegado,
    Error,
}

impl ResultadoAccion {
    pub fn como_texto(self) -> &'static str {
        match self {
            ResultadoAccion::Ok => "ok",
            ResultadoAccion::Denegado => "denegado",
            ResultadoAccion::Error => "error",
        }
    }

    /// Interpreta el valor guardado en la base de datos.
    pub fn desde_texto(t: &str) -> Option<Self> {
        [
            ResultadoAccion::Ok,
            ResultadoAccion::Denegado,
            ResultadoAccion::Error,
        ]
        .into_iter()
        .find(|r| r.como_texto() == t)
    }
}

/// Grupo de apuntes para el filtro «tipo» de la consulta (hoja del cliente, bloque 4): junta
/// las acciones y módulos que una persona busca a la vez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoApunte {
    /// Inicios de sesión, cierres e intentos fallidos (aplicación y SFTP).
    Sesion,
    /// Correos enviados y recibidos, y los que no se dejaron enviar o se descartaron.
    Correo,
    /// Lo que se hace por SFTP: entrar (y los intentos fallidos), salir, subir, bajar,
    /// renombrar, borrar y crear carpetas.
    Ftp,
    /// Gestión documental.
    Documentos,
    /// Altas, cambios, bajas y eliminaciones de datos.
    Datos,
    /// Concesión y retirada de roles, permisos y privilegios.
    Permisos,
    /// Consultas, accesos y descargas.
    Consultas,
}

impl TipoApunte {
    pub const TODOS: [TipoApunte; 7] = [
        TipoApunte::Sesion,
        TipoApunte::Correo,
        TipoApunte::Ftp,
        TipoApunte::Documentos,
        TipoApunte::Datos,
        TipoApunte::Permisos,
        TipoApunte::Consultas,
    ];

    pub fn como_texto(self) -> &'static str {
        match self {
            TipoApunte::Sesion => "sesion",
            TipoApunte::Correo => "correo",
            TipoApunte::Ftp => "ftp",
            TipoApunte::Documentos => "documentos",
            TipoApunte::Datos => "datos",
            TipoApunte::Permisos => "permisos",
            TipoApunte::Consultas => "consultas",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|x| x.como_texto() == t)
    }

    /// Condición SQL sobre `nucleo_auditoria`; solo con literales fijos.
    fn condicion(self) -> &'static str {
        match self {
            TipoApunte::Sesion => "accion IN ('inicio_sesion', 'fallo_sesion', 'cierre_sesion')",
            TipoApunte::Correo => {
                "(modulo = 'correo' AND (accion IN ('envio', 'recepcion') \
                 OR entidad = 'correo_mensaje'))"
            }
            TipoApunte::Ftp => {
                "(modulo = 'sftp' OR JSON_VALUE(valores_despues, '$.canal') = 'sftp')"
            }
            TipoApunte::Documentos => "modulo = 'docs'",
            TipoApunte::Datos => "accion IN ('alta', 'modificacion', 'baja', 'eliminacion')",
            TipoApunte::Permisos => "accion = 'permiso'",
            TipoApunte::Consultas => "accion IN ('acceso', 'consulta', 'descarga')",
        }
    }
}

/// Un apunte de auditoría.
#[derive(Debug, Clone)]
pub struct Apunte<'a> {
    /// Quién; `None` en procesos automáticos o cuando no se conoce (inicio de sesión fallido).
    pub usuario_id: Option<u64>,
    /// Código del módulo que registra.
    pub modulo: &'a str,
    pub accion: Accion,
    /// Tabla u objeto afectado.
    pub entidad: &'a str,
    /// Identificador del registro afectado.
    pub entidad_id: Option<String>,
    /// Departamento del dato afectado, si lo tiene.
    pub departamento_id: Option<u64>,
    /// Estado anterior y posterior, sin datos secretos.
    pub valores_antes: Option<serde_json::Value>,
    pub valores_despues: Option<serde_json::Value>,
    pub ip: Option<&'a str>,
    pub resultado: ResultadoAccion,
}

impl<'a> Apunte<'a> {
    /// Apunte mínimo; el resto de campos se rellenan con los métodos `con_*`.
    pub fn new(modulo: &'a str, accion: Accion, entidad: &'a str) -> Self {
        Self {
            usuario_id: None,
            modulo,
            accion,
            entidad,
            entidad_id: None,
            departamento_id: None,
            valores_antes: None,
            valores_despues: None,
            ip: None,
            resultado: ResultadoAccion::Ok,
        }
    }

    pub fn con_usuario(mut self, usuario_id: u64) -> Self {
        self.usuario_id = Some(usuario_id);
        self
    }

    pub fn con_entidad_id(mut self, id: impl ToString) -> Self {
        self.entidad_id = Some(id.to_string());
        self
    }

    /// Departamento del dato afectado (`None` si no pertenece a ninguno).
    pub fn con_departamento(mut self, departamento_id: Option<u64>) -> Self {
        self.departamento_id = departamento_id;
        self
    }

    pub fn con_antes(mut self, valores: serde_json::Value) -> Self {
        self.valores_antes = Some(valores);
        self
    }

    pub fn con_despues(mut self, valores: serde_json::Value) -> Self {
        self.valores_despues = Some(valores);
        self
    }

    pub fn con_ip(mut self, ip: Option<&'a str>) -> Self {
        self.ip = ip;
        self
    }

    pub fn con_resultado(mut self, resultado: ResultadoAccion) -> Self {
        self.resultado = resultado;
        self
    }
}

/// Inserta el apunte usando la conexión (normalmente, la transacción) del llamante.
pub async fn registrar(conexion: &mut MySqlConnection, apunte: &Apunte<'_>) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO nucleo_auditoria \
         (usuario_id, modulo, accion, entidad, entidad_id, departamento_id, valores_antes, \
          valores_despues, ip, resultado) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(apunte.usuario_id)
    .bind(apunte.modulo)
    .bind(apunte.accion.como_texto())
    .bind(apunte.entidad)
    .bind(apunte.entidad_id.as_deref())
    .bind(apunte.departamento_id)
    .bind(apunte.valores_antes.as_ref().map(ToString::to_string))
    .bind(apunte.valores_despues.as_ref().map(ToString::to_string))
    .bind(apunte.ip)
    .bind(apunte.resultado.como_texto())
    .execute(conexion)
    .await?;
    Ok(())
}

/// Indica si ya hay un apunte denegado de este usuario desde ese instante. Sirve para no apuntar
/// dos veces una lectura denegada que el propio módulo ya ha registrado.
pub async fn hay_denegado_desde(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    desde: DateTime<Utc>,
) -> Resultado<bool> {
    let hay: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM nucleo_auditoria \
         WHERE usuario_id = ? AND resultado = 'denegado' AND momento >= ?)",
    )
    .bind(usuario_id)
    .bind(desde)
    .fetch_one(conexion)
    .await?;
    Ok(hay != 0)
}

/// A qué apuntes se limita una consulta: los de datos de esos departamentos y los hechos por
/// esos usuarios. Con las dos listas vacías no se ve ninguno.
#[derive(Debug, Clone, Copy)]
pub struct Limite<'a> {
    pub departamentos: &'a [u64],
    pub usuarios: &'a [u64],
}

/// Filtros y página de una consulta de auditoría. Lo que va a `None` no filtra.
#[derive(Debug, Clone, Default)]
pub struct FiltroAuditoria<'a> {
    pub orden: Orden,
    /// Desde este instante, incluido.
    pub desde: Option<DateTime<Utc>>,
    /// Hasta este instante, excluido.
    pub hasta: Option<DateTime<Utc>>,
    pub usuario_id: Option<u64>,
    pub modulo: Option<&'a str>,
    pub accion: Option<Accion>,
    pub entidad: Option<&'a str>,
    pub entidad_id: Option<&'a str>,
    pub departamento_id: Option<u64>,
    pub resultado: Option<ResultadoAccion>,
    /// Grupo de apuntes (hoja del cliente, bloque 4).
    pub tipo: Option<TipoApunte>,
    /// Solo lo que no salió bien: `denegado` o `error`.
    pub fallidos: bool,
    /// Si se indica, solo se devuelven los apuntes que caen dentro del límite.
    pub limite: Option<Limite<'a>>,
    /// Filas que se devuelven como máximo.
    pub maximo: u32,
    /// Filas que se saltan.
    pub desplazamiento: u64,
}

/// Apunte leído de la tabla.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaAuditoria {
    pub id: u64,
    pub momento: DateTime<Utc>,
    pub usuario_id: Option<u64>,
    pub modulo: String,
    pub accion: String,
    pub entidad: String,
    pub entidad_id: Option<String>,
    pub departamento_id: Option<u64>,
    /// JSON en texto, tal como se guardó.
    pub valores_antes: Option<String>,
    pub valores_despues: Option<String>,
    pub ip: Option<String>,
    pub resultado: String,
}

fn filtrar<'a>(consulta: &mut QueryBuilder<MySql>, filtro: &FiltroAuditoria<'a>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(desde) = filtro.desde {
        consulta.push(" AND momento >= ").push_bind(desde);
    }
    if let Some(hasta) = filtro.hasta {
        consulta.push(" AND momento < ").push_bind(hasta);
    }
    if let Some(usuario) = filtro.usuario_id {
        consulta.push(" AND usuario_id = ").push_bind(usuario);
    }
    if let Some(modulo) = filtro.modulo {
        consulta
            .push(" AND modulo = ")
            .push_bind(modulo.to_string());
    }
    if let Some(accion) = filtro.accion {
        consulta
            .push(" AND accion = ")
            .push_bind(accion.como_texto());
    }
    if let Some(entidad) = filtro.entidad {
        consulta
            .push(" AND entidad = ")
            .push_bind(entidad.to_string());
    }
    if let Some(entidad_id) = filtro.entidad_id {
        consulta
            .push(" AND entidad_id = ")
            .push_bind(entidad_id.to_string());
    }
    if let Some(departamento) = filtro.departamento_id {
        consulta
            .push(" AND departamento_id = ")
            .push_bind(departamento);
    }
    if let Some(resultado) = filtro.resultado {
        consulta
            .push(" AND resultado = ")
            .push_bind(resultado.como_texto());
    }
    if let Some(tipo) = filtro.tipo {
        consulta.push(" AND ").push(tipo.condicion());
    }
    if filtro.fallidos {
        consulta.push(" AND resultado <> 'ok'");
    }
    if let Some(limite) = filtro.limite {
        consulta.push(" AND (1 = 0");
        for (columna, ids) in [
            ("departamento_id", limite.departamentos),
            ("usuario_id", limite.usuarios),
        ] {
            if ids.is_empty() {
                continue;
            }
            consulta.push(" OR ").push(columna).push(" IN (");
            let mut lista = consulta.separated(", ");
            for id in ids {
                lista.push_bind(*id);
            }
            consulta.push(")");
        }
        consulta.push(")");
    }
}

/// Lee apuntes, del más reciente al más antiguo, y devuelve también cuántos cumplen el filtro.
pub async fn consultar(
    conexion: &mut MySqlConnection,
    filtro: &FiltroAuditoria<'_>,
) -> Resultado<(Vec<FilaAuditoria>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM nucleo_auditoria");
    filtrar(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(
        "SELECT id, momento, usuario_id, modulo, accion, entidad, entidad_id, departamento_id, \
         valores_antes, valores_despues, ip, resultado FROM nucleo_auditoria",
    );
    filtrar(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("momento DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.maximo)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaAuditoria>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Valida el orden del listado de auditoría antes de consultar la base de datos.
pub fn orden_listado(texto: Option<&str>) -> Resultado<Orden> {
    Orden::analizar(texto, ORDEN_AUDITORIA)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn textos_del_enum_de_bd() {
        assert_eq!(Accion::InicioSesion.como_texto(), "inicio_sesion");
        assert_eq!(Accion::FalloSesion.como_texto(), "fallo_sesion");
        assert_eq!(ResultadoAccion::default().como_texto(), "ok");
        let a = Apunte::new("ident", Accion::Alta, "ident_usuario")
            .con_usuario(1)
            .con_entidad_id(7)
            .con_resultado(ResultadoAccion::Denegado);
        assert_eq!(a.entidad_id.as_deref(), Some("7"));
        assert_eq!(a.resultado.como_texto(), "denegado");
        assert_eq!(a.departamento_id, None);
        assert_eq!(a.con_departamento(Some(3)).departamento_id, Some(3));
        assert_eq!(Accion::desde_texto("descarga"), Some(Accion::Descarga));
        assert_eq!(Accion::desde_texto("otra"), None);
    }
}
