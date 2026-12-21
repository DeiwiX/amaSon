//! Acceso a datos de «Clientes, proveedores y solicitudes».
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `terceros_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública.
//!
//! Todas las funciones reciben la conexión del llamante para ejecutarse dentro de su transacción.

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::Resultado;
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

use crate::dominio::Direccion;

pub(crate) const ORDEN_SOLICITUDES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "recibida_en",
        columna: "creado_en",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
    CampoOrden {
        nombre: "tipo",
        columna: "tipo",
    },
    CampoOrden {
        nombre: "nombre",
        columna: "nombre",
    },
    CampoOrden {
        nombre: "email",
        columna: "email",
    },
];

pub(crate) const ORDEN_PROVEEDORES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "razon_social",
        columna: "razon_social",
    },
    CampoOrden {
        nombre: "email",
        columna: "email",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
];

pub(crate) const ORDEN_CLIENTES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "nombre",
        columna: "nombre",
    },
    CampoOrden {
        nombre: "apellidos",
        columna: "apellidos",
    },
    CampoOrden {
        nombre: "email",
        columna: "email",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
    CampoOrden {
        nombre: "tipo",
        columna: "tipo",
    },
];

/// Ficha de cliente tal como está guardada, con su dirección de facturación predeterminada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaCliente {
    pub id: u64,
    pub codigo: String,
    pub tipo: String,
    pub nombre: String,
    pub apellidos: Option<String>,
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: String,
    pub usuario_id: Option<u64>,
    pub es_comercial: bool,
    pub es_logistico: bool,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
}

const SELECT_CLIENTE: &str = "SELECT id, codigo, CAST(tipo AS CHAR) AS tipo, nombre, apellidos, \
     documento_fiscal, email, telefono, usuario_id, es_comercial, es_logistico, \
     CAST(estado AS CHAR) AS estado, fecha_alta, fecha_baja, motivo_baja FROM terceros_cliente";

/// Un cliente por su identificador.
pub async fn cliente_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaCliente>> {
    let mut consulta = QueryBuilder::new(SELECT_CLIENTE);
    consulta.push(" WHERE id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaCliente>()
        .fetch_optional(conexion)
        .await?)
}

/// Como [`cliente_por_id`], pero bloquea la fila hasta el final de la transacción.
pub async fn cliente_por_id_bloqueando(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaCliente>> {
    let mut consulta = QueryBuilder::new(SELECT_CLIENTE);
    consulta
        .push(" WHERE id = ")
        .push_bind(id)
        .push(" FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaCliente>()
        .fetch_optional(conexion)
        .await?)
}

/// Qué dato único tiene ya otro cliente distinto de `salvo`: `documento_fiscal`, `email` o nada.
pub async fn duplicado_de_cliente(
    conexion: &mut MySqlConnection,
    documento_fiscal: &str,
    email: &str,
    salvo: Option<u64>,
) -> Resultado<Option<&'static str>> {
    let filas: Vec<(String, String)> = sqlx::query_as(
        "SELECT documento_fiscal, email FROM terceros_cliente \
         WHERE (documento_fiscal = ? OR email = ?) AND id <> ?",
    )
    .bind(documento_fiscal)
    .bind(email)
    .bind(salvo.unwrap_or(0))
    .fetch_all(conexion)
    .await?;
    Ok(if filas.iter().any(|f| f.0 == documento_fiscal) {
        Some("documento_fiscal")
    } else if filas.is_empty() {
        None
    } else {
        Some("email")
    })
}

/// Datos de una ficha de cliente ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosCliente<'a> {
    pub nombre: &'a str,
    pub apellidos: Option<&'a str>,
    pub documento_fiscal: &'a str,
    pub email: &'a str,
    pub telefono: &'a str,
    pub es_comercial: bool,
    pub es_logistico: bool,
}

/// Inserta un cliente y le pone su código `CLI-000123` (PI-97). Devuelve su id y su código.
pub async fn crear_cliente(
    conexion: &mut MySqlConnection,
    tipo: &str,
    datos: &DatosCliente<'_>,
    creado_por: u64,
) -> Resultado<(u64, String)> {
    // El código sale del id, que no se conoce hasta insertar: se inserta con uno provisional
    // único y se fija en la misma transacción.
    let r = sqlx::query(
        "INSERT INTO terceros_cliente \
         (codigo, tipo, nombre, apellidos, documento_fiscal, email, telefono, es_comercial, \
          es_logistico, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(tipo)
    .bind(datos.nombre)
    .bind(datos.apellidos)
    .bind(datos.documento_fiscal)
    .bind(datos.email)
    .bind(datos.telefono)
    .bind(datos.es_comercial)
    .bind(datos.es_logistico)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let codigo = format!("CLI-{id:06}");
    sqlx::query("UPDATE terceros_cliente SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo))
}

/// Guarda los datos de la ficha de un cliente.
pub async fn modificar_cliente(
    conexion: &mut MySqlConnection,
    id: u64,
    datos: &DatosCliente<'_>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE terceros_cliente SET nombre = ?, apellidos = ?, documento_fiscal = ?, email = ?, \
         telefono = ?, es_comercial = ?, es_logistico = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(datos.nombre)
    .bind(datos.apellidos)
    .bind(datos.documento_fiscal)
    .bind(datos.email)
    .bind(datos.telefono)
    .bind(datos.es_comercial)
    .bind(datos.es_logistico)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Da de baja a un cliente, con fecha de hoy, o lo reactiva (`motivo` solo cuenta en la baja).
pub async fn cambiar_estado_cliente(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE terceros_cliente SET estado = IF(?, 'baja', 'alta'), \
         fecha_baja = IF(?, UTC_DATE(), NULL), motivo_baja = IF(?, ?, NULL), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(baja)
    .bind(baja)
    .bind(baja)
    .bind(motivo)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Filtros del listado de clientes.
#[derive(Debug, Clone)]
pub struct FiltroClientes<'a> {
    pub orden: Orden,
    pub estado: Option<&'a str>,
    pub tipo: Option<&'a str>,
    pub buscar: Option<&'a str>,
    pub poblacion: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_clientes(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroClientes<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(estado) = filtro.estado {
        consulta
            .push(" AND estado = ")
            .push_bind(estado.to_string());
    }
    if let Some(tipo) = filtro.tipo {
        consulta.push(" AND tipo = ").push_bind(tipo.to_string());
    }
    if let Some(texto) = filtro.buscar {
        // Los comodines del usuario se buscan como texto literal.
        let patron = format!(
            "%{}%",
            texto
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        consulta.push(" AND (");
        for (i, columna) in ["nombre", "apellidos", "email", "codigo", "documento_fiscal"]
            .iter()
            .enumerate()
        {
            if i > 0 {
                consulta.push(" OR ");
            }
            consulta
                .push(*columna)
                .push(" LIKE ")
                .push_bind(patron.clone());
        }
        consulta.push(")");
    }
    if let Some(poblacion) = filtro.poblacion {
        consulta
            .push(
                " AND EXISTS (SELECT 1 FROM terceros_cliente_direccion cd \
                 JOIN terceros_direccion d ON d.id = cd.direccion_id \
                 WHERE cd.cliente_id = terceros_cliente.id AND d.localidad = ",
            )
            .push_bind(poblacion.to_string())
            .push(")");
    }
}

/// Página del listado de clientes, ordenada por nombre, y el total que cumple el filtro.
pub async fn listar_clientes(
    conexion: &mut MySqlConnection,
    filtro: &FiltroClientes<'_>,
) -> Resultado<(Vec<FilaCliente>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM terceros_cliente");
    condiciones_clientes(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_CLIENTE);
    condiciones_clientes(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("nombre, apellidos, id"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaCliente>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

// ---------------------------------------------------------------------------------------------
// Direcciones
// ---------------------------------------------------------------------------------------------

/// Dirección guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaDireccion {
    pub id: u64,
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    pub pais: String,
}

/// Dirección de facturación predeterminada de un cliente, si la tiene.
pub async fn direccion_de_facturacion(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Option<FilaDireccion>> {
    Ok(sqlx::query_as::<_, FilaDireccion>(
        "SELECT d.id, d.linea1, d.linea2, d.codigo_postal, d.localidad, d.provincia, d.pais \
         FROM terceros_cliente_direccion cd \
         JOIN terceros_direccion d ON d.id = cd.direccion_id \
         WHERE cd.cliente_id = ? AND cd.tipo = 'facturacion' AND cd.predeterminada",
    )
    .bind(cliente_id)
    .fetch_optional(conexion)
    .await?)
}

/// Inserta una dirección y la deja como la de facturación predeterminada del cliente.
pub async fn crear_direccion_de_facturacion(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    direccion: &Direccion,
    creado_por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO terceros_direccion \
         (linea1, linea2, codigo_postal, localidad, provincia, pais, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&direccion.linea1)
    .bind(&direccion.linea2)
    .bind(&direccion.codigo_postal)
    .bind(&direccion.localidad)
    .bind(&direccion.provincia)
    .bind(&direccion.pais)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    sqlx::query(
        "INSERT INTO terceros_cliente_direccion (cliente_id, direccion_id, tipo, predeterminada) \
         VALUES (?, ?, 'facturacion', TRUE)",
    )
    .bind(cliente_id)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(id)
}

/// Cambia los datos de una dirección.
pub async fn modificar_direccion(
    conexion: &mut MySqlConnection,
    id: u64,
    direccion: &Direccion,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE terceros_direccion SET linea1 = ?, linea2 = ?, codigo_postal = ?, localidad = ?, \
         provincia = ?, pais = ?, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ?",
    )
    .bind(&direccion.linea1)
    .bind(&direccion.linea2)
    .bind(&direccion.codigo_postal)
    .bind(&direccion.localidad)
    .bind(&direccion.provincia)
    .bind(&direccion.pais)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Inserta una dirección suelta y devuelve su id.
pub async fn crear_direccion(
    conexion: &mut MySqlConnection,
    direccion: &Direccion,
    creado_por: impl Into<Option<u64>>,
) -> Resultado<u64> {
    let creado_por: Option<u64> = creado_por.into();
    let r = sqlx::query(
        "INSERT INTO terceros_direccion \
         (linea1, linea2, codigo_postal, localidad, provincia, pais, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&direccion.linea1)
    .bind(&direccion.linea2)
    .bind(&direccion.codigo_postal)
    .bind(&direccion.localidad)
    .bind(&direccion.provincia)
    .bind(&direccion.pais)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Una dirección por su identificador.
pub async fn direccion_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaDireccion>> {
    Ok(sqlx::query_as::<_, FilaDireccion>(
        "SELECT id, linea1, linea2, codigo_postal, localidad, provincia, pais \
         FROM terceros_direccion WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Proveedores
// ---------------------------------------------------------------------------------------------

/// Ficha de proveedor tal como está guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaProveedor {
    pub id: u64,
    pub codigo: String,
    pub razon_social: String,
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: String,
    pub direccion_id: u64,
    pub condiciones: Option<String>,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
}

const SELECT_PROVEEDOR: &str = "SELECT id, codigo, razon_social, documento_fiscal, email, \
     telefono, direccion_id, condiciones, CAST(estado AS CHAR) AS estado, fecha_alta, \
     fecha_baja, motivo_baja FROM terceros_proveedor";

/// Un proveedor por su identificador; con `bloquear`, la fila queda bloqueada hasta el final de
/// la transacción.
pub async fn proveedor_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaProveedor>> {
    let mut consulta = QueryBuilder::new(SELECT_PROVEEDOR);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaProveedor>()
        .fetch_optional(conexion)
        .await?)
}

/// Qué dato único tiene ya otro proveedor distinto de `salvo`: `documento_fiscal`, `email` o nada.
pub async fn duplicado_de_proveedor(
    conexion: &mut MySqlConnection,
    documento_fiscal: &str,
    email: &str,
    salvo: Option<u64>,
) -> Resultado<Option<&'static str>> {
    let filas: Vec<(String, String)> = sqlx::query_as(
        "SELECT documento_fiscal, email FROM terceros_proveedor \
         WHERE (documento_fiscal = ? OR email = ?) AND id <> ?",
    )
    .bind(documento_fiscal)
    .bind(email)
    .bind(salvo.unwrap_or(0))
    .fetch_all(conexion)
    .await?;
    Ok(if filas.iter().any(|f| f.0 == documento_fiscal) {
        Some("documento_fiscal")
    } else if filas.is_empty() {
        None
    } else {
        Some("email")
    })
}

/// Datos de una ficha de proveedor ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosProveedor<'a> {
    pub razon_social: &'a str,
    pub documento_fiscal: &'a str,
    pub email: &'a str,
    pub telefono: &'a str,
    pub condiciones: Option<&'a str>,
}

/// Inserta un proveedor y le pone su código `PRV-000045` (PI-97). Devuelve su id y su código.
pub async fn crear_proveedor(
    conexion: &mut MySqlConnection,
    datos: &DatosProveedor<'_>,
    direccion_id: u64,
    creado_por: u64,
) -> Resultado<(u64, String)> {
    // Como en los clientes: código provisional único y, ya con el id, el definitivo.
    let r = sqlx::query(
        "INSERT INTO terceros_proveedor \
         (codigo, razon_social, documento_fiscal, email, telefono, direccion_id, condiciones, \
          creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(datos.razon_social)
    .bind(datos.documento_fiscal)
    .bind(datos.email)
    .bind(datos.telefono)
    .bind(direccion_id)
    .bind(datos.condiciones)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let codigo = format!("PRV-{id:06}");
    sqlx::query("UPDATE terceros_proveedor SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo))
}

/// Guarda los datos de la ficha de un proveedor.
pub async fn modificar_proveedor(
    conexion: &mut MySqlConnection,
    id: u64,
    datos: &DatosProveedor<'_>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE terceros_proveedor SET razon_social = ?, documento_fiscal = ?, email = ?, \
         telefono = ?, condiciones = ?, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ?",
    )
    .bind(datos.razon_social)
    .bind(datos.documento_fiscal)
    .bind(datos.email)
    .bind(datos.telefono)
    .bind(datos.condiciones)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Da de baja a un proveedor, con fecha de hoy, o lo reactiva.
pub async fn cambiar_estado_proveedor(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE terceros_proveedor SET estado = IF(?, 'baja', 'alta'), \
         fecha_baja = IF(?, UTC_DATE(), NULL), motivo_baja = IF(?, ?, NULL), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(baja)
    .bind(baja)
    .bind(baja)
    .bind(motivo)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Filtros del listado de proveedores.
#[derive(Debug, Clone)]
pub struct FiltroProveedores<'a> {
    pub orden: Orden,
    pub estado: Option<&'a str>,
    pub buscar: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_proveedores(
    consulta: &mut QueryBuilder<sqlx::MySql>,
    filtro: &FiltroProveedores<'_>,
) {
    consulta.push(" WHERE 1 = 1");
    if let Some(estado) = filtro.estado {
        consulta
            .push(" AND estado = ")
            .push_bind(estado.to_string());
    }
    if let Some(texto) = filtro.buscar {
        // Los comodines del usuario se buscan como texto literal.
        let patron = format!(
            "%{}%",
            texto
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        consulta.push(" AND (");
        for (i, columna) in ["razon_social", "email", "codigo", "documento_fiscal"]
            .iter()
            .enumerate()
        {
            if i > 0 {
                consulta.push(" OR ");
            }
            consulta
                .push(*columna)
                .push(" LIKE ")
                .push_bind(patron.clone());
        }
        consulta.push(")");
    }
}

/// Página del listado de proveedores, ordenada por razón social, y el total del filtro.
pub async fn listar_proveedores(
    conexion: &mut MySqlConnection,
    filtro: &FiltroProveedores<'_>,
) -> Resultado<(Vec<FilaProveedor>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM terceros_proveedor");
    condiciones_proveedores(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_PROVEEDOR);
    condiciones_proveedores(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("razon_social, id"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaProveedor>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

// ---------------------------------------------------------------------------------------------
// Solicitudes de colaboración
// ---------------------------------------------------------------------------------------------

/// Solicitud guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaSolicitud {
    pub id: u64,
    pub origen: String,
    pub tipo: Option<String>,
    pub nombre: String,
    pub documento_fiscal: Option<String>,
    pub email: String,
    pub telefono: Option<String>,
    pub destinatario_email: Option<String>,
    pub asunto: Option<String>,
    pub texto: Option<String>,
    pub estado: String,
    pub motivo_resolucion: Option<String>,
    pub revisada_por: Option<u64>,
    pub revisada_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
}

const SELECT_SOLICITUD: &str = "SELECT id, CAST(origen AS CHAR) AS origen, \
     CAST(tipo AS CHAR) AS tipo, nombre, documento_fiscal, email, telefono, destinatario_email, \
     asunto, texto, CAST(estado AS CHAR) AS estado, motivo_resolucion, revisada_por, \
     revisada_en, creado_en FROM terceros_solicitud";

/// Busca una solicitud. Con `bloquear`, la fila queda bloqueada hasta el final de la transacción.
pub async fn solicitud_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaSolicitud>> {
    let mut consulta = QueryBuilder::new(SELECT_SOLICITUD);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaSolicitud>()
        .fetch_optional(conexion)
        .await?)
}

/// La solicitud pendiente de un remitente, si la tiene, bloqueada hasta el final de la
/// transacción. Solo puede haber una (RF-98).
pub async fn solicitud_pendiente_de(
    conexion: &mut MySqlConnection,
    email: &str,
) -> Resultado<Option<u64>> {
    let fila: Option<(u64,)> =
        sqlx::query_as("SELECT id FROM terceros_solicitud WHERE pendiente_clave = ? FOR UPDATE")
            .bind(email)
            .fetch_optional(conexion)
            .await?;
    Ok(fila.map(|f| f.0))
}

/// Correo de un remitente no registrado, ya comprobado.
#[derive(Debug, Clone)]
pub struct DatosSolicitudDeCorreo<'a> {
    pub nombre: &'a str,
    pub email: &'a str,
    pub telefono: Option<&'a str>,
    pub destinatario_usuario_id: Option<u64>,
    pub destinatario_email: &'a str,
    pub asunto: &'a str,
    pub texto: &'a str,
}

/// Abre una solicitud con el correo recibido. Devuelve `None` si el remitente ya tiene una
/// pendiente.
pub async fn crear_solicitud_de_correo(
    conexion: &mut MySqlConnection,
    d: &DatosSolicitudDeCorreo<'_>,
) -> Resultado<Option<u64>> {
    let r = sqlx::query(
        "INSERT INTO terceros_solicitud (origen, nombre, email, telefono, \
         destinatario_usuario_id, destinatario_email, asunto, texto) \
         VALUES ('correo', ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(d.nombre)
    .bind(d.email)
    .bind(d.telefono)
    .bind(d.destinatario_usuario_id)
    .bind(d.destinatario_email)
    .bind(d.asunto)
    .bind(d.texto)
    .execute(conexion)
    .await;
    match r {
        Ok(r) => Ok(Some(r.last_insert_id())),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Solicitud de alta como cliente del portal, ya comprobada (PI-68).
#[derive(Debug, Clone)]
pub struct DatosSolicitudDeAlta<'a> {
    /// Nombre, o razón social si es una empresa.
    pub nombre: &'a str,
    pub documento_fiscal: &'a str,
    pub email: &'a str,
    pub telefono: &'a str,
    pub direccion_id: u64,
    /// `{"tipo_cliente": "particular" | "empresa", "apellidos": ...}`.
    pub datos: &'a serde_json::Value,
    pub clave_hash: &'a str,
    pub asunto: &'a str,
    /// Comentario del solicitante, si lo deja.
    pub texto: Option<&'a str>,
}

/// Abre una solicitud de alta como cliente. Devuelve `None` si ese correo ya tiene una
/// solicitud pendiente.
pub async fn crear_solicitud_de_alta(
    conexion: &mut MySqlConnection,
    d: &DatosSolicitudDeAlta<'_>,
) -> Resultado<Option<u64>> {
    let r = sqlx::query(
        "INSERT INTO terceros_solicitud (origen, tipo, nombre, documento_fiscal, email, telefono, \
         asunto, texto, direccion_id, datos, cuenta_clave_hash) \
         VALUES ('alta', 'cliente', ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(d.nombre)
    .bind(d.documento_fiscal)
    .bind(d.email)
    .bind(d.telefono)
    .bind(d.asunto)
    .bind(d.texto)
    .bind(d.direccion_id)
    .bind(d.datos.to_string())
    .bind(d.clave_hash)
    .execute(conexion)
    .await;
    match r {
        Ok(r) => Ok(Some(r.last_insert_id())),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Lo que guarda una solicitud de alta como cliente para crear la ficha y la cuenta.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaDatosDeAlta {
    pub direccion_id: Option<u64>,
    pub datos: Option<String>,
    pub cuenta_clave_hash: Option<String>,
}

/// Dirección, datos adicionales y hash de la contraseña de una solicitud.
pub async fn datos_de_alta(conexion: &mut MySqlConnection, id: u64) -> Resultado<FilaDatosDeAlta> {
    Ok(sqlx::query_as::<_, FilaDatosDeAlta>(
        "SELECT direccion_id, datos, cuenta_clave_hash FROM terceros_solicitud WHERE id = ?",
    )
    .bind(id)
    .fetch_one(conexion)
    .await?)
}

/// Borra el hash de la contraseña de una solicitud ya resuelta: no se guarda más de lo necesario.
pub async fn olvidar_clave_de_solicitud(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("UPDATE terceros_solicitud SET cuenta_clave_hash = NULL WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Vincula una ficha de cliente con la cuenta con la que entra al portal.
pub async fn vincular_cuenta_de_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    usuario_id: u64,
    por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE terceros_cliente SET usuario_id = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(usuario_id)
    .bind(por)
    .bind(cliente_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Mensaje de la conversación de una solicitud.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaMensajeDeSolicitud {
    pub id: u64,
    /// `solicitante` o `amason`.
    pub autor: String,
    pub autor_usuario_id: Option<u64>,
    pub texto: String,
    pub momento: DateTime<Utc>,
}

/// Añade un mensaje a la conversación de una solicitud.
pub async fn crear_mensaje_de_solicitud(
    conexion: &mut MySqlConnection,
    solicitud_id: u64,
    autor_usuario_id: Option<u64>,
    texto: &str,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO terceros_solicitud_mensaje (solicitud_id, autor, autor_usuario_id, texto, \
         momento) VALUES (?, ?, ?, ?, UTC_TIMESTAMP(3))",
    )
    .bind(solicitud_id)
    .bind(if autor_usuario_id.is_some() {
        "amason"
    } else {
        "solicitante"
    })
    .bind(autor_usuario_id)
    .bind(texto)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Mensajes que el solicitante ha añadido a una solicitud.
pub async fn contar_mensajes_del_solicitante(
    conexion: &mut MySqlConnection,
    solicitud_id: u64,
) -> Resultado<u64> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM terceros_solicitud_mensaje \
         WHERE solicitud_id = ? AND autor = 'solicitante'",
    )
    .bind(solicitud_id)
    .fetch_one(conexion)
    .await?;
    Ok(u64::try_from(n).unwrap_or(0))
}

/// Conversación de una solicitud, del mensaje más antiguo al más reciente.
pub async fn mensajes_de_solicitud(
    conexion: &mut MySqlConnection,
    solicitud_id: u64,
) -> Resultado<Vec<FilaMensajeDeSolicitud>> {
    Ok(sqlx::query_as::<_, FilaMensajeDeSolicitud>(
        "SELECT id, CAST(autor AS CHAR) AS autor, autor_usuario_id, texto, momento \
         FROM terceros_solicitud_mensaje WHERE solicitud_id = ? ORDER BY momento, id",
    )
    .bind(solicitud_id)
    .fetch_all(conexion)
    .await?)
}

/// Filtros y página del listado de solicitudes.
#[derive(Debug, Clone)]
pub struct FiltroSolicitudes<'a> {
    pub orden: Orden,
    pub estado: Option<&'a str>,
    pub buscar: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_solicitudes(
    consulta: &mut QueryBuilder<sqlx::MySql>,
    filtro: &FiltroSolicitudes<'_>,
) {
    consulta.push(" WHERE 1 = 1");
    if let Some(estado) = filtro.estado {
        consulta
            .push(" AND estado = ")
            .push_bind(estado.to_string());
    }
    if let Some(texto) = filtro.buscar {
        // Los comodines del usuario se buscan como texto literal.
        let patron = format!(
            "%{}%",
            texto
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        consulta.push(" AND (");
        for (i, columna) in ["nombre", "email", "asunto"].iter().enumerate() {
            if i > 0 {
                consulta.push(" OR ");
            }
            consulta
                .push(*columna)
                .push(" LIKE ")
                .push_bind(patron.clone());
        }
        consulta.push(")");
    }
}

/// Página de la cola de solicitudes, de la más reciente a la más antigua, y el total.
pub async fn listar_solicitudes(
    conexion: &mut MySqlConnection,
    filtro: &FiltroSolicitudes<'_>,
) -> Resultado<(Vec<FilaSolicitud>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM terceros_solicitud");
    condiciones_solicitudes(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_SOLICITUD);
    condiciones_solicitudes(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("creado_en DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaSolicitud>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Deja resuelta una solicitud: `aprobada` (con lo que se concede) o `rechazada`.
pub async fn resolver_solicitud(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    tipo: Option<&str>,
    motivo: Option<&str>,
    por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE terceros_solicitud SET estado = ?, tipo = COALESCE(?, tipo), \
         motivo_resolucion = ?, revisada_por = ?, revisada_en = UTC_TIMESTAMP(3), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(tipo)
    .bind(motivo)
    .bind(por)
    .bind(por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Anota en una solicitud la dirección y el documento fiscal del comercio que se acepta como
/// punto de recogida (la dirección es obligatoria en ese tipo de solicitud).
pub async fn anotar_datos_de_punto(
    conexion: &mut MySqlConnection,
    id: u64,
    direccion_id: u64,
    documento_fiscal: &str,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE terceros_solicitud SET direccion_id = ?, \
         documento_fiscal = COALESCE(documento_fiscal, ?) WHERE id = ?",
    )
    .bind(direccion_id)
    .bind(documento_fiscal)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Varias direcciones por sus identificadores (las que no existen no aparecen).
pub async fn direcciones_por_ids(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<FilaDireccion>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT id, linea1, linea2, codigo_postal, localidad, provincia, pais \
         FROM terceros_direccion WHERE id IN (",
    );
    let mut lista = consulta.separated(", ");
    for id in ids {
        lista.push_bind(*id);
    }
    consulta.push(")");
    Ok(consulta
        .build_query_as::<FilaDireccion>()
        .fetch_all(conexion)
        .await?)
}

// ---------------------------------------------------------------------------------------------
// Consultas para la interfaz pública (otros módulos)
// ---------------------------------------------------------------------------------------------

/// Datos mínimos de un proveedor para otros módulos.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaProveedorBreve {
    pub id: u64,
    pub codigo: String,
    pub razon_social: String,
    pub telefono: String,
    pub direccion_id: u64,
    pub estado: String,
}

/// Proveedores por sus identificadores (los que no existen no aparecen).
pub async fn proveedores_breves(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<FilaProveedorBreve>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT id, codigo, razon_social, telefono, direccion_id, CAST(estado AS CHAR) AS estado \
         FROM terceros_proveedor WHERE id IN (",
    );
    let mut separados = consulta.separated(", ");
    for id in ids {
        separados.push_bind(*id);
    }
    consulta.push(")");
    Ok(consulta
        .build_query_as::<FilaProveedorBreve>()
        .fetch_all(conexion)
        .await?)
}

/// Datos mínimos de un cliente para otros módulos.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaClienteBreve {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub apellidos: Option<String>,
    pub estado: String,
    pub tipo: String,
    pub es_comercial: bool,
    pub usuario_id: Option<u64>,
}

const SELECT_CLIENTE_BREVE: &str = "SELECT id, codigo, nombre, apellidos, \
     CAST(estado AS CHAR) AS estado, CAST(tipo AS CHAR) AS tipo, es_comercial, usuario_id \
     FROM terceros_cliente";

/// Bloquea la fila de un cliente hasta el final de la transacción, para que dos operaciones
/// sobre él no se crucen.
pub async fn bloquear_cliente(conexion: &mut MySqlConnection, cliente_id: u64) -> Resultado<()> {
    sqlx::query("SELECT id FROM terceros_cliente WHERE id = ? FOR UPDATE")
        .bind(cliente_id)
        .fetch_optional(conexion)
        .await?;
    Ok(())
}

/// Clientes por sus identificadores (los que no existen no aparecen).
pub async fn clientes_breves(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<FilaClienteBreve>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_CLIENTE_BREVE);
    consulta.push(" WHERE id IN (");
    let mut separados = consulta.separated(", ");
    for id in ids {
        separados.push_bind(*id);
    }
    consulta.push(")");
    Ok(consulta
        .build_query_as::<FilaClienteBreve>()
        .fetch_all(conexion)
        .await?)
}

/// Cliente vinculado a una cuenta de usuario, si lo hay.
pub async fn cliente_breve_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<FilaClienteBreve>> {
    let mut consulta = QueryBuilder::new(SELECT_CLIENTE_BREVE);
    consulta.push(" WHERE usuario_id = ").push_bind(usuario_id);
    Ok(consulta
        .build_query_as::<FilaClienteBreve>()
        .fetch_optional(conexion)
        .await?)
}

/// Indica si la dirección está entre las del cliente (de cualquier uso).
pub async fn direccion_es_del_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    direccion_id: u64,
) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT id FROM terceros_cliente_direccion WHERE cliente_id = ? AND direccion_id = ? \
         LIMIT 1",
    )
    .bind(cliente_id)
    .bind(direccion_id)
    .fetch_optional(conexion)
    .await?;
    Ok(fila.is_some())
}

/// Dirección de envío que se usa cuando el cliente no elige otra: la predeterminada para envíos;
/// si no la tiene, la primera de envío; y si tampoco, la primera que tenga.
pub async fn direccion_de_envio_preferida(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Option<u64>> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT direccion_id FROM terceros_cliente_direccion WHERE cliente_id = ? \
         ORDER BY (tipo = 'envio') DESC, predeterminada DESC, id LIMIT 1",
    )
    .bind(cliente_id)
    .fetch_optional(conexion)
    .await?;
    Ok(fila.map(|f| f.0))
}

/// Condiciones de cobro y de facturación de un cliente (RF-124, RN-12, RN-23; PI-63, PI-103).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaCondicionesCobro {
    pub cliente_id: u64,
    pub modalidad_pago: String,
    pub periodo_facturacion: String,
    pub vencimiento_dias: u16,
    pub dia_cobro: Option<u8>,
    pub acumulado_autorizado_por: Option<u64>,
}

const SELECT_CONDICIONES: &str = "SELECT id AS cliente_id, CAST(modalidad_pago AS CHAR) AS modalidad_pago, \
     CAST(periodo_facturacion AS CHAR) AS periodo_facturacion, vencimiento_dias, dia_cobro, \
     acumulado_autorizado_por FROM terceros_cliente";

/// Condiciones de cobro de un cliente; con `bloquear`, la fila queda bloqueada.
pub async fn condiciones_cobro(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaCondicionesCobro>> {
    let mut consulta = QueryBuilder::new(SELECT_CONDICIONES);
    consulta.push(" WHERE id = ").push_bind(cliente_id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaCondicionesCobro>()
        .fetch_optional(conexion)
        .await?)
}

/// Condiciones de los clientes de alta que pagan de forma acumulada o a plazos.
pub async fn clientes_con_cobro_periodico(
    conexion: &mut MySqlConnection,
) -> Resultado<Vec<FilaCondicionesCobro>> {
    let mut consulta = QueryBuilder::new(SELECT_CONDICIONES);
    consulta
        .push(" WHERE estado = 'alta' AND modalidad_pago IN ('acumulado', 'plazos') ORDER BY id");
    Ok(consulta
        .build_query_as::<FilaCondicionesCobro>()
        .fetch_all(conexion)
        .await?)
}

/// Guarda las condiciones de cobro de un cliente.
pub async fn guardar_condiciones_cobro(
    conexion: &mut MySqlConnection,
    c: &FilaCondicionesCobro,
    usuario_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE terceros_cliente SET modalidad_pago = ?, periodo_facturacion = ?, \
         vencimiento_dias = ?, dia_cobro = ?, acumulado_autorizado_por = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(&c.modalidad_pago)
    .bind(&c.periodo_facturacion)
    .bind(c.vencimiento_dias)
    .bind(c.dia_cobro)
    .bind(c.acumulado_autorizado_por)
    .bind(usuario_id)
    .bind(c.cliente_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Dirección de facturación de un cliente: la predeterminada de facturación; si no la tiene, la
/// primera de facturación; y si tampoco, la primera que tenga.
pub async fn direccion_de_facturacion_preferida(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Option<u64>> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT direccion_id FROM terceros_cliente_direccion WHERE cliente_id = ? \
         ORDER BY (tipo = 'facturacion') DESC, predeterminada DESC, id LIMIT 1",
    )
    .bind(cliente_id)
    .fetch_optional(conexion)
    .await?;
    Ok(fila.map(|f| f.0))
}

/// Direcciones de un cliente con su uso, para elegir dónde recibir una compra (RF-142):
/// `(direccion_id, tipo, predeterminada)`, primero las de envío y la predeterminada.
pub async fn direcciones_de_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Vec<(u64, String, bool)>> {
    Ok(sqlx::query_as::<_, (u64, String, bool)>(
        "SELECT direccion_id, CAST(tipo AS CHAR) AS tipo, predeterminada \
         FROM terceros_cliente_direccion WHERE cliente_id = ? \
         ORDER BY (tipo = 'envio') DESC, predeterminada DESC, id",
    )
    .bind(cliente_id)
    .fetch_all(conexion)
    .await?)
}

/// Vincula una dirección ya guardada al cliente como dirección de envío. Con `predeterminada`,
/// pasa a ser la de envío por defecto y deja de serlo la anterior.
pub async fn vincular_direccion_de_envio(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    direccion_id: u64,
    predeterminada: bool,
) -> Resultado<()> {
    if predeterminada {
        sqlx::query(
            "UPDATE terceros_cliente_direccion SET predeterminada = FALSE \
             WHERE cliente_id = ? AND tipo = 'envio'",
        )
        .bind(cliente_id)
        .execute(&mut *conexion)
        .await?;
    }
    sqlx::query(
        "INSERT INTO terceros_cliente_direccion (cliente_id, direccion_id, tipo, predeterminada) \
         VALUES (?, ?, 'envio', ?)",
    )
    .bind(cliente_id)
    .bind(direccion_id)
    .bind(predeterminada)
    .execute(conexion)
    .await?;
    Ok(())
}
