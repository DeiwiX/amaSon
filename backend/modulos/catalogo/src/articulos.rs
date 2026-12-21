//! Fichas de artículos (RF-05, RF-113, RF-114; PI-04, PI-16, PI-97, PI-98, PI-100).
//!
//! - Consultan, crean, modifican y dan de baja quienes tienen el permiso `catalogo.articulos_*`
//!   sobre compras, el departamento responsable de los artículos (matriz de permisos).
//! - La ficha lleva código (SKU elegido o `ART-000123`), EAN, nombre, descripción, fabricante,
//!   precio de venta sin impuestos con su moneda, tipo de impuesto, peso y medidas, si amaSón
//!   guarda existencias propias y el umbral de existencias bajas (PI-04, PI-16, PI-100).
//! - Cada cambio de precio queda en la auditoría con el precio anterior y el nuevo (RF-05).
//! - La baja conserva la ficha y admite un alta posterior; la eliminación definitiva solo se hace
//!   con el artículo de baja y si ningún pedido, movimiento ni compra lo cita (PI-98, P-08, RNF-08).
//! - El filtro por existencias de RF-114 lo da el módulo de almacén, que es quien las guarda.

use chrono::NaiveDate;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};

use crate::dominio::{self, EstadoFicha, porcentaje_como_numero};
use crate::proveedores::{ProveedorDeArticulo, proveedores_con_nombre};
use crate::repositorio::{self as repo, DatosArticulo, FilaArticulo, FiltroArticulos};
use crate::servicio::{
    DEPARTAMENTO_ARTICULOS, Pagina, ServicioCatalogo, denegar, permitido, prohibido,
    texto_de_busqueda, validar_paginacion,
};
use crate::{CODIGO, permiso};

pub(crate) const ENTIDAD: &str = "catalogo_articulo";
const ESTADO_BAJA: &str = "baja";
/// Longitud máxima de la descripción.
pub(crate) const MAXIMO_DESCRIPCION: usize = 5000;

/// Datos para dar de alta un artículo.
#[derive(Debug, Clone)]
pub struct NuevoArticulo<'a> {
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
    /// amaSón guarda existencias propias del artículo (PI-16). Por defecto, sí.
    pub gestiona_stock: Option<bool>,
    /// Umbral de existencias bajas; sin él se usa el parámetro general (PI-100).
    pub stock_minimo: Option<u32>,
    /// Dónde está la mercancía: `almacen_propio` (por defecto) o `vendedor` (HU-21, RL2 §5)
    /// **[PROVISIONAL · PI-120]**.
    pub origen_stock: Option<&'a str>,
}

/// Cambios en una ficha. Lo que va a `None` no se toca; `Some(None)` borra el dato.
#[derive(Debug, Clone, Default)]
pub struct CambiosArticulo<'a> {
    pub ean: Option<Option<&'a str>>,
    pub nombre: Option<&'a str>,
    pub descripcion: Option<Option<&'a str>>,
    pub fabricante: Option<Option<&'a str>>,
    pub precio_venta_cent: Option<i64>,
    pub moneda: Option<&'a str>,
    pub impuesto: Option<&'a str>,
    pub peso_g: Option<Option<u32>>,
    pub largo_mm: Option<Option<u32>>,
    pub ancho_mm: Option<Option<u32>>,
    pub alto_mm: Option<Option<u32>>,
    pub gestiona_stock: Option<bool>,
    pub stock_minimo: Option<Option<u32>>,
    /// `almacen_propio` o `vendedor` **[PROVISIONAL · PI-120]**.
    pub origen_stock: Option<&'a str>,
}

impl CambiosArticulo<'_> {
    fn vacio(&self) -> bool {
        self.ean.is_none()
            && self.nombre.is_none()
            && self.descripcion.is_none()
            && self.fabricante.is_none()
            && self.precio_venta_cent.is_none()
            && self.moneda.is_none()
            && self.impuesto.is_none()
            && self.peso_g.is_none()
            && self.largo_mm.is_none()
            && self.ancho_mm.is_none()
            && self.alto_mm.is_none()
            && self.gestiona_stock.is_none()
            && self.stock_minimo.is_none()
            && self.origen_stock.is_none()
    }
}

/// Filtro por existencias reales (RF-114).
#[derive(Debug, Clone, Copy)]
pub struct FiltroExistencias<'a> {
    /// `true`: solo los que tienen unidades; `false`: solo los que no.
    pub con: bool,
    /// Artículos con unidades libres, según `almacen::interfaz::articulos_con_existencias`.
    pub articulos_con_unidades: &'a [u64],
}

/// Filtros y página del listado de artículos (RF-114: filtros combinables).
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub estado: Option<EstadoFicha>,
    /// Texto contenido en el nombre, el código, el EAN o el fabricante.
    pub buscar: Option<&'a str>,
    /// Solo los artículos que sirve este proveedor.
    pub proveedor_id: Option<u64>,
    /// Código del tipo de impuesto.
    pub impuesto: Option<&'a str>,
    /// Texto contenido en el fabricante.
    pub fabricante: Option<&'a str>,
    /// Precio de venta mínimo, en céntimos.
    pub precio_desde: Option<i64>,
    /// Precio de venta máximo, en céntimos.
    pub precio_hasta: Option<i64>,
    pub gestiona_stock: Option<bool>,
    /// Solo los de este origen de la mercancía **[PROVISIONAL · PI-120]**.
    pub origen_stock: Option<&'a str>,
    /// Con unidades libres en almacén (`con: true`) o sin ellas. La lista de artículos con
    /// unidades la da el módulo `almacen` (`articulos_con_existencias`), que es quien las guarda:
    /// `catalogo` no lee sus tablas (RF-114, QA-20).
    pub existencias: Option<FiltroExistencias<'a>>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::servicio::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroListado<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            estado: None,
            buscar: None,
            proveedor_id: None,
            impuesto: None,
            fabricante: None,
            precio_desde: None,
            precio_hasta: None,
            gestiona_stock: None,
            origen_stock: None,
            existencias: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Artículo tal como se muestra en los listados.
#[derive(Debug, Clone, PartialEq)]
pub struct ResumenArticulo {
    pub id: u64,
    pub codigo: String,
    pub ean: Option<String>,
    pub nombre: String,
    pub fabricante: Option<String>,
    pub precio_venta_cent: i64,
    pub moneda: String,
    pub impuesto: String,
    /// Porcentaje del impuesto (21.0).
    pub porcentaje_impuesto: f64,
    pub gestiona_stock: bool,
    /// `almacen_propio` o `vendedor` **[PROVISIONAL · PI-120]**.
    pub origen_stock: String,
    pub estado: String,
    /// Primeros 16 caracteres de la huella de su foto, si tiene **[PROPUESTA · RF-142]**.
    pub imagen_huella: Option<String>,
}

impl From<FilaArticulo> for ResumenArticulo {
    fn from(f: FilaArticulo) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            ean: f.ean,
            nombre: f.nombre,
            fabricante: f.fabricante,
            precio_venta_cent: f.precio_venta_cent,
            moneda: f.moneda,
            impuesto: f.impuesto_codigo,
            porcentaje_impuesto: porcentaje_como_numero(f.porcentaje_centesimas),
            gestiona_stock: f.gestiona_stock,
            origen_stock: f.origen_stock,
            estado: f.estado,
            imagen_huella: f.imagen_huella,
        }
    }
}

/// Ficha completa de un artículo.
#[derive(Debug, Clone, PartialEq)]
pub struct Articulo {
    pub id: u64,
    pub codigo: String,
    pub ean: Option<String>,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub fabricante: Option<String>,
    pub precio_venta_cent: i64,
    pub moneda: String,
    pub impuesto: String,
    pub porcentaje_impuesto: f64,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    pub gestiona_stock: bool,
    pub stock_minimo: Option<u32>,
    /// `almacen_propio` o `vendedor` **[PROVISIONAL · PI-120]**.
    pub origen_stock: String,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
    /// Proveedores que lo sirven: primero el preferente (PI-99).
    pub proveedores: Vec<ProveedorDeArticulo>,
    /// Primeros 16 caracteres de la huella de su foto, si tiene **[PROPUESTA · RF-142]**.
    pub imagen_huella: Option<String>,
}

pub(crate) fn duplicado(campo: &'static str) -> ErrorNucleo {
    ErrorNucleo::Conflicto(match campo {
        "codigo" => "ya existe un artículo con ese código".into(),
        _ => "ya existe un artículo con ese EAN".into(),
    })
}

fn para_auditoria(d: &DatosArticulo<'_>, impuesto: &str) -> Value {
    json!({
        "ean": d.ean,
        "nombre": d.nombre,
        "descripcion": d.descripcion,
        "fabricante": d.fabricante,
        "precio_venta_cent": d.precio_venta_cent,
        "moneda": d.moneda,
        "impuesto": impuesto,
        "peso_g": d.peso_g,
        "largo_mm": d.largo_mm,
        "ancho_mm": d.ancho_mm,
        "alto_mm": d.alto_mm,
        "gestiona_stock": d.gestiona_stock,
        "stock_minimo": d.stock_minimo,
        "origen_stock": d.origen_stock,
    })
}

/// Tipo de impuesto vigente por su código (id y código canónico).
pub(crate) async fn impuesto_vigente(
    conexion: &mut sqlx::MySqlConnection,
    codigo: &str,
) -> Resultado<(u64, String)> {
    let codigo = dominio::codigo_impuesto(codigo)
        .map_err(|_| ErrorNucleo::validacion("impuesto", "no es un código de impuesto válido"))?;
    match repo::impuesto_por_codigo(conexion, &codigo).await? {
        Some(t) if t.vigente => Ok((t.id, t.codigo)),
        Some(_) => Err(ErrorNucleo::validacion(
            "impuesto",
            "ese tipo de impuesto no está vigente",
        )),
        None => Err(ErrorNucleo::validacion(
            "impuesto",
            "no existe ese tipo de impuesto",
        )),
    }
}

fn opcion_texto(campo: &str, valor: Option<&str>, maximo: usize) -> Resultado<Option<String>> {
    dominio::texto_opcional(campo, valor, maximo)
}

pub(crate) fn ean_opcional(valor: Option<&str>) -> Resultado<Option<String>> {
    match valor.map(str::trim).filter(|t| !t.is_empty()) {
        Some(e) => dominio::ean(e).map(Some),
        None => Ok(None),
    }
}

impl ServicioCatalogo {
    /// Lista artículos con filtros combinables (permiso `catalogo.articulos_ver`; RF-114).
    pub async fn listar_articulos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<ResumenArticulo>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_ARTICULOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = texto_de_busqueda(filtro.buscar)?;
        let fabricante = texto_de_busqueda(filtro.fabricante)
            .map_err(|_| ErrorNucleo::validacion("fabricante", "admite hasta 100 caracteres"))?;
        let impuesto = match filtro.impuesto.map(str::trim).filter(|t| !t.is_empty()) {
            Some(i) => Some(
                dominio::codigo_impuesto(i)
                    .map_err(|_| ErrorNucleo::validacion("impuesto", "no es un código válido"))?,
            ),
            None => None,
        };
        if let (Some(d), Some(h)) = (filtro.precio_desde, filtro.precio_hasta)
            && d > h
        {
            return Err(ErrorNucleo::validacion(
                "precio_hasta",
                "no puede ser menor que precio_desde",
            ));
        }
        let origen_stock = filtro
            .origen_stock
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(dominio::origen_stock)
            .transpose()?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_VER,
            DEPARTAMENTO_ARTICULOS,
        ) {
            return Err(prohibido(permiso::ARTICULOS_VER));
        }
        let (filas, total) = repo::listar_articulos(
            &mut conexion,
            &FiltroArticulos {
                orden,
                estado: filtro.estado.map(EstadoFicha::como_texto),
                buscar,
                proveedor_id: filtro.proveedor_id,
                impuesto: impuesto.as_deref(),
                fabricante,
                precio_desde: filtro.precio_desde,
                precio_hasta: filtro.precio_hasta,
                gestiona_stock: filtro.gestiona_stock,
                origen_stock,
                existencias: filtro
                    .existencias
                    .map(|e| (e.con, e.articulos_con_unidades)),
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: filas.into_iter().map(Into::into).collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Devuelve la ficha completa de un artículo con sus proveedores (permiso
    /// `catalogo.articulos_ver`). El precio de compra solo va con `catalogo.articulos_modificar`.
    pub async fn consultar_articulo(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
    ) -> Resultado<Articulo> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_VER,
            DEPARTAMENTO_ARTICULOS,
        ) {
            return Err(prohibido(permiso::ARTICULOS_VER));
        }
        let f = repo::articulo_por_id(&mut conexion, articulo_id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("artículo".into()))?;
        // QA-21 (RNF-05) [PROPUESTA]: el precio de compra es dato de compras; solo lo ve quien
        // mantiene los artículos y sus proveedores (`catalogo.articulos_modificar`). La matriz no
        // tiene un permiso propio para él.
        let con_precio = permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_MODIFICAR,
            DEPARTAMENTO_ARTICULOS,
        );
        let proveedores = proveedores_con_nombre(&mut conexion, articulo_id, con_precio).await?;
        Ok(Articulo {
            id: f.id,
            codigo: f.codigo,
            ean: f.ean,
            nombre: f.nombre,
            descripcion: f.descripcion,
            fabricante: f.fabricante,
            precio_venta_cent: f.precio_venta_cent,
            moneda: f.moneda,
            impuesto: f.impuesto_codigo,
            porcentaje_impuesto: porcentaje_como_numero(f.porcentaje_centesimas),
            peso_g: f.peso_g,
            largo_mm: f.largo_mm,
            ancho_mm: f.ancho_mm,
            alto_mm: f.alto_mm,
            gestiona_stock: f.gestiona_stock,
            stock_minimo: f.stock_minimo,
            origen_stock: f.origen_stock,
            estado: f.estado,
            fecha_alta: f.fecha_alta,
            fecha_baja: f.fecha_baja,
            motivo_baja: f.motivo_baja,
            proveedores,
            imagen_huella: f.imagen_huella,
        })
    }

    /// Da de alta un artículo (permiso `catalogo.articulos_crear`).
    ///
    /// Devuelve su identificador y su código (el SKU indicado o `ART-000123`).
    pub async fn crear_articulo(
        &self,
        actor: &Sujeto,
        datos: &NuevoArticulo<'_>,
    ) -> Resultado<(u64, String)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_CREAR,
            DEPARTAMENTO_ARTICULOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "cambio": "alta" }),
                permiso::ARTICULOS_CREAR,
            )
            .await);
        }
        let codigo = match datos.codigo.map(str::trim).filter(|c| !c.is_empty()) {
            Some(c) => Some(dominio::codigo_articulo(c)?),
            None => None,
        };
        let ean = ean_opcional(datos.ean)?;
        let nombre = dominio::texto("nombre", datos.nombre, 150)?;
        let descripcion =
            dominio::texto_largo("descripcion", datos.descripcion, MAXIMO_DESCRIPCION)?;
        let fabricante = opcion_texto("fabricante", datos.fabricante, 100)?;
        let precio = dominio::precio("precio_venta", datos.precio_venta_cent)?;
        let moneda = dominio::moneda("moneda", datos.moneda)?;
        let peso_g = dominio::medida("peso_g", datos.peso_g)?;
        let largo_mm = dominio::medida("largo_mm", datos.largo_mm)?;
        let ancho_mm = dominio::medida("ancho_mm", datos.ancho_mm)?;
        let alto_mm = dominio::medida("alto_mm", datos.alto_mm)?;
        let origen_stock = match datos.origen_stock {
            Some(o) => dominio::origen_stock(o)?,
            None => dominio::ORIGEN_ALMACEN_PROPIO,
        };
        let (impuesto_id, impuesto) = impuesto_vigente(&mut tx, datos.impuesto).await?;
        if let Some(campo) =
            repo::duplicado_de_articulo(&mut tx, codigo.as_deref(), ean.as_deref(), None).await?
        {
            return Err(duplicado(campo));
        }
        let guardar = DatosArticulo {
            ean: ean.as_deref(),
            nombre: &nombre,
            descripcion: descripcion.as_deref(),
            fabricante: fabricante.as_deref(),
            precio_venta_cent: precio,
            moneda: &moneda,
            tipo_impuesto_id: impuesto_id,
            peso_g,
            largo_mm,
            ancho_mm,
            alto_mm,
            gestiona_stock: datos.gestiona_stock.unwrap_or(true),
            stock_minimo: datos.stock_minimo,
            origen_stock,
        };
        let (id, codigo) =
            repo::crear_articulo(&mut tx, codigo.as_deref(), &guardar, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ARTICULOS).await?;
        let mut despues = para_auditoria(&guardar, &impuesto);
        despues["codigo"] = json!(codigo);
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok((id, codigo))
    }

    /// Modifica la ficha de un artículo, incluido su precio (permiso
    /// `catalogo.articulos_modificar`; RF-05).
    ///
    /// El código no cambia. El precio anterior y el nuevo quedan en la auditoría.
    pub async fn modificar_articulo(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        cambios: &CambiosArticulo<'_>,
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
                json!({ "cambio": "modificar" }),
                permiso::ARTICULOS_MODIFICAR,
            )
            .await);
        }
        if cambios.vacio() {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::articulo_por_id(&mut tx, articulo_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("artículo".into()))?;
        let ean = match cambios.ean {
            Some(e) => ean_opcional(e)?,
            None => actual.ean.clone(),
        };
        let nombre = match cambios.nombre {
            Some(n) => dominio::texto("nombre", n, 150)?,
            None => actual.nombre.clone(),
        };
        let descripcion = match cambios.descripcion {
            Some(d) => dominio::texto_largo("descripcion", d, MAXIMO_DESCRIPCION)?,
            None => actual.descripcion.clone(),
        };
        let fabricante = match cambios.fabricante {
            Some(f) => opcion_texto("fabricante", f, 100)?,
            None => actual.fabricante.clone(),
        };
        let precio = match cambios.precio_venta_cent {
            Some(p) => dominio::precio("precio_venta", p)?,
            None => actual.precio_venta_cent,
        };
        let moneda = match cambios.moneda {
            Some(m) => dominio::moneda("moneda", m)?,
            None => actual.moneda.clone(),
        };
        let medida = |campo, cambio: Option<Option<u32>>, antes: Option<u32>| match cambio {
            Some(v) => dominio::medida(campo, v),
            None => Ok(antes),
        };
        let peso_g = medida("peso_g", cambios.peso_g, actual.peso_g)?;
        let largo_mm = medida("largo_mm", cambios.largo_mm, actual.largo_mm)?;
        let ancho_mm = medida("ancho_mm", cambios.ancho_mm, actual.ancho_mm)?;
        let alto_mm = medida("alto_mm", cambios.alto_mm, actual.alto_mm)?;
        let origen_stock = match cambios.origen_stock {
            Some(o) => dominio::origen_stock(o)?,
            None => actual.origen_stock.as_str(),
        };
        let (impuesto_id, impuesto) = match cambios.impuesto {
            Some(i) if !i.trim().eq_ignore_ascii_case(&actual.impuesto_codigo) => {
                impuesto_vigente(&mut tx, i).await?
            }
            _ => (actual.tipo_impuesto_id, actual.impuesto_codigo.clone()),
        };
        if ean != actual.ean
            && let Some(campo) =
                repo::duplicado_de_articulo(&mut tx, None, ean.as_deref(), Some(articulo_id))
                    .await?
        {
            return Err(duplicado(campo));
        }
        let antes = DatosArticulo {
            ean: actual.ean.as_deref(),
            nombre: &actual.nombre,
            descripcion: actual.descripcion.as_deref(),
            fabricante: actual.fabricante.as_deref(),
            precio_venta_cent: actual.precio_venta_cent,
            moneda: &actual.moneda,
            tipo_impuesto_id: actual.tipo_impuesto_id,
            peso_g: actual.peso_g,
            largo_mm: actual.largo_mm,
            ancho_mm: actual.ancho_mm,
            alto_mm: actual.alto_mm,
            gestiona_stock: actual.gestiona_stock,
            stock_minimo: actual.stock_minimo,
            origen_stock: &actual.origen_stock,
        };
        let despues = DatosArticulo {
            ean: ean.as_deref(),
            nombre: &nombre,
            descripcion: descripcion.as_deref(),
            fabricante: fabricante.as_deref(),
            precio_venta_cent: precio,
            moneda: &moneda,
            tipo_impuesto_id: impuesto_id,
            peso_g,
            largo_mm,
            ancho_mm,
            alto_mm,
            gestiona_stock: cambios.gestiona_stock.unwrap_or(actual.gestiona_stock),
            stock_minimo: cambios.stock_minimo.unwrap_or(actual.stock_minimo),
            origen_stock,
        };
        repo::modificar_articulo(&mut tx, articulo_id, &despues, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ARTICULOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(articulo_id)
                .con_departamento(departamento)
                .con_antes(para_auditoria(&antes, &actual.impuesto_codigo))
                .con_despues(para_auditoria(&despues, &impuesto)),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Da de baja un artículo (permiso `catalogo.articulos_dar_baja`; PI-98).
    ///
    /// La ficha se conserva y se puede reactivar. Un artículo de baja no se puede pedir.
    pub async fn dar_de_baja_articulo(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        self.cambiar_estado_articulo(actor, articulo_id, true, motivo)
            .await
    }

    /// Reactiva un artículo dado de baja (permiso `catalogo.articulos_dar_baja`; PI-98).
    pub async fn reactivar_articulo(&self, actor: &Sujeto, articulo_id: u64) -> Resultado<()> {
        self.cambiar_estado_articulo(actor, articulo_id, false, None)
            .await
    }

    async fn cambiar_estado_articulo(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        baja: bool,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let accion = if baja { Accion::Baja } else { Accion::Alta };
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_DAR_BAJA,
            DEPARTAMENTO_ARTICULOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(articulo_id),
                json!({ "cambio": if baja { "baja" } else { "reactivar" } }),
                permiso::ARTICULOS_DAR_BAJA,
            )
            .await);
        }
        let motivo = dominio::texto_opcional("motivo", motivo, 255)?;
        let actual = repo::articulo_por_id(&mut tx, articulo_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("artículo".into()))?;
        let esta_de_baja = actual.estado == ESTADO_BAJA;
        if baja == esta_de_baja {
            return Err(ErrorNucleo::Conflicto(if baja {
                "el artículo ya está dado de baja".into()
            } else {
                "el artículo no está dado de baja".into()
            }));
        }
        repo::cambiar_estado_articulo(
            &mut tx,
            articulo_id,
            baja,
            motivo.as_deref(),
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ARTICULOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(articulo_id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": actual.estado }))
                .con_despues(json!({
                    "estado": if baja { "baja" } else { "alta" },
                    "motivo": motivo,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Elimina definitivamente un artículo dado de baja (permiso `catalogo.articulos_eliminar`;
    /// PI-98, P-08).
    ///
    /// Si algún pedido, movimiento de almacén o compra lo cita, no se elimina (RNF-08): se queda de
    /// baja.
    pub async fn eliminar_articulo(&self, actor: &Sujeto, articulo_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_ELIMINAR,
            DEPARTAMENTO_ARTICULOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(articulo_id),
                json!({ "cambio": "eliminar" }),
                permiso::ARTICULOS_ELIMINAR,
            )
            .await);
        }
        let actual = repo::articulo_por_id(&mut tx, articulo_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("artículo".into()))?;
        if actual.estado != ESTADO_BAJA {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede eliminar un artículo dado de baja".into(),
            ));
        }
        let proveedores = repo::proveedores_de_articulo(&mut tx, articulo_id).await?;
        if !repo::eliminar_articulo(&mut tx, articulo_id).await? {
            return Err(ErrorNucleo::Conflicto(
                "el artículo aparece en pedidos, movimientos de almacén o compras: \
                 no se puede eliminar y se queda de baja"
                    .into(),
            ));
        }
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ARTICULOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(articulo_id)
                .con_departamento(departamento)
                .con_antes(json!({
                    "codigo": actual.codigo,
                    "nombre": actual.nombre,
                    "precio_venta_cent": actual.precio_venta_cent,
                    "moneda": actual.moneda,
                    "proveedores": proveedores.iter().map(|p| json!({
                        "proveedor_id": p.proveedor_id,
                        "precio_compra_cent": p.precio_compra_cent,
                        "moneda": p.moneda,
                        "preferente": p.preferente,
                    })).collect::<Vec<_>>(),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
