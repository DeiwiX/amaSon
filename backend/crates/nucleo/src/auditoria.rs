//! Registro de auditoría de cambios y accesos (RF-106, RNF-08).
//!
//! Cada módulo anota aquí lo que hace, dentro de la misma transacción que el cambio, para que no
//! pueda quedar un cambio sin su apunte. La tabla `nucleo_auditoria` solo admite inserciones. El
//! plazo de conservación (un año, parámetro `auditoria.retencion_dias`) es provisional: PI-94.
//!
//! En los apuntes nunca se guardan contraseñas, tokens ni sus hashes.

use sqlx::MySqlConnection;

use crate::errores::Resultado;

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
        }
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
         (usuario_id, modulo, accion, entidad, entidad_id, valores_antes, valores_despues, ip, resultado) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(apunte.usuario_id)
    .bind(apunte.modulo)
    .bind(apunte.accion.como_texto())
    .bind(apunte.entidad)
    .bind(apunte.entidad_id.as_deref())
    .bind(apunte.valores_antes.as_ref().map(ToString::to_string))
    .bind(apunte.valores_despues.as_ref().map(ToString::to_string))
    .bind(apunte.ip)
    .bind(apunte.resultado.como_texto())
    .execute(conexion)
    .await?;
    Ok(())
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
    }
}
