//! Interfaz pública del catálogo para otros módulos (ADR-0004).
//!
//! Pedidos, almacén, compras y facturación no leen las tablas `catalogo_*`: piden aquí lo que
//! necesitan. Estas funciones no comprueban permisos: las llama el caso de uso del otro módulo,
//! que ya ha comprobado los suyos, y se ejecutan dentro de su transacción.

use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::repositorio::{self as repo, FilaArticulo};

/// Estado de un artículo dado de alta (el otro es `baja`, PI-98).
pub const ESTADO_ALTA: &str = "alta";

/// Datos de un artículo que necesitan otros módulos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticuloBreve {
    pub id: u64,
    /// SKU o `ART-000123`.
    pub codigo: String,
    pub nombre: String,
    /// Precio de venta actual sin impuestos, en céntimos.
    pub precio_venta_cent: i64,
    pub moneda: String,
    pub tipo_impuesto_id: u64,
    /// Código del tipo de impuesto (`IVA21`).
    pub impuesto: String,
    /// Porcentaje del impuesto en centésimas (21 % → 2100), para copiarlo sin redondeos.
    pub porcentaje_impuesto_centesimas: i64,
    /// amaSón guarda existencias propias (PI-16).
    pub gestiona_stock: bool,
    /// Umbral propio de existencias bajas; si no lo tiene se usa el parámetro general (PI-100).
    pub stock_minimo: Option<u32>,
    pub peso_g: Option<u32>,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<FilaArticulo> for ArticuloBreve {
    fn from(f: FilaArticulo) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            nombre: f.nombre,
            precio_venta_cent: f.precio_venta_cent,
            moneda: f.moneda,
            tipo_impuesto_id: f.tipo_impuesto_id,
            impuesto: f.impuesto_codigo,
            porcentaje_impuesto_centesimas: f.porcentaje_centesimas,
            gestiona_stock: f.gestiona_stock,
            stock_minimo: f.stock_minimo,
            peso_g: f.peso_g,
            estado: f.estado,
        }
    }
}

/// Un artículo por su identificador.
pub async fn articulo(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<Option<ArticuloBreve>> {
    Ok(repo::articulo_por_id(conexion, articulo_id, false)
        .await?
        .map(Into::into))
}

/// Varios artículos por sus identificadores, ordenados por nombre; los que no existen no
/// aparecen.
pub async fn articulos(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<ArticuloBreve>> {
    Ok(repo::articulos_por_ids(conexion, ids)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Identificadores de los artículos cuyo nombre, código, EAN o fabricante contiene el texto, por
/// nombre y hasta `limite`. Sirve para que otro módulo filtre sus listados por artículo (RF-114).
pub async fn buscar_articulos(
    conexion: &mut MySqlConnection,
    texto: &str,
    limite: u32,
) -> Resultado<Vec<u64>> {
    repo::ids_de_articulos_que_contienen(conexion, texto, limite).await
}

/// Cambia el umbral de existencias bajas de un artículo (PI-100). Lo usa almacén al configurar
/// las alertas, con su propio permiso y su propia auditoría.
pub async fn fijar_stock_minimo(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    stock_minimo: Option<u32>,
    actualizado_por: u64,
) -> Resultado<()> {
    repo::fijar_stock_minimo(conexion, articulo_id, stock_minimo, actualizado_por).await
}
