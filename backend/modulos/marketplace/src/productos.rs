//! Productos que los clientes proponen para vender en el Marketplace (RF-146) **[PROPUESTA]**.
//!
//! Petición del Product Owner del 18 dic 2026: el cliente, una vez dado de alta por
//! administración (PI-68), rellena la ficha de un producto y administración la revisa y la
//! publica. Sustituye a la solicitud pública de vendedor de la PR 100, que chocaba con PI-68.
//!
//! - **Proponer** (`marketplace.mis_productos_proponer`, rol CLIENTE, «lo suyo»): solo con la
//!   ficha de cliente vinculada a la cuenta y dada de alta. El producto queda `pendiente` y se
//!   avisa a quien puede publicarlo.
//! - **Corregir**: mientras está `pendiente` o si se ha `rechazado`; vuelve a `pendiente`.
//! - **Retirar**: el cliente retira su producto pendiente o publicado; si estaba publicado, el
//!   artículo se da de baja en el catálogo (PI-98) y deja de verse en el escaparate.
//! - **Publicar** (`marketplace.productos_publicar`, administración): en la misma transacción se
//!   crea el artículo del catálogo con origen `vendedor` y sin existencias propias, y el cliente
//!   queda como su proveedor preferente, de cuyo domicilio recoge Logística la mercancía al
//!   venderse (RF-143). Administración fija el precio de venta y el impuesto; lo que propuso el
//!   cliente queda como precio de compra **[PROVISIONAL · PI-119, PI-112]** (sin comisión ni
//!   liquidación hasta que se acuerden).
//! - **Rechazar** con un motivo, o **retirar** un producto publicado. Cada decisión se avisa al
//!   cliente.
//!
//! **[PROVISIONAL · PI-119]** El vendedor no tiene ficha propia: es el cliente, y su ficha de
//! proveedor se reconoce por el documento fiscal ([`terceros::interfaz::proveedor_de_cliente`]).
//! **[PROVISIONAL · PI-09]** Logística aprobó los vendedores externos; falta el sí de Ventas.

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;
use terceros::interfaz as terceros_if;

use crate::repositorio::{self as repo, DatosProducto, FilaProducto};
use crate::servicio::{
    Pagina, ServicioMarketplace, denegar, desplazamiento, prohibido, validar_paginacion,
};
use crate::{CODIGO, permiso};

/// Entidad de los apuntes de auditoría.
const ENTIDAD: &str = "marketplace_producto";

/// Evento del aviso a administración cuando llega un producto para revisar.
pub const EVENTO_PRODUCTO_PROPUESTO: &str = "marketplace.producto_propuesto";
/// Evento del aviso al cliente cuando se publica, se rechaza o se retira su producto.
pub const EVENTO_PRODUCTO_REVISADO: &str = "marketplace.producto_revisado";

/// Tamaño de página máximo de los listados de productos (ADR-0010).
pub const TAM_MAXIMO_PRODUCTOS: u32 = 200;
/// Longitud máxima de la descripción del producto.
const MAXIMO_DESCRIPCION: usize = 5000;
/// Longitud máxima del motivo de un rechazo o una retirada.
const MAXIMO_MOTIVO: usize = 500;

/// Estado de un producto propuesto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoProducto {
    /// Esperando la revisión de administración.
    Pendiente,
    /// A la venta en el escaparate.
    Publicado,
    /// Administración no lo acepta; el cliente puede corregirlo y volver a enviarlo.
    Rechazado,
    /// Retirado por el cliente o por administración.
    Retirado,
}

impl EstadoProducto {
    pub fn como_texto(self) -> &'static str {
        match self {
            Self::Pendiente => "pendiente",
            Self::Publicado => "publicado",
            Self::Rechazado => "rechazado",
            Self::Retirado => "retirado",
        }
    }

    /// Lee el estado de su texto.
    pub fn desde_texto(texto: &str) -> Resultado<Self> {
        match texto.trim() {
            "pendiente" => Ok(Self::Pendiente),
            "publicado" => Ok(Self::Publicado),
            "rechazado" => Ok(Self::Rechazado),
            "retirado" => Ok(Self::Retirado),
            _ => Err(ErrorNucleo::validacion(
                "estado",
                "debe ser pendiente, publicado, rechazado o retirado",
            )),
        }
    }
}

/// Ficha del producto que rellena el cliente.
#[derive(Debug, Clone, Default)]
pub struct FichaProducto<'a> {
    pub nombre: &'a str,
    pub descripcion: &'a str,
    pub fabricante: Option<&'a str>,
    pub ean: Option<&'a str>,
    /// Precio que propone, sin impuestos, en céntimos.
    pub precio_venta_cent: i64,
    /// Código ISO 4217; sin él, `EUR`.
    pub moneda: Option<&'a str>,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
}

/// Lo que decide administración al publicar.
#[derive(Debug, Clone, Default)]
pub struct Publicacion<'a> {
    /// Precio de venta al público sin impuestos; sin él, el que propuso el cliente.
    pub precio_venta_cent: Option<i64>,
    /// Código del tipo de impuesto vigente (`IVA21`).
    pub impuesto: &'a str,
    /// SKU propio del artículo; sin él, `ART-000123`.
    pub codigo_articulo: Option<&'a str>,
}

/// Producto propuesto, con lo que necesita ver el cliente y administración.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Producto {
    pub id: u64,
    /// `PRP-000123`.
    pub codigo: String,
    pub cliente_id: u64,
    /// `CLI-000123` y nombre del cliente (vendedor).
    pub cliente_codigo: String,
    pub cliente_nombre: String,
    pub nombre: String,
    pub descripcion: String,
    pub fabricante: Option<String>,
    pub ean: Option<String>,
    pub precio_venta_cent: i64,
    pub moneda: String,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    pub estado: String,
    /// Motivo del rechazo o de la retirada.
    pub motivo: Option<String>,
    /// Artículo del catálogo, si se ha publicado.
    pub articulo_id: Option<u64>,
    /// Su código (`ART-000123`).
    pub articulo_codigo: Option<String>,
    /// Precio al que se vende en el escaparate, si se ha publicado.
    pub precio_publicado_cent: Option<i64>,
    pub creado_en: chrono::DateTime<chrono::Utc>,
    pub revisado_en: Option<chrono::DateTime<chrono::Utc>>,
}

/// Filtro de los listados.
#[derive(Debug, Clone)]
pub struct FiltroProductos {
    pub orden: Option<String>,
    pub estado: Option<EstadoProducto>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Entre 1 y [`TAM_MAXIMO_PRODUCTOS`].
    pub tam: u32,
}

impl Default for FiltroProductos {
    fn default() -> Self {
        Self {
            orden: None,
            estado: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Comprueba la ficha y la deja lista para guardar.
fn comprobar_ficha(f: &FichaProducto<'_>) -> Resultado<FichaComprobada> {
    use ::catalogo::dominio as cat;
    let nombre = cat::texto("nombre", f.nombre, 150)?;
    let descripcion = cat::texto_largo("descripcion", Some(f.descripcion), MAXIMO_DESCRIPCION)?
        .ok_or_else(|| {
            ErrorNucleo::validacion("descripcion", "describe el producto para el comprador")
        })?;
    let ean = match f.ean.map(str::trim).filter(|t| !t.is_empty()) {
        Some(e) => Some(cat::ean(e)?),
        None => None,
    };
    Ok(FichaComprobada {
        nombre,
        descripcion,
        fabricante: cat::texto_opcional("fabricante", f.fabricante, 100)?,
        ean,
        precio_venta_cent: cat::precio("precio_venta", f.precio_venta_cent)?,
        moneda: cat::moneda("moneda", f.moneda.unwrap_or("EUR"))?,
        peso_g: cat::medida("peso_g", f.peso_g)?,
        largo_mm: cat::medida("largo_mm", f.largo_mm)?,
        ancho_mm: cat::medida("ancho_mm", f.ancho_mm)?,
        alto_mm: cat::medida("alto_mm", f.alto_mm)?,
    })
}

#[derive(Debug, Clone)]
struct FichaComprobada {
    nombre: String,
    descripcion: String,
    fabricante: Option<String>,
    ean: Option<String>,
    precio_venta_cent: i64,
    moneda: String,
    peso_g: Option<u32>,
    largo_mm: Option<u32>,
    ancho_mm: Option<u32>,
    alto_mm: Option<u32>,
}

impl FichaComprobada {
    fn datos(&self) -> DatosProducto<'_> {
        DatosProducto {
            nombre: &self.nombre,
            descripcion: &self.descripcion,
            fabricante: self.fabricante.as_deref(),
            ean: self.ean.as_deref(),
            precio_venta_cent: self.precio_venta_cent,
            moneda: &self.moneda,
            peso_g: self.peso_g,
            largo_mm: self.largo_mm,
            ancho_mm: self.ancho_mm,
            alto_mm: self.alto_mm,
        }
    }

    fn para_auditoria(&self) -> serde_json::Value {
        json!({
            "nombre": self.nombre,
            "fabricante": self.fabricante,
            "ean": self.ean,
            "precio_venta_cent": self.precio_venta_cent,
            "moneda": self.moneda,
            "peso_g": self.peso_g,
        })
    }
}

fn motivo_obligatorio(motivo: Option<&str>) -> Resultado<String> {
    let motivo = motivo
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .ok_or_else(|| ErrorNucleo::validacion("motivo", "explica al cliente el motivo"))?;
    if motivo.chars().count() > MAXIMO_MOTIVO {
        return Err(ErrorNucleo::validacion(
            "motivo",
            format!("admite hasta {MAXIMO_MOTIVO} caracteres"),
        ));
    }
    Ok(motivo.to_string())
}

/// Completa las filas con el cliente y el artículo publicado.
async fn completar(
    conexion: &mut MySqlConnection,
    filas: Vec<FilaProducto>,
) -> Resultado<Vec<Producto>> {
    let mut clientes: Vec<u64> = filas.iter().map(|f| f.cliente_id).collect();
    clientes.sort_unstable();
    clientes.dedup();
    let clientes = terceros_if::clientes(conexion, &clientes).await?;
    let articulos: Vec<u64> = filas.iter().filter_map(|f| f.articulo_id).collect();
    let articulos = ::catalogo::interfaz::articulos(conexion, &articulos).await?;
    Ok(filas
        .into_iter()
        .map(|f| {
            let cliente = clientes.iter().find(|c| c.id == f.cliente_id);
            let articulo = f
                .articulo_id
                .and_then(|a| articulos.iter().find(|x| x.id == a));
            Producto {
                id: f.id,
                codigo: f.codigo,
                cliente_id: f.cliente_id,
                cliente_codigo: cliente.map(|c| c.codigo.clone()).unwrap_or_default(),
                cliente_nombre: cliente.map(|c| c.nombre.clone()).unwrap_or_default(),
                nombre: f.nombre,
                descripcion: f.descripcion,
                fabricante: f.fabricante,
                ean: f.ean,
                precio_venta_cent: f.precio_venta_cent,
                moneda: f.moneda,
                peso_g: f.peso_g,
                largo_mm: f.largo_mm,
                ancho_mm: f.ancho_mm,
                alto_mm: f.alto_mm,
                estado: f.estado,
                motivo: f.motivo,
                articulo_id: f.articulo_id,
                articulo_codigo: articulo.map(|a| a.codigo.clone()),
                precio_publicado_cent: articulo.map(|a| a.precio_venta_cent),
                creado_en: f.creado_en,
                revisado_en: f.revisado_en,
            }
        })
        .collect())
}

async fn uno(conexion: &mut MySqlConnection, id: u64) -> Resultado<Producto> {
    let fila = repo::producto_por_id(conexion, id, false)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("producto".into()))?;
    completar(conexion, vec![fila])
        .await?
        .pop()
        .ok_or_else(|| ErrorNucleo::NoEncontrado("producto".into()))
}

/// Avisa al cliente vendedor de una decisión sobre su producto, si tiene cuenta.
async fn avisar_al_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    producto_id: u64,
    titulo: &str,
    cuerpo: &str,
) -> Resultado<Option<u64>> {
    let Some(usuario) = terceros_if::cliente(conexion, cliente_id)
        .await?
        .and_then(|c| c.usuario_id)
    else {
        return Ok(None);
    };
    if !interfaz::usuario_activo(conexion, usuario).await? {
        return Ok(None);
    }
    let aviso = notif::interfaz::NuevoAviso::new(EVENTO_PRODUCTO_REVISADO, titulo)
        .con_cuerpo(cuerpo)
        .sobre(ENTIDAD, producto_id);
    notif::interfaz::avisar(
        conexion,
        &notif::interfaz::Destino::Usuario(usuario),
        &aviso,
    )
    .await?;
    Ok(Some(usuario))
}

impl ServicioMarketplace {
    /// Busca la ficha de cliente del actor, dada de alta, para sus productos.
    async fn cliente_vendedor(
        conexion: &mut MySqlConnection,
        actor: &Sujeto,
    ) -> Resultado<terceros_if::ClienteBreve> {
        let cliente = terceros_if::cliente_de_usuario(conexion, actor.usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::Conflicto(
                    "tu cuenta no tiene ficha de cliente: pide a amaSón que la complete".into(),
                )
            })?;
        if cliente.estado != terceros_if::ESTADO_ALTA {
            return Err(ErrorNucleo::Conflicto(
                "tu ficha de cliente está de baja: no puedes proponer productos".into(),
            ));
        }
        Ok(cliente)
    }

    /// El cliente propone un producto para vender (permiso `marketplace.mis_productos_proponer`;
    /// RF-146). Queda pendiente de revisión y se avisa a quien puede publicarlo. Devuelve el
    /// producto y los usuarios avisados (para anunciarlo al momento, RNF-12).
    pub async fn proponer_producto(
        &self,
        actor: &Sujeto,
        ficha: &FichaProducto<'_>,
    ) -> Resultado<(Producto, Vec<u64>)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_PRODUCTOS_PROPONER, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                json!({ "cambio": "alta" }),
                permiso::MIS_PRODUCTOS_PROPONER,
            )
            .await);
        }
        let comprobada = comprobar_ficha(ficha)?;
        let cliente = Self::cliente_vendedor(&mut tx, actor).await?;
        let id = repo::crear_producto(&mut tx, cliente.id, &comprobada.datos(), actor.usuario_id)
            .await?;
        let mut despues = comprobada.para_auditoria();
        despues["cliente_id"] = json!(cliente.id);
        despues["estado"] = json!(EstadoProducto::Pendiente.como_texto());
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_despues(despues),
        )
        .await?;
        let producto = uno(&mut tx, id).await?;
        let titulo = format!("Producto para revisar: {}", producto.nombre);
        let cuerpo = format!(
            "{} ({}) propone vender «{}» en el Marketplace. Revísalo en «Productos de clientes».",
            producto.cliente_nombre, producto.cliente_codigo, producto.nombre
        );
        let aviso = notif::interfaz::NuevoAviso::new(EVENTO_PRODUCTO_PROPUESTO, &titulo)
            .con_cuerpo(&cuerpo)
            .sobre(ENTIDAD, id);
        let avisados =
            interfaz::usuarios_con_permiso(&mut tx, permiso::PRODUCTOS_PUBLICAR, None).await?;
        notif::interfaz::avisar_a_usuarios(&mut tx, &avisados, &aviso).await?;
        tx.commit().await?;
        Ok((producto, avisados))
    }

    /// Corrige un producto propio pendiente o rechazado; vuelve a quedar pendiente (permiso
    /// `marketplace.mis_productos_proponer`). Un producto ajeno se responde como inexistente.
    pub async fn modificar_mi_producto(
        &self,
        actor: &Sujeto,
        producto_id: u64,
        ficha: &FichaProducto<'_>,
    ) -> Resultado<Producto> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_PRODUCTOS_PROPONER, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                json!({ "producto_id": producto_id }),
                permiso::MIS_PRODUCTOS_PROPONER,
            )
            .await);
        }
        let comprobada = comprobar_ficha(ficha)?;
        let cliente = Self::cliente_vendedor(&mut tx, actor).await?;
        let fila = repo::producto_por_id(&mut tx, producto_id, true)
            .await?
            .filter(|f| f.cliente_id == cliente.id)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("producto".into()))?;
        let estado = EstadoProducto::desde_texto(&fila.estado)?;
        if !matches!(
            estado,
            EstadoProducto::Pendiente | EstadoProducto::Rechazado
        ) {
            return Err(ErrorNucleo::Conflicto(
                "solo se corrige un producto pendiente o rechazado; si ya está a la venta, \
                 retíralo y propón otro"
                    .into(),
            ));
        }
        repo::modificar_producto(&mut tx, producto_id, &comprobada.datos(), actor.usuario_id)
            .await?;
        let mut despues = comprobada.para_auditoria();
        despues["estado"] = json!(EstadoProducto::Pendiente.como_texto());
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(producto_id)
                .con_antes(json!({
                    "nombre": fila.nombre,
                    "precio_venta_cent": fila.precio_venta_cent,
                    "estado": fila.estado,
                }))
                .con_despues(despues),
        )
        .await?;
        let producto = uno(&mut tx, producto_id).await?;
        tx.commit().await?;
        Ok(producto)
    }

    /// El cliente retira un producto propio pendiente o publicado (permiso
    /// `marketplace.mis_productos_proponer`). Si estaba a la venta, el artículo se da de baja.
    pub async fn retirar_mi_producto(
        &self,
        actor: &Sujeto,
        producto_id: u64,
    ) -> Resultado<Producto> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_PRODUCTOS_PROPONER, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Baja,
                ENTIDAD,
                json!({ "producto_id": producto_id }),
                permiso::MIS_PRODUCTOS_PROPONER,
            )
            .await);
        }
        let cliente = Self::cliente_vendedor(&mut tx, actor).await?;
        let fila = repo::producto_por_id(&mut tx, producto_id, true)
            .await?
            .filter(|f| f.cliente_id == cliente.id)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("producto".into()))?;
        self.retirar(&mut tx, actor, fila, "Retirado por el cliente")
            .await?;
        let producto = uno(&mut tx, producto_id).await?;
        tx.commit().await?;
        Ok(producto)
    }

    /// Retira un producto pendiente o publicado y da de baja su artículo, con su apunte.
    async fn retirar(
        &self,
        tx: &mut MySqlConnection,
        actor: &Sujeto,
        fila: FilaProducto,
        motivo: &str,
    ) -> Resultado<()> {
        let estado = EstadoProducto::desde_texto(&fila.estado)?;
        if !matches!(
            estado,
            EstadoProducto::Pendiente | EstadoProducto::Publicado
        ) {
            return Err(ErrorNucleo::Conflicto(
                "solo se retira un producto pendiente o a la venta".into(),
            ));
        }
        if let (EstadoProducto::Publicado, Some(articulo)) = (estado, fila.articulo_id) {
            ::catalogo::interfaz::cambiar_venta_de_articulo(
                tx,
                articulo,
                false,
                Some(motivo),
                actor.usuario_id,
            )
            .await?;
        }
        repo::cambiar_estado_producto(
            tx,
            fila.id,
            EstadoProducto::Retirado.como_texto(),
            Some(motivo),
            None,
            false,
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            tx,
            &Apunte::new(CODIGO, Accion::Baja, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(fila.id)
                .con_antes(json!({ "estado": fila.estado }))
                .con_despues(json!({
                    "estado": EstadoProducto::Retirado.como_texto(),
                    "motivo": motivo,
                    "articulo_id": fila.articulo_id,
                })),
        )
        .await?;
        Ok(())
    }

    /// Productos propios, del más reciente al más antiguo (permiso
    /// `marketplace.mis_productos_proponer`).
    pub async fn mis_productos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroProductos,
    ) -> Resultado<Pagina<Producto>> {
        let orden = Orden::analizar(filtro.orden.as_deref(), repo::ORDEN_PRODUCTOS)?;
        validar_paginacion(filtro.pagina, filtro.tam, TAM_MAXIMO_PRODUCTOS)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MIS_PRODUCTOS_PROPONER, None) {
            return Err(prohibido(permiso::MIS_PRODUCTOS_PROPONER));
        }
        let Some(cliente) =
            terceros_if::cliente_de_usuario(&mut conexion, actor.usuario_id).await?
        else {
            return Ok(Pagina {
                datos: Vec::new(),
                pagina: filtro.pagina,
                tam: filtro.tam,
                total: 0,
            });
        };
        self.pagina(&mut conexion, Some(cliente.id), filtro, &orden)
            .await
    }

    async fn pagina(
        &self,
        conexion: &mut MySqlConnection,
        cliente_id: Option<u64>,
        filtro: &FiltroProductos,
        orden: &Orden,
    ) -> Resultado<Pagina<Producto>> {
        let (filas, total) = repo::listar_productos(
            conexion,
            cliente_id,
            filtro.estado.map(EstadoProducto::como_texto),
            filtro.tam,
            desplazamiento(filtro.pagina, filtro.tam),
            orden,
        )
        .await?;
        Ok(Pagina {
            datos: completar(conexion, filas).await?,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Productos de todos los clientes para revisarlos (permiso `marketplace.productos_publicar`).
    pub async fn listar_productos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroProductos,
    ) -> Resultado<Pagina<Producto>> {
        let orden = Orden::analizar(filtro.orden.as_deref(), repo::ORDEN_PRODUCTOS)?;
        validar_paginacion(filtro.pagina, filtro.tam, TAM_MAXIMO_PRODUCTOS)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::PRODUCTOS_PUBLICAR, None) {
            return Err(prohibido(permiso::PRODUCTOS_PUBLICAR));
        }
        self.pagina(&mut conexion, None, filtro, &orden).await
    }

    /// Un producto: lo ve administración (`marketplace.productos_publicar`) o el cliente que lo
    /// propuso (`marketplace.mis_productos_proponer`); para cualquier otro, no existe.
    pub async fn consultar_producto(
        &self,
        actor: &Sujeto,
        producto_id: u64,
    ) -> Resultado<Producto> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if matriz.puede(actor, permiso::PRODUCTOS_PUBLICAR, None) {
            return uno(&mut conexion, producto_id).await;
        }
        if !matriz.puede(actor, permiso::MIS_PRODUCTOS_PROPONER, None) {
            return Err(prohibido(permiso::PRODUCTOS_PUBLICAR));
        }
        let cliente = terceros_if::cliente_de_usuario(&mut conexion, actor.usuario_id).await?;
        let producto = uno(&mut conexion, producto_id).await?;
        if cliente.is_some_and(|c| c.id == producto.cliente_id) {
            Ok(producto)
        } else {
            Err(ErrorNucleo::NoEncontrado("producto".into()))
        }
    }

    /// Comprueba el permiso de administración y bloquea el producto.
    async fn para_revisar(
        &self,
        actor: &Sujeto,
        producto_id: u64,
        accion: Accion,
    ) -> Resultado<(sqlx::Transaction<'static, sqlx::MySql>, FilaProducto)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::PRODUCTOS_PUBLICAR, None) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                json!({ "producto_id": producto_id }),
                permiso::PRODUCTOS_PUBLICAR,
            )
            .await);
        }
        let fila = repo::producto_por_id(&mut tx, producto_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("producto".into()))?;
        Ok((tx, fila))
    }

    /// Publica un producto pendiente (permiso `marketplace.productos_publicar`; RF-146): crea su
    /// artículo en el catálogo con origen `vendedor`, con el cliente como proveedor preferente,
    /// y avisa al cliente. Devuelve el producto y el usuario avisado.
    pub async fn publicar_producto(
        &self,
        actor: &Sujeto,
        producto_id: u64,
        datos: &Publicacion<'_>,
    ) -> Resultado<(Producto, Option<u64>)> {
        let (mut tx, fila) = self
            .para_revisar(actor, producto_id, Accion::Modificacion)
            .await?;
        if fila.estado != EstadoProducto::Pendiente.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "solo se publica un producto pendiente de revisión".into(),
            ));
        }
        if datos.impuesto.trim().is_empty() {
            return Err(ErrorNucleo::validacion(
                "impuesto",
                "elige el tipo de impuesto del producto",
            ));
        }
        let cliente = terceros_if::cliente(&mut tx, fila.cliente_id)
            .await?
            .filter(|c| c.estado == terceros_if::ESTADO_ALTA)
            .ok_or_else(|| {
                ErrorNucleo::Conflicto("el cliente está de baja: no se puede publicar".into())
            })?;
        let precio_venta = datos.precio_venta_cent.unwrap_or(fila.precio_venta_cent);
        let (proveedor_id, proveedor_nuevo) =
            terceros_if::proveedor_de_cliente(&mut tx, cliente.id, actor.usuario_id).await?;
        let (articulo_id, articulo_codigo) = ::catalogo::interfaz::crear_articulo_de_vendedor(
            &mut tx,
            &::catalogo::interfaz::ArticuloDeVendedor {
                codigo: datos.codigo_articulo,
                ean: fila.ean.as_deref(),
                nombre: &fila.nombre,
                descripcion: Some(&fila.descripcion),
                fabricante: fila.fabricante.as_deref(),
                precio_venta_cent: precio_venta,
                moneda: &fila.moneda,
                impuesto: datos.impuesto,
                peso_g: fila.peso_g,
                largo_mm: fila.largo_mm,
                ancho_mm: fila.ancho_mm,
                alto_mm: fila.alto_mm,
                proveedor_id,
                precio_compra_cent: fila.precio_venta_cent,
                referencia_proveedor: Some(&fila.codigo),
            },
            actor.usuario_id,
        )
        .await?;
        repo::cambiar_estado_producto(
            &mut tx,
            producto_id,
            EstadoProducto::Publicado.como_texto(),
            None,
            Some(articulo_id),
            true,
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(producto_id)
                .con_antes(json!({ "estado": fila.estado }))
                .con_despues(json!({
                    "estado": EstadoProducto::Publicado.como_texto(),
                    "articulo_id": articulo_id,
                    "articulo_codigo": articulo_codigo,
                    "precio_venta_cent": precio_venta,
                    "precio_compra_cent": fila.precio_venta_cent,
                    "impuesto": datos.impuesto.trim(),
                    "proveedor_id": proveedor_id,
                    "proveedor_nuevo": proveedor_nuevo,
                })),
        )
        .await?;
        let avisado = avisar_al_cliente(
            &mut tx,
            cliente.id,
            producto_id,
            &format!("Tu producto ya está a la venta: {}", fila.nombre),
            &format!(
                "amaSón ha publicado «{}» en el Marketplace con el código {articulo_codigo}. \
                 Cuando alguien lo compre, Logística pasará a recogerlo a tu dirección.",
                fila.nombre
            ),
        )
        .await?;
        let producto = uno(&mut tx, producto_id).await?;
        tx.commit().await?;
        Ok((producto, avisado))
    }

    /// Rechaza un producto pendiente con un motivo para el cliente (permiso
    /// `marketplace.productos_publicar`). El cliente puede corregirlo y volver a enviarlo.
    pub async fn rechazar_producto(
        &self,
        actor: &Sujeto,
        producto_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<(Producto, Option<u64>)> {
        let (mut tx, fila) = self
            .para_revisar(actor, producto_id, Accion::Modificacion)
            .await?;
        let motivo = motivo_obligatorio(motivo)?;
        if fila.estado != EstadoProducto::Pendiente.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "solo se rechaza un producto pendiente de revisión".into(),
            ));
        }
        repo::cambiar_estado_producto(
            &mut tx,
            producto_id,
            EstadoProducto::Rechazado.como_texto(),
            Some(&motivo),
            None,
            true,
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(producto_id)
                .con_antes(json!({ "estado": fila.estado }))
                .con_despues(json!({
                    "estado": EstadoProducto::Rechazado.como_texto(),
                    "motivo": motivo,
                })),
        )
        .await?;
        let avisado = avisar_al_cliente(
            &mut tx,
            fila.cliente_id,
            producto_id,
            &format!("Revisa tu producto: {}", fila.nombre),
            &format!(
                "amaSón no ha publicado «{}». Motivo: {motivo}\nPuedes corregirlo en «Mis \
                 productos» y volver a enviarlo.",
                fila.nombre
            ),
        )
        .await?;
        let producto = uno(&mut tx, producto_id).await?;
        tx.commit().await?;
        Ok((producto, avisado))
    }

    /// Retira de la venta un producto publicado (o descarta uno pendiente) con un motivo para el
    /// cliente (permiso `marketplace.productos_publicar`). Su artículo se da de baja.
    pub async fn retirar_producto(
        &self,
        actor: &Sujeto,
        producto_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<(Producto, Option<u64>)> {
        let (mut tx, fila) = self.para_revisar(actor, producto_id, Accion::Baja).await?;
        let motivo = motivo_obligatorio(motivo)?;
        let (cliente_id, nombre) = (fila.cliente_id, fila.nombre.clone());
        self.retirar(&mut tx, actor, fila, &motivo).await?;
        let avisado = avisar_al_cliente(
            &mut tx,
            cliente_id,
            producto_id,
            &format!("Producto retirado: {nombre}"),
            &format!("amaSón ha retirado «{nombre}» del Marketplace. Motivo: {motivo}"),
        )
        .await?;
        let producto = uno(&mut tx, producto_id).await?;
        tx.commit().await?;
        Ok((producto, avisado))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ficha() -> FichaProducto<'static> {
        FichaProducto {
            nombre: "Cuenco de cerámica",
            descripcion: "Hecho a mano en Málaga",
            precio_venta_cent: 1500,
            ..Default::default()
        }
    }

    #[test]
    fn una_ficha_valida_se_queda_en_euros() {
        let f = comprobar_ficha(&ficha()).expect("válida");
        assert_eq!(f.moneda, "EUR");
        assert_eq!(f.nombre, "Cuenco de cerámica");
    }

    #[test]
    fn la_descripcion_es_obligatoria() {
        let mut f = ficha();
        f.descripcion = "   ";
        let e = comprobar_ficha(&f).expect_err("sin descripción");
        assert!(format!("{e:?}").contains("descripcion"));
    }

    #[test]
    fn precio_negativo_y_peso_cero_no_valen() {
        let mut f = ficha();
        f.precio_venta_cent = -1;
        assert!(comprobar_ficha(&f).is_err());
        let mut f = ficha();
        f.peso_g = Some(0);
        assert!(comprobar_ficha(&f).is_err());
    }

    #[test]
    fn el_motivo_es_obligatorio_y_limitado() {
        assert!(motivo_obligatorio(None).is_err());
        assert!(motivo_obligatorio(Some("  ")).is_err());
        assert!(motivo_obligatorio(Some(&"x".repeat(501))).is_err());
        assert_eq!(
            motivo_obligatorio(Some(" foto borrosa ")).expect("ok"),
            "foto borrosa"
        );
    }

    #[test]
    fn los_estados_van_y_vuelven_del_texto() {
        for e in [
            EstadoProducto::Pendiente,
            EstadoProducto::Publicado,
            EstadoProducto::Rechazado,
            EstadoProducto::Retirado,
        ] {
            assert_eq!(EstadoProducto::desde_texto(e.como_texto()).expect("ok"), e);
        }
        assert!(EstadoProducto::desde_texto("borrador").is_err());
    }
}
