//! Interfaz pública del catálogo para otros módulos (ADR-0004).
//!
//! Pedidos, almacén, compras y facturación no leen las tablas `catalogo_*`: piden aquí lo que
//! necesitan. Estas funciones no comprueban permisos: las llama el caso de uso del otro módulo,
//! que ya ha comprobado los suyos, y se ejecutan dentro de su transacción.

use nucleo::Resultado;
use nucleo::orden::Orden;
use sqlx::MySqlConnection;

use crate::repositorio::{self as repo, FilaArticulo, FiltroArticulos};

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
    /// Descripción para el comprador del Marketplace (RF-142).
    pub descripcion: Option<String>,
    /// De dónde sale la mercancía: `almacen_propio` o `vendedor` (HU-21). La orden de envío lo
    /// copia y Logística sigue un recorrido u otro **[PROVISIONAL · PI-120]**.
    pub origen_stock: String,
    /// `alta` o `baja`.
    pub estado: String,
    /// Primeros 16 caracteres de la huella de su foto, si tiene **[PROPUESTA · RF-142]**.
    pub imagen_huella: Option<String>,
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
            descripcion: f.descripcion,
            origen_stock: f.origen_stock,
            estado: f.estado,
            imagen_huella: f.imagen_huella,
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

/// Proveedor preferente de un artículo (PI-99), si tiene alguno.
///
/// **[PROVISIONAL · PI-119, PI-120]:** mientras no exista la ficha de vendedor del Marketplace,
/// el vendedor de un artículo con origen `vendedor` es su proveedor preferente, y de su domicilio
/// recoge Logística la mercancía.
pub async fn proveedor_preferente(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<Option<u64>> {
    Ok(repo::proveedores_de_articulo(conexion, articulo_id)
        .await?
        .first()
        .map(|p| p.proveedor_id))
}

/// Condiciones a las que un proveedor sirve un artículo (PI-99).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CondicionesCompra {
    /// Precio de compra sin impuestos, en céntimos.
    pub precio_compra_cent: i64,
    pub moneda: String,
    /// Referencia del artículo en el catálogo del proveedor.
    pub referencia_proveedor: Option<String>,
    pub plazo_entrega_dias: Option<u16>,
    /// Es el proveedor preferente del artículo.
    pub preferente: bool,
}

/// Condiciones de compra de un artículo a un proveedor, si ese proveedor lo sirve. `compras` las
/// copia en las líneas de sus pedidos (RF-113, PI-99).
pub async fn condiciones_de_compra(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    proveedor_id: u64,
) -> Resultado<Option<CondicionesCompra>> {
    Ok(
        repo::articulo_proveedor(conexion, articulo_id, proveedor_id, false)
            .await?
            .map(|f| CondicionesCompra {
                precio_compra_cent: f.precio_compra_cent,
                moneda: f.moneda,
                referencia_proveedor: f.referencia_proveedor,
                plazo_entrega_dias: f.plazo_entrega_dias,
                preferente: f.preferente,
            }),
    )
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

/// Valida el orden antes de abrir la consulta paginada.
pub fn orden_escaparate(texto: Option<&str>) -> Resultado<Orden> {
    Orden::analizar(texto, repo::ORDEN_ESCAPARATE)
}

/// Página de artículos de alta para el escaparate del Marketplace (RF-142), por nombre, y el
/// total que cumple el filtro. `buscar` es un texto contenido en el nombre, el código, el EAN o el
/// fabricante. Los artículos dados de baja no se muestran nunca (PI-98).
pub async fn escaparate(
    conexion: &mut MySqlConnection,
    buscar: Option<&str>,
    limite: u32,
    desplazamiento: u64,
    orden: Orden,
) -> Resultado<(Vec<ArticuloBreve>, u64)> {
    let (filas, total) = repo::listar_articulos(
        conexion,
        &FiltroArticulos {
            orden,
            estado: Some(ESTADO_ALTA),
            buscar,
            limite,
            desplazamiento,
            ..Default::default()
        },
    )
    .await?;
    Ok((filas.into_iter().map(Into::into).collect(), total))
}

/// Datos de un artículo que vende un cliente en el Marketplace, tal como los publica
/// administración (RF-146) **[PROPUESTA]**.
#[derive(Debug, Clone)]
pub struct ArticuloDeVendedor<'a> {
    /// SKU propio. Sin él, el sistema pone `ART-000123`.
    pub codigo: Option<&'a str>,
    pub ean: Option<&'a str>,
    pub nombre: &'a str,
    pub descripcion: Option<&'a str>,
    pub fabricante: Option<&'a str>,
    /// Precio de venta sin impuestos, en céntimos.
    pub precio_venta_cent: i64,
    /// Código ISO 4217 (`EUR`).
    pub moneda: &'a str,
    /// Código del tipo de impuesto vigente (`IVA21`).
    pub impuesto: &'a str,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    /// Ficha de proveedor del vendedor: de su domicilio recoge Logística la mercancía
    /// **[PROVISIONAL · PI-119, PI-120]**.
    pub proveedor_id: u64,
    /// Lo que amaSón paga al vendedor por unidad, sin impuestos, en céntimos
    /// **[PROVISIONAL · PI-119, PI-112]**.
    pub precio_compra_cent: i64,
    /// Referencia del vendedor (la ficha de su propuesta, `PRP-000123`).
    pub referencia_proveedor: Option<&'a str>,
}

/// Da de alta un artículo cuya mercancía custodia un vendedor del Marketplace: sale con origen
/// `vendedor`, sin existencias propias (PI-16) y con el vendedor como proveedor preferente
/// (RF-146) **[PROPUESTA]**. Devuelve su identificador y su código.
///
/// Comprueba los datos igual que el alta desde el catálogo (código, EAN, precio, impuesto
/// vigente). No apunta en la auditoría: lo hace el caso de uso del Marketplace que publica.
pub async fn crear_articulo_de_vendedor(
    conexion: &mut MySqlConnection,
    datos: &ArticuloDeVendedor<'_>,
    creado_por: u64,
) -> Resultado<(u64, String)> {
    use crate::articulos::{MAXIMO_DESCRIPCION, duplicado, ean_opcional, impuesto_vigente};
    use crate::dominio;

    let codigo = match datos.codigo.map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => Some(dominio::codigo_articulo(c)?),
        None => None,
    };
    let ean = ean_opcional(datos.ean)?;
    let nombre = dominio::texto("nombre", datos.nombre, 150)?;
    let descripcion = dominio::texto_largo("descripcion", datos.descripcion, MAXIMO_DESCRIPCION)?;
    let fabricante = dominio::texto_opcional("fabricante", datos.fabricante, 100)?;
    let precio = dominio::precio("precio_venta", datos.precio_venta_cent)?;
    let precio_compra = dominio::precio("precio_compra", datos.precio_compra_cent)?;
    let moneda = dominio::moneda("moneda", datos.moneda)?;
    let referencia =
        dominio::texto_opcional("referencia_proveedor", datos.referencia_proveedor, 60)?;
    let (impuesto_id, _) = impuesto_vigente(conexion, datos.impuesto).await?;
    if let Some(campo) =
        repo::duplicado_de_articulo(conexion, codigo.as_deref(), ean.as_deref(), None).await?
    {
        return Err(duplicado(campo));
    }
    let guardar = repo::DatosArticulo {
        ean: ean.as_deref(),
        nombre: &nombre,
        descripcion: descripcion.as_deref(),
        fabricante: fabricante.as_deref(),
        precio_venta_cent: precio,
        moneda: &moneda,
        tipo_impuesto_id: impuesto_id,
        peso_g: dominio::medida("peso_g", datos.peso_g)?,
        largo_mm: dominio::medida("largo_mm", datos.largo_mm)?,
        ancho_mm: dominio::medida("ancho_mm", datos.ancho_mm)?,
        alto_mm: dominio::medida("alto_mm", datos.alto_mm)?,
        gestiona_stock: false,
        stock_minimo: None,
        origen_stock: dominio::ORIGEN_VENDEDOR,
    };
    let (id, codigo) =
        repo::crear_articulo(conexion, codigo.as_deref(), &guardar, creado_por).await?;
    repo::crear_articulo_proveedor(
        conexion,
        id,
        datos.proveedor_id,
        &repo::DatosArticuloProveedor {
            referencia_proveedor: referencia.as_deref(),
            precio_compra_cent: precio_compra,
            moneda: &moneda,
            plazo_entrega_dias: None,
            preferente: true,
        },
        creado_por,
    )
    .await?;
    Ok((id, codigo))
}

/// Retira de la venta (baja lógica, PI-98) o vuelve a poner a la venta un artículo. Lo usa el
/// Marketplace cuando el vendedor retira su producto o administración lo vuelve a publicar
/// (RF-146) **[PROPUESTA]**. No apunta en la auditoría: lo hace quien llama.
pub async fn cambiar_venta_de_articulo(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    a_la_venta: bool,
    motivo: Option<&str>,
    actualizado_por: u64,
) -> Resultado<()> {
    repo::cambiar_estado_articulo(conexion, articulo_id, !a_la_venta, motivo, actualizado_por).await
}
