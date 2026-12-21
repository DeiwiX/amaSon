//! Pedidos del propio cliente, para su panel (RF-26, RF-70).
//!
//! - Los consulta quien tiene `pedidos.mis_pedidos_ver` (el rol CLIENTE, «lo suyo» en la matriz).
//!   El permiso no da acceso a pedidos ajenos: el servicio busca la ficha de cliente vinculada al
//!   usuario y solo devuelve los pedidos de esa ficha.
//! - Un pedido de otro cliente se responde como inexistente (404), para no revelar que existe.
//! - Un usuario sin ficha de cliente vinculada (por ejemplo, personal de amaSón con el permiso)
//!   no tiene pedidos propios: el listado sale vacío.
//! - Las consultas no se apuntan en la auditoría, como el resto de consultas.

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use terceros::interfaz as terceros_if;

use crate::dominio::EstadoPedido;
use crate::gestion::{Pedido, ResumenPedido, ficha, resumenes};
use crate::permiso;
use crate::repositorio::{self as repo, FiltroPedidos};
use crate::servicio::{Pagina, ServicioPedidos, prohibido, validar_paginacion};

/// Filtros y página del listado de pedidos propios.
#[derive(Debug, Clone)]
pub struct FiltroMisPedidos {
    pub orden: Option<String>,
    pub estado: Option<EstadoPedido>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::servicio::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroMisPedidos {
    fn default() -> Self {
        Self {
            orden: None,
            estado: None,
            pagina: 1,
            tam: 50,
        }
    }
}

impl ServicioPedidos {
    /// Lista los pedidos del cliente que ha iniciado sesión, del más reciente al más antiguo
    /// (permiso `pedidos.mis_pedidos_ver`; RF-26, RF-70).
    pub async fn listar_mis_pedidos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroMisPedidos,
    ) -> Resultado<Pagina<ResumenPedido>> {
        let orden = Orden::analizar(filtro.orden.as_deref(), repo::ORDEN_PEDIDOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MIS_PEDIDOS_VER, None) {
            return Err(prohibido(permiso::MIS_PEDIDOS_VER));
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
        let clientes = [cliente.id];
        let (filas, total) = repo::listar_pedidos(
            &mut conexion,
            &FiltroPedidos {
                orden,
                estado: filtro.estado.map(EstadoPedido::como_texto),
                clientes: Some(&clientes),
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
                ..FiltroPedidos::default()
            },
        )
        .await?;
        Ok(Pagina {
            datos: resumenes(&mut conexion, filas).await?,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Devuelve uno de los pedidos del cliente que ha iniciado sesión, con sus líneas
    /// (permiso `pedidos.mis_pedidos_ver`; RF-26, RF-70).
    pub async fn consultar_mi_pedido(&self, actor: &Sujeto, pedido_id: u64) -> Resultado<Pedido> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MIS_PEDIDOS_VER, None) {
            return Err(prohibido(permiso::MIS_PEDIDOS_VER));
        }
        let no_encontrado = || ErrorNucleo::NoEncontrado("pedido".into());
        let cliente = terceros_if::cliente_de_usuario(&mut conexion, actor.usuario_id)
            .await?
            .ok_or_else(no_encontrado)?;
        let fila = repo::pedido_por_id(&mut conexion, pedido_id, false)
            .await?
            .filter(|f| f.cliente_id == cliente.id)
            .ok_or_else(no_encontrado)?;
        ficha(&mut conexion, fila).await
    }
}
