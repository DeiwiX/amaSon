//! Interfaz pública de «Almacén e inventario» para otros módulos (ADR-0004).
//!
//! Compras (entradas), facturación (salidas por albarán) y envíos (devoluciones) no tocan las
//! tablas del almacén: registran aquí sus movimientos, citando el documento que los origina.
//! Estas funciones no comprueban permisos ni apuntan en la auditoría: las llama el caso de uso del
//! otro módulo, que ya ha comprobado los suyos y deja su apunte, dentro de su transacción.

use nucleo::{ErrorNucleo, Resultado};
use sqlx::MySqlConnection;

use crate::dominio::{OrigenMovimiento, TipoMovimiento};
use crate::existencias::{Aplicar, aplicar_movimiento};
use crate::repositorio as repo;

pub use crate::existencias::MovimientoRegistrado;

/// Movimiento que registra otro módulo.
#[derive(Debug, Clone)]
pub struct MovimientoExterno<'a> {
    pub articulo_id: u64,
    pub almacen_id: u64,
    pub ubicacion_id: Option<u64>,
    pub tipo: TipoMovimiento,
    /// Como en [`crate::dominio::variacion`].
    pub cantidad: i64,
    /// Documento que lo origina: compra, albarán o devolución.
    pub origen: OrigenMovimiento,
    pub usuario_id: Option<u64>,
    pub observaciones: Option<&'a str>,
}

/// Registra un movimiento de otro módulo y actualiza existencias y alertas (RF-117).
///
/// Las existencias nunca quedan en negativo: si no hay bastantes, devuelve un conflicto.
pub async fn registrar_movimiento(
    conexion: &mut MySqlConnection,
    m: &MovimientoExterno<'_>,
) -> Resultado<MovimientoRegistrado> {
    if matches!(
        m.origen,
        OrigenMovimiento::Manual | OrigenMovimiento::Inventario
    ) {
        return Err(ErrorNucleo::Interno(
            "un movimiento de otro módulo cita su documento de origen".into(),
        ));
    }
    aplicar_movimiento(
        conexion,
        &Aplicar {
            articulo_id: m.articulo_id,
            almacen_id: m.almacen_id,
            ubicacion_id: m.ubicacion_id,
            tipo: m.tipo,
            cantidad: m.cantidad,
            origen: m.origen,
            usuario_id: m.usuario_id,
            observaciones: m.observaciones,
        },
    )
    .await
}

/// Existencias de un artículo en un almacén.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExistenciaBreve {
    pub almacen_id: u64,
    pub cantidad: u32,
    pub cantidad_reservada: u32,
}

/// Existencias de un artículo en cada almacén donde las ha tenido (RF-114).
pub async fn existencias_de_articulo(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<Vec<ExistenciaBreve>> {
    Ok(repo::existencias_de_articulo(conexion, articulo_id)
        .await?
        .into_iter()
        .map(|e| ExistenciaBreve {
            almacen_id: e.almacen_id,
            cantidad: e.cantidad,
            cantidad_reservada: e.cantidad_reservada,
        })
        .collect())
}

/// Artículos con unidades libres (cantidad menos reservada) en algún almacén de alta, por
/// identificador. Lo usa el filtro de existencias del catálogo (RF-114, QA-20).
pub async fn articulos_con_existencias(conexion: &mut MySqlConnection) -> Resultado<Vec<u64>> {
    repo::articulos_con_existencias(conexion).await
}

/// Identificadores de los almacenes de alta, por identificador. El Marketplace elige entre ellos
/// el de salida de una orden de envío cuando ningún almacén tiene él solo toda la mercancía
/// (**[PROVISIONAL] PI-120**, HU-19).
pub async fn almacenes_de_alta(conexion: &mut MySqlConnection) -> Resultado<Vec<u64>> {
    repo::almacenes_de_alta(conexion).await
}

/// Datos mínimos de un almacén para otros módulos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlmacenBreve {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    /// Dirección postal (en `terceros`).
    pub direccion_id: u64,
    /// `alta` o `baja`.
    pub estado: String,
}

/// Un almacén por su identificador. Lo usa el Marketplace para mandar las devoluciones al
/// centro logístico (RN-08, RF-75).
pub async fn almacen(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
) -> Resultado<Option<AlmacenBreve>> {
    Ok(repo::almacen_por_id(conexion, almacen_id, false)
        .await?
        .map(|f| AlmacenBreve {
            id: f.id,
            codigo: f.codigo,
            nombre: f.nombre,
            direccion_id: f.direccion_id,
            estado: f.estado,
        }))
}

/// Entrada en el almacén de una línea de compra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaDeCompra {
    pub movimiento_id: u64,
    /// Línea de compra que la origina.
    pub linea_compra_id: u64,
    pub articulo_id: u64,
    pub almacen_id: u64,
    pub ubicacion_id: Option<u64>,
    pub cantidad: u32,
    pub momento: chrono::DateTime<chrono::Utc>,
    pub usuario_id: Option<u64>,
    pub observaciones: Option<String>,
}

/// Entradas registradas para estas líneas de compra, de la más antigua a la más reciente. Es el
/// historial de recepciones del módulo `compras` (RNF-08).
pub async fn entradas_de_compra(
    conexion: &mut MySqlConnection,
    lineas_compra: &[u64],
) -> Resultado<Vec<EntradaDeCompra>> {
    Ok(
        repo::movimientos_de_origen(conexion, OrigenMovimiento::Compra(0).tipo(), lineas_compra)
            .await?
            .into_iter()
            .filter_map(|f| {
                Some(EntradaDeCompra {
                    movimiento_id: f.id,
                    linea_compra_id: f.origen_id?,
                    articulo_id: f.articulo_id,
                    almacen_id: f.almacen_id,
                    ubicacion_id: f.ubicacion_id,
                    cantidad: u32::try_from(f.cantidad).unwrap_or(0),
                    momento: f.momento,
                    usuario_id: f.usuario_id,
                    observaciones: f.observaciones,
                })
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------------------------
// Reservas para pedidos (RF-142, RF-143) [PROVISIONAL · PI-120, HU-19]
// ---------------------------------------------------------------------------------------------

/// Unidades de un artículo que hay que reservar para un pedido.
#[derive(Debug, Clone, Copy)]
pub struct ReservaPedido {
    pub articulo_id: u64,
    pub cantidad: u32,
    pub pedido_id: u64,
    /// Almacén del que se prefiere sacarlas (el de salida de la orden); si no basta, se toman
    /// del resto de almacenes de alta, por orden.
    pub almacen_preferido: Option<u64>,
    pub usuario_id: Option<u64>,
}

/// Parte de una reserva: unidades apartadas en un almacén.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reservado {
    pub almacen_id: u64,
    pub cantidad: u32,
}

/// Reparte `cantidad` entre los almacenes con unidades disponibles (cantidad menos reservadas),
/// empezando por el preferido. `None` si no llegan.
pub fn repartir_reserva(
    existencias: &[(u64, u32, u32)],
    cantidad: u32,
    preferido: Option<u64>,
) -> Option<Vec<Reservado>> {
    let mut orden: Vec<&(u64, u32, u32)> = existencias.iter().collect();
    orden.sort_by_key(|(almacen, _, _)| (Some(*almacen) != preferido, *almacen));
    let mut falta = cantidad;
    let mut partes = Vec::new();
    for (almacen, total, reservada) in orden {
        if falta == 0 {
            break;
        }
        let libre = total.saturating_sub(*reservada);
        let toma = libre.min(falta);
        if toma > 0 {
            partes.push(Reservado {
                almacen_id: *almacen,
                cantidad: toma,
            });
            falta -= toma;
        }
    }
    (falta == 0).then_some(partes)
}

/// Aparta las unidades de un artículo para un pedido: suben las reservadas y bajan las
/// disponibles que ve el comprador. Bloquea las existencias del artículo hasta el final de la
/// transacción, así dos compras a la vez no se llevan la misma unidad. Si no llegan, devuelve un
/// conflicto y no reserva nada. No comprueba permisos ni apunta en la auditoría.
pub async fn reservar_para_pedido(
    conexion: &mut MySqlConnection,
    r: &ReservaPedido,
) -> Resultado<Vec<Reservado>> {
    if r.cantidad == 0 {
        return Ok(Vec::new());
    }
    let existencias = repo::existencias_de_alta_bloqueando(conexion, r.articulo_id).await?;
    let partes =
        repartir_reserva(&existencias, r.cantidad, r.almacen_preferido).ok_or_else(|| {
            let libres: u64 = existencias
                .iter()
                .map(|(_, c, res)| u64::from(c.saturating_sub(*res)))
                .sum();
            ErrorNucleo::Conflicto(format!(
                "solo quedan {libres} unidades disponibles de ese artículo"
            ))
        })?;
    for p in &partes {
        repo::sumar_reservada(conexion, r.articulo_id, p.almacen_id, i64::from(p.cantidad)).await?;
        repo::crear_reserva(
            conexion,
            r.articulo_id,
            p.almacen_id,
            r.pedido_id,
            p.cantidad,
            r.usuario_id,
        )
        .await?;
    }
    Ok(partes)
}

/// La mercancía de un pedido sale del almacén: cada reserva abierta se descuenta de las
/// existencias con un movimiento de salida que cita el pedido, y deja de estar reservada.
/// Devuelve cuántas reservas consume (0 si el pedido no tenía ninguna).
pub async fn consumir_reservas_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    usuario_id: Option<u64>,
) -> Resultado<usize> {
    let reservas = repo::reservas_abiertas_de_pedido(conexion, pedido_id).await?;
    for (id, articulo_id, almacen_id, cantidad) in &reservas {
        aplicar_movimiento(
            conexion,
            &Aplicar {
                articulo_id: *articulo_id,
                almacen_id: *almacen_id,
                ubicacion_id: None,
                tipo: TipoMovimiento::Salida,
                cantidad: i64::from(*cantidad),
                origen: OrigenMovimiento::Pedido(pedido_id),
                usuario_id,
                observaciones: Some("Salida de un pedido del Marketplace"),
            },
        )
        .await?;
        repo::sumar_reservada(conexion, *articulo_id, *almacen_id, -i64::from(*cantidad)).await?;
        repo::cerrar_reserva(conexion, *id, "consumida").await?;
    }
    Ok(reservas.len())
}

/// El pedido se cancela antes de salir del almacén: sus unidades vuelven a estar disponibles.
/// Devuelve cuántas reservas libera.
pub async fn liberar_reservas_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
) -> Resultado<usize> {
    let reservas = repo::reservas_abiertas_de_pedido(conexion, pedido_id).await?;
    for (id, articulo_id, almacen_id, cantidad) in &reservas {
        repo::sumar_reservada(conexion, *articulo_id, *almacen_id, -i64::from(*cantidad)).await?;
        repo::cerrar_reserva(conexion, *id, "liberada").await?;
    }
    Ok(reservas.len())
}

// ---------------------------------------------------------------------------------------------
// Salida por albarán y vuelta de la mercancía (RF-31, RF-32, RN-08, RN-10; QA-25, QA-26, QA-27)
// ---------------------------------------------------------------------------------------------

/// Una línea de albarán que saca mercancía del almacén.
#[derive(Debug, Clone, Copy)]
pub struct SalidaDeAlbaran {
    pub pedido_id: u64,
    /// Línea del albarán: la salida la cita.
    pub linea_albaran_id: u64,
    pub articulo_id: u64,
    /// Unidades de esta línea.
    pub cantidad: u32,
    /// Unidades del mismo artículo en albaranes anteriores del pedido.
    pub ya_servido: u32,
    pub usuario_id: Option<u64>,
}

/// La mercancía sale con el primero que llegue: el albarán o el envío (decisión del 18 dic 2026).
///
/// El albarán descuenta solo lo que del pedido aún no ha salido: primero consume sus reservas
/// abiertas y, si no llegan (un pedido sin reserva), saca el resto de las unidades libres de los
/// almacenes de alta. Si el envío ya se llevó la mercancía, no descuenta nada. Los artículos que
/// amaSón no guarda (PI-16) o que tiene el vendedor (**[PROVISIONAL · PI-120]**) no mueven
/// existencias. Cada salida queda como reserva consumida del pedido, para no contarla dos veces.
/// Si no hay unidades bastantes, devuelve un conflicto (RNF-08). Devuelve las unidades que salen.
pub async fn registrar_salida_de_albaran(
    conexion: &mut MySqlConnection,
    s: &SalidaDeAlbaran,
) -> Resultado<u32> {
    let Some(articulo) = ::catalogo::interfaz::articulos(conexion, &[s.articulo_id])
        .await?
        .into_iter()
        .next()
    else {
        return Ok(0);
    };
    if !articulo.gestiona_stock || articulo.origen_stock == ::catalogo::dominio::ORIGEN_VENDEDOR {
        return Ok(0);
    }
    let salido = repo::salido_de_pedido(conexion, s.pedido_id, s.articulo_id).await?;
    let mut falta = (s.ya_servido + s.cantidad)
        .saturating_sub(salido)
        .min(s.cantidad);
    let total = falta;
    let salida = |almacen_id: u64, cantidad: u32| Aplicar {
        articulo_id: s.articulo_id,
        almacen_id,
        ubicacion_id: None,
        tipo: TipoMovimiento::Salida,
        cantidad: i64::from(cantidad),
        origen: OrigenMovimiento::Albaran(s.linea_albaran_id),
        usuario_id: s.usuario_id,
        observaciones: Some("Salida con el albarán del pedido"),
    };
    // 1. Lo reservado para el pedido.
    let abiertas = repo::reservas_de_pedido(conexion, s.pedido_id, "reservada").await?;
    for (id, articulo_id, almacen_id, cantidad) in abiertas {
        if falta == 0 {
            break;
        }
        if articulo_id != s.articulo_id {
            continue;
        }
        let toma = cantidad.min(falta);
        aplicar_movimiento(conexion, &salida(almacen_id, toma)).await?;
        repo::sumar_reservada(conexion, articulo_id, almacen_id, -i64::from(toma)).await?;
        if toma == cantidad {
            repo::cerrar_reserva(conexion, id, "consumida").await?;
        } else {
            repo::reducir_reserva(conexion, id, toma).await?;
            let nueva = repo::crear_reserva(
                conexion,
                articulo_id,
                almacen_id,
                s.pedido_id,
                toma,
                s.usuario_id,
            )
            .await?;
            repo::cerrar_reserva(conexion, nueva, "consumida").await?;
        }
        falta -= toma;
    }
    // 2. El resto, de las unidades libres.
    if falta > 0 {
        let existencias = repo::existencias_de_alta_bloqueando(conexion, s.articulo_id).await?;
        let partes = repartir_reserva(&existencias, falta, None).ok_or_else(|| {
            let libres: u64 = existencias
                .iter()
                .map(|(_, c, r)| u64::from(c.saturating_sub(*r)))
                .sum();
            ErrorNucleo::Conflicto(format!(
                "no hay existencias para servir {}: quedan {libres} unidades libres",
                articulo.codigo
            ))
        })?;
        for p in partes {
            aplicar_movimiento(conexion, &salida(p.almacen_id, p.cantidad)).await?;
            let id = repo::crear_reserva(
                conexion,
                s.articulo_id,
                p.almacen_id,
                s.pedido_id,
                p.cantidad,
                s.usuario_id,
            )
            .await?;
            repo::cerrar_reserva(conexion, id, "consumida").await?;
        }
    }
    Ok(total)
}

/// Mercancía de un pedido que vuelve al almacén.
#[derive(Debug, Clone, Copy)]
pub struct VueltaDePedido<'a> {
    pub pedido_id: u64,
    /// Almacén al que vuelve; sin él, al que salió.
    pub almacen_id: Option<u64>,
    /// `Devolucion` si la devuelve el cliente; `Entrada` si no llegó a entregarse.
    pub tipo: TipoMovimiento,
    /// Documento que la trae: la devolución o el propio pedido.
    pub origen: OrigenMovimiento,
    pub usuario_id: Option<u64>,
    pub observaciones: Option<&'a str>,
}

/// Vuelve a sumar en el almacén todo lo que salió del pedido y aún no ha vuelto (RF-32, RN-08,
/// RN-10). Cada reserva consumida pasa a `devuelta`, así una segunda llamada no suma nada.
/// **[PROVISIONAL]** Vuelve el pedido entero: no hay devoluciones parciales. Devuelve las unidades.
pub async fn reponer_de_pedido(
    conexion: &mut MySqlConnection,
    v: &VueltaDePedido<'_>,
) -> Resultado<u32> {
    let consumidas = repo::reservas_de_pedido(conexion, v.pedido_id, "consumida").await?;
    let mut total = 0;
    for (id, articulo_id, almacen_id, cantidad) in consumidas {
        aplicar_movimiento(
            conexion,
            &Aplicar {
                articulo_id,
                almacen_id: v.almacen_id.unwrap_or(almacen_id),
                ubicacion_id: None,
                tipo: v.tipo,
                cantidad: i64::from(cantidad),
                origen: v.origen,
                usuario_id: v.usuario_id,
                observaciones: v.observaciones,
            },
        )
        .await?;
        repo::marcar_devuelta(conexion, id).await?;
        total += cantidad;
    }
    Ok(total)
}

#[cfg(test)]
mod pruebas_reserva {
    use super::*;

    #[test]
    fn reserva_empieza_por_el_preferido_y_completa_con_los_demas() {
        let ex = [(1, 5, 0), (2, 10, 8), (3, 4, 1)];
        let partes = repartir_reserva(&ex, 6, Some(3)).expect("hay bastantes");
        assert_eq!(
            partes,
            vec![
                Reservado {
                    almacen_id: 3,
                    cantidad: 3
                },
                Reservado {
                    almacen_id: 1,
                    cantidad: 3
                },
            ]
        );
    }

    #[test]
    fn reserva_no_cuenta_lo_ya_reservado() {
        let ex = [(1, 5, 4), (2, 3, 3)];
        assert!(repartir_reserva(&ex, 2, None).is_none());
        assert_eq!(
            repartir_reserva(&ex, 1, None).expect("queda una"),
            vec![Reservado {
                almacen_id: 1,
                cantidad: 1
            }]
        );
    }
}
