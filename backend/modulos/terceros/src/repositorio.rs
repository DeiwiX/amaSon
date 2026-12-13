//! Acceso a datos de «Clientes, proveedores y solicitudes».
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `terceros_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública.
//!
//! Todas las funciones reciben la conexión del llamante para ejecutarse dentro de su transacción.

use chrono::NaiveDate;
use nucleo::Resultado;
use sqlx::{MySqlConnection, QueryBuilder};

use crate::dominio::Direccion;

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
    pub estado: Option<&'a str>,
    pub tipo: Option<&'a str>,
    pub buscar: Option<&'a str>,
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
        .push(" ORDER BY nombre, apellidos, id LIMIT ")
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
        .push(" ORDER BY razon_social, id LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaProveedor>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}
