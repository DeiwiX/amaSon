//! Escaparate público del Marketplace (RF-142) **[PROPUESTA · RL2]**.
//!
//! - Lo ve cualquiera, sin sesión (RL2 §3: «acceso público sin barreras»). No necesita permiso y
//!   no se apunta en la auditoría, como el resto de consultas.
//! - Solo muestra artículos de alta del catálogo (PI-98), con su precio de venta sin impuestos,
//!   el porcentaje del impuesto y su disponibilidad.
//! - Disponibilidad: si amaSón lleva las existencias del artículo (gestiona stock y sale de un
//!   almacén propio), se muestran las unidades disponibles (sin las reservadas) en todos sus
//!   almacenes. Si no (dropshipping o mercancía del vendedor), no se muestran unidades y el
//!   artículo se da por disponible **[PROVISIONAL · PI-120]**.

use nucleo::{ErrorNucleo, Resultado};
use sqlx::MySqlConnection;

use crate::dominio::{self, TAM_MAXIMO};
use crate::servicio::{
    Pagina, ServicioMarketplace, desplazamiento, texto_de_busqueda, validar_paginacion,
};

/// Artículo tal como se ve en el escaparate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticuloEscaparate {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    /// Precio de venta sin impuestos, en céntimos.
    pub precio_venta_cent: i64,
    pub moneda: String,
    /// Porcentaje del impuesto en centésimas (21 % → 2100).
    pub porcentaje_impuesto_centesimas: i64,
    pub disponible: bool,
    /// Unidades disponibles, si amaSón lleva las existencias del artículo.
    pub existencias: Option<u64>,
    /// `almacen_propio` o `vendedor` **[PROVISIONAL · PI-120]**.
    pub origen_stock: String,
    /// Primeros 16 caracteres de la huella de su foto, si tiene **[PROPUESTA · RF-142]**.
    pub imagen_huella: Option<String>,
}

/// Filtro y página del escaparate.
#[derive(Debug, Clone)]
pub struct FiltroEscaparate<'a> {
    pub orden: Option<&'a str>,
    /// Texto contenido en el nombre, el código, el EAN o el fabricante.
    pub q: Option<&'a str>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroEscaparate<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            q: None,
            pagina: 1,
            tam: dominio::TAM_ESCAPARATE,
        }
    }
}

/// Unidades disponibles de un artículo en todos los almacenes.
pub(crate) async fn existencias_disponibles(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<std::collections::BTreeMap<u64, u64>> {
    let existencias = almacen::interfaz::existencias_de_articulo(conexion, articulo_id).await?;
    let filas: Vec<(u64, u32, u32)> = existencias
        .iter()
        .map(|e| (e.almacen_id, e.cantidad, e.cantidad_reservada))
        .collect();
    Ok(dominio::disponibles_por_almacen(&filas))
}

async fn para_escaparate(
    conexion: &mut MySqlConnection,
    articulo: ::catalogo::interfaz::ArticuloBreve,
) -> Resultado<ArticuloEscaparate> {
    let existencias =
        if dominio::cuenta_existencias(articulo.gestiona_stock, &articulo.origen_stock) {
            Some(
                existencias_disponibles(conexion, articulo.id)
                    .await?
                    .values()
                    .sum::<u64>(),
            )
        } else {
            None
        };
    Ok(ArticuloEscaparate {
        id: articulo.id,
        codigo: articulo.codigo,
        nombre: articulo.nombre,
        descripcion: articulo.descripcion,
        precio_venta_cent: articulo.precio_venta_cent,
        moneda: articulo.moneda,
        porcentaje_impuesto_centesimas: articulo.porcentaje_impuesto_centesimas,
        disponible: existencias.is_none_or(|e| e > 0),
        existencias,
        origen_stock: articulo.origen_stock,
        imagen_huella: articulo.imagen_huella,
    })
}

impl ServicioMarketplace {
    /// Página del escaparate, por nombre (público; RF-142).
    pub async fn listar_escaparate(
        &self,
        filtro: &FiltroEscaparate<'_>,
    ) -> Resultado<Pagina<ArticuloEscaparate>> {
        let orden = ::catalogo::interfaz::orden_escaparate(filtro.orden)?;
        validar_paginacion(filtro.pagina, filtro.tam, TAM_MAXIMO)?;
        let q = texto_de_busqueda(filtro.q)?;
        let mut conexion = self.pool.acquire().await?;
        let (articulos, total) = ::catalogo::interfaz::escaparate(
            &mut conexion,
            q,
            filtro.tam,
            desplazamiento(filtro.pagina, filtro.tam),
            orden,
        )
        .await?;
        let mut datos = Vec::with_capacity(articulos.len());
        for articulo in articulos {
            datos.push(para_escaparate(&mut conexion, articulo).await?);
        }
        Ok(Pagina {
            datos,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Ficha de un artículo del escaparate (público; RF-142). Un artículo dado de baja se
    /// responde como inexistente.
    pub async fn consultar_articulo(&self, articulo_id: u64) -> Resultado<ArticuloEscaparate> {
        let mut conexion = self.pool.acquire().await?;
        let articulo = ::catalogo::interfaz::articulo(&mut conexion, articulo_id)
            .await?
            .filter(|a| a.estado == ::catalogo::interfaz::ESTADO_ALTA)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("artículo".into()))?;
        para_escaparate(&mut conexion, articulo).await
    }
}
