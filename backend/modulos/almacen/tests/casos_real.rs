//! Repositorio e interfaz de almacén contra AMASON_BD_URL_PRUEBAS. Datos ficticios (RF-06).
//! QA-25 (T-ALM-C01, corregido): el albarán registra la salida si el envío no la ha hecho.
//! QA-26 (T-ALM-C02, corregido): recibir una devolución en el centro repone el inventario.
//! QA-27 (T-ALM-C03, corregido): cerrar la ruta repone lo que no se entregó.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, resume_unwind};

use almacen::almacenes::{CambiosAlmacen, CambiosUbicacion, NuevaUbicacion, NuevoAlmacen};
use almacen::dominio::{TipoMovimiento, TipoUbicacion};
use almacen::existencias::{
    FiltroListadoExistencias, FiltroListadoMovimientos, Movimiento, MovimientoRegistrado,
    NuevoMovimiento,
};
use almacen::interfaz::{self, ReservaPedido};
use almacen::repositorio::{self, FiltroMovimientos};
use almacen::servicio::ServicioAlmacen;
use catalogo::articulos::NuevoArticulo;
use catalogo::proveedores::NuevoProveedorDeArticulo;
use catalogo::servicio::ServicioCatalogo;
use chrono::{Days, NaiveDate, Utc};
use compras::pedidos_compra::{LineaNueva, NuevoPedidoCompra};
use compras::recepciones::{LineaRecibida, NuevaRecepcion};
use compras::servicio::ServicioCompras;
use envios::interfaz::{self as envios_if, DireccionDestino, Estado, NuevaDevolucion, NuevaOrden};
use facturacion::albaranes::NuevoAlbaran;
use facturacion::servicio::ServicioFacturacion;
use flota::asignaciones::NuevaAsignacion;
use flota::servicio::ServicioFlota;
use flota::vehiculos::NuevoVehiculo;
use futures_util::FutureExt;
use ident::permisos::{ROL_SUPERADMIN, RolAsignado, Sujeto};
use ident::repositorio::{AltaUsuario, TipoUsuario};
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use nucleo::{ErrorNucleo, Resultado, bd};
use pedidos::dominio::Canal;
use pedidos::gestion::{LineaNueva as LineaVenta, NuevoPedido};
use pedidos::servicio::ServicioPedidos;
use rrhh::empleados::NuevoEmpleado;
use rrhh::servicio::ServicioRrhh;
use sqlx::{MySqlConnection, MySqlPool};
use terceros::clientes::{DatosDireccion, NuevoCliente};
use terceros::dominio::TipoCliente;
use terceros::proveedores::NuevoProveedor;
use terceros::servicio::ServicioTerceros;
use tokio::sync::Mutex;

const PREFIJO: &str = "prueba-almacen-repo-";
const CODIGO: &str = "prueba-almacen-r-";
const LOGIN: &str = "prueba-almacen-repo-actor@amason.example";
const MATRICULA: &str = "QAALM7391";
static TURNO: Mutex<()> = Mutex::const_new(());

async fn probar(caso: impl AsyncFnOnce(&MySqlPool, &Sujeto)) {
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    };
    let _turno = TURNO.lock().await;
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 2,
        segundos_espera: 5,
    })
    .expect("pool");
    let mut registro = RegistroModulos::new();
    registro.registrar(ident::ModuloIdent).expect("ident");
    registro.registrar(docs::ModuloDocs).expect("docs");
    registro
        .registrar(terceros::ModuloTerceros)
        .expect("terceros");
    registro
        .registrar(catalogo::ModuloCatalogo)
        .expect("catálogo");
    registro.registrar(almacen::ModuloAlmacen).expect("almacén");
    registro.registrar(puntos::ModuloPuntos).expect("puntos");
    registro.registrar(notif::ModuloNotif).expect("notif");
    registro.registrar(pedidos::ModuloPedidos).expect("pedidos");
    registro.registrar(compras::ModuloCompras).expect("compras");
    registro.registrar(envios::ModuloEnvios).expect("envíos");
    registro
        .registrar(facturacion::ModuloFacturacion)
        .expect("facturación");
    registro.registrar(rrhh::ModuloRrhh).expect("RR. HH.");
    registro.registrar(flota::ModuloFlota).expect("flota");
    registro.registrar(reparto::ModuloReparto).expect("reparto");
    let modulos = [
        "ident",
        "docs",
        "terceros",
        "catalogo",
        "almacen",
        "puntos",
        "notif",
        "pedidos",
        "compras",
        "envios",
        "facturacion",
        "rrhh",
        "flota",
        "reparto",
    ]
    .map(str::to_owned);
    let activos = registro.resolver(&modulos).expect("módulos activos");
    bd::migrar(&pool, &activos).await.expect("migraciones");
    limpiar(&pool).await;

    let mut conexion = pool.acquire().await.expect("conexión");
    let usuario_id = ident::repositorio::crear_usuario(
        &mut conexion,
        &AltaUsuario {
            login: LOGIN,
            tipo: TipoUsuario::Interno,
            nombre_visible: "Actor ficticio de almacén",
            clave_hash: "sin-acceso",
            creado_por: None,
        },
    )
    .await
    .expect("usuario para las claves foráneas");
    drop(conexion);
    let actor = Sujeto {
        usuario_id,
        activo: true,
        roles: vec![RolAsignado::new(ROL_SUPERADMIN, None)],
    };
    let resultado = AssertUnwindSafe(caso(&pool, &actor)).catch_unwind().await;
    limpiar(&pool).await;
    if let Err(error) = resultado {
        resume_unwind(error);
    }
}

async fn limpiar(pool: &MySqlPool) {
    let codigos = format!("{CODIGO}%");
    let nombres = format!("{PREFIJO}%");
    let correos = format!("{PREFIJO}%@externo.example");
    for (sql, patron) in [
        (
            "DELETE x FROM compras_pedido x JOIN ident_usuario u ON u.id = x.creado_por \
             WHERE u.login = ?",
            LOGIN,
        ),
        (
            "DELETE ev FROM envios_evento ev JOIN envios_paquete k ON k.id = ev.paquete_id JOIN envios_envio e ON e.id = k.envio_id \
             JOIN pedidos_pedido p ON p.id = e.pedido_id JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE k FROM envios_paquete k JOIN envios_envio e ON e.id = k.envio_id \
             JOIN pedidos_pedido p ON p.id = e.pedido_id JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE x FROM envios_cancelacion x \
             JOIN pedidos_pedido p ON p.id = x.pedido_id JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE e FROM envios_envio e \
             JOIN pedidos_pedido p ON p.id = e.pedido_id JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE x FROM envios_orden_evento x JOIN envios_orden o ON o.id = x.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE x FROM envios_aviso x JOIN envios_orden o ON o.id = x.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE x FROM envios_entrega_punto x JOIN envios_orden o ON o.id = x.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE x FROM envios_orden_recogida x JOIN envios_orden o ON o.id = x.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE o FROM envios_orden o \
             JOIN pedidos_pedido p ON p.id = o.pedido_id JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE x FROM facturacion_albaran x JOIN pedidos_pedido p ON p.id = x.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            correos.as_str(),
        ),
        (
            "DELETE p FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id \
             WHERE c.email LIKE ?",
            &correos,
        ),
        (
            "DELETE a FROM flota_asignacion a JOIN flota_vehiculo v ON v.id = a.vehiculo_id \
             WHERE v.matricula = ?",
            MATRICULA,
        ),
        ("DELETE FROM flota_vehiculo WHERE matricula = ?", MATRICULA),
        (
            "DELETE FROM rrhh_empleado WHERE email_corporativo = ?",
            LOGIN,
        ),
        (
            "DELETE n FROM notif_notificacion n JOIN ident_usuario u ON u.id = n.usuario_id \
             WHERE u.login = ?",
            LOGIN,
        ),
        (
            "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
             WHERE u.login = ?",
            LOGIN,
        ),
        (
            "DELETE x FROM almacen_alerta_stock x JOIN catalogo_articulo a ON a.id = x.articulo_id \
             WHERE a.nombre LIKE ?",
            &nombres,
        ),
        (
            "DELETE x FROM almacen_reserva x JOIN catalogo_articulo a ON a.id = x.articulo_id \
             WHERE a.nombre LIKE ?",
            &nombres,
        ),
        (
            "DELETE x FROM almacen_movimiento x JOIN catalogo_articulo a ON a.id = x.articulo_id \
             WHERE a.nombre LIKE ?",
            &nombres,
        ),
        (
            "DELETE x FROM almacen_existencia x JOIN catalogo_articulo a ON a.id = x.articulo_id \
             WHERE a.nombre LIKE ?",
            &nombres,
        ),
        ("DELETE FROM almacen_almacen WHERE codigo LIKE ?", &codigos),
        (
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            &nombres,
        ),
        ("DELETE FROM terceros_cliente WHERE email LIKE ?", &correos),
        (
            "DELETE FROM terceros_proveedor WHERE email LIKE ?",
            &correos,
        ),
        (
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            &nombres,
        ),
        ("DELETE FROM ident_usuario WHERE login = ?", LOGIN),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(pool)
            .await
            .expect("limpieza de datos de almacén");
    }
}

fn direccion() -> DatosDireccion<'static> {
    DatosDireccion {
        linea1: "prueba-almacen-repo-calle",
        linea2: None,
        codigo_postal: "29001",
        localidad: "Málaga",
        provincia: "Málaga",
        pais: None,
    }
}

async fn almacen(s: &ServicioAlmacen, actor: &Sujeto, sufijo: &str) -> u64 {
    s.crear_almacen(
        actor,
        &NuevoAlmacen {
            codigo: &format!("{CODIGO}{sufijo}"),
            nombre: "Nave ficticia",
            direccion: direccion(),
        },
    )
    .await
    .expect("alta del almacén")
}

async fn articulo(pool: &MySqlPool, actor: &Sujeto, sufijo: &str) -> u64 {
    ServicioCatalogo::new(pool.clone())
        .crear_articulo(
            actor,
            &NuevoArticulo {
                codigo: None,
                ean: None,
                nombre: &format!("{PREFIJO}{sufijo}"),
                descripcion: None,
                fabricante: None,
                precio_venta_cent: 1250,
                moneda: "EUR",
                impuesto: "IVA21",
                peso_g: None,
                largo_mm: None,
                ancho_mm: None,
                alto_mm: None,
                gestiona_stock: Some(true),
                stock_minimo: Some(0),
                origen_stock: None,
            },
        )
        .await
        .expect("artículo ficticio")
        .0
}

fn movimiento(
    articulo_id: u64,
    almacen_id: u64,
    tipo: TipoMovimiento,
    cantidad: i64,
) -> NuevoMovimiento<'static> {
    NuevoMovimiento {
        articulo_id,
        almacen_id,
        ubicacion_id: None,
        tipo,
        cantidad,
        observaciones: None,
    }
}

async fn mover(
    s: &ServicioAlmacen,
    actor: &Sujeto,
    datos: NuevoMovimiento<'_>,
) -> Resultado<MovimientoRegistrado> {
    s.registrar_movimiento(actor, &datos).await
}

async fn movimientos(
    s: &ServicioAlmacen,
    actor: &Sujeto,
    articulo_id: u64,
    almacen_id: u64,
) -> Vec<Movimiento> {
    s.listar_movimientos(
        actor,
        &FiltroListadoMovimientos {
            articulo_id: Some(articulo_id),
            almacen_id: Some(almacen_id),
            ..Default::default()
        },
    )
    .await
    .expect("historial de la pareja artículo y almacén")
    .datos
}

// T-ALM-B01
#[tokio::test]
async fn rf30_ciclo_del_almacen_y_sus_ubicaciones() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let id = almacen(&s, actor, "a").await;
        let inicial = s.consultar_almacen(actor, id).await.expect("alta");
        assert_eq!(inicial.resumen.codigo, "PRUEBA-ALMACEN-R-A");
        assert_eq!(inicial.resumen.estado, "alta");
        let hueco = s
            .crear_ubicacion(
                actor,
                id,
                &NuevaUbicacion {
                    codigo: "a-01",
                    tipo: TipoUbicacion::Articulos,
                    capacidad: Some(20),
                },
            )
            .await
            .expect("ubicación");
        let ficha = s.consultar_almacen(actor, id).await.expect("con ubicación");
        assert_eq!(ficha.ubicaciones[0].codigo, "A-01");
        assert_eq!(ficha.ubicaciones[0].capacidad, Some(20));
        s.modificar_ubicacion(
            actor,
            id,
            hueco,
            &CambiosUbicacion {
                tipo: Some(TipoUbicacion::Muelle),
                capacidad: Some(None),
            },
        )
        .await
        .expect("cambio de ubicación");
        s.modificar_almacen(
            actor,
            id,
            &CambiosAlmacen {
                nombre: Some("Nave ficticia renombrada"),
                direccion: None,
            },
        )
        .await
        .expect("cambio de nombre");
        s.dar_de_baja_almacen(actor, id, Some("Fin de temporada"))
            .await
            .expect("baja sin existencias");
        let baja = s.consultar_almacen(actor, id).await.expect("baja lógica");
        assert_eq!(baja.resumen.estado, "baja");
        assert_eq!(baja.motivo_baja.as_deref(), Some("Fin de temporada"),);
        s.reactivar_almacen(actor, id).await.expect("reactivación");
        let alta = s.consultar_almacen(actor, id).await.expect("reactivado");
        assert_eq!(alta.resumen.estado, "alta");
        assert_eq!(alta.resumen.nombre, "Nave ficticia renombrada");
        assert_eq!(alta.ubicaciones[0].id, hueco);
        assert_eq!(alta.ubicaciones[0].tipo, "muelle");
        assert_eq!(alta.ubicaciones[0].capacidad, None);
        s.eliminar_ubicacion(actor, id, hueco)
            .await
            .expect("ubicación sin movimientos");
        let ficha_final = s.consultar_almacen(actor, id).await.expect("ficha final");
        assert!(ficha_final.ubicaciones.is_empty());
    })
    .await;
}

// T-ALM-B02
#[tokio::test]
async fn rf31_las_existencias_suman_el_historial_por_articulo_y_almacen() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let a = almacen(&s, actor, "a").await;
        let b = almacen(&s, actor, "b").await;
        let pieza = articulo(pool, actor, "pieza").await;
        let caja = articulo(pool, actor, "caja").await;
        for (art, alm, tipo, cantidad) in [
            (pieza, a, TipoMovimiento::Entrada, 9),
            (pieza, a, TipoMovimiento::Salida, 4),
            (pieza, a, TipoMovimiento::Devolucion, 2),
            (pieza, b, TipoMovimiento::Entrada, 3),
            (caja, a, TipoMovimiento::Entrada, 6),
        ] {
            mover(&s, actor, movimiento(art, alm, tipo, cantidad))
                .await
                .expect("movimiento");
        }
        for (art, alm, cantidad) in [(pieza, a, 7), (pieza, b, 3), (caja, a, 6)] {
            let filtro = FiltroListadoExistencias {
                articulo_id: Some(art),
                almacen_id: Some(alm),
                ..Default::default()
            };
            let pagina = s.listar_existencias(actor, &filtro).await.expect("stock");
            assert_eq!(pagina.total, 1);
            let stock = &pagina.datos[0];
            assert_eq!((stock.articulo_id, stock.almacen_id), (art, alm),);
            assert_eq!(stock.cantidad, cantidad);
            let historial = movimientos(&s, actor, art, alm).await;
            let suma: i32 = historial.iter().map(|m| m.cantidad).sum();
            assert_eq!(i64::from(stock.cantidad), i64::from(suma));
        }
    })
    .await;
}

// T-ALM-B03
#[tokio::test]
async fn rnf08_una_correccion_anade_un_movimiento_y_conserva_el_original() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let alm = almacen(&s, actor, "a").await;
        let art = articulo(pool, actor, "pieza").await;
        mover(&s, actor, movimiento(art, alm, TipoMovimiento::Entrada, 8))
            .await
            .expect("entrada original");
        let antes = movimientos(&s, actor, art, alm).await;
        assert_eq!(antes.len(), 1);
        let ajuste = mover(&s, actor, movimiento(art, alm, TipoMovimiento::Ajuste, -3))
            .await
            .expect("corrección");
        let despues = movimientos(&s, actor, art, alm).await;
        assert_eq!(despues.len(), 2);
        assert!(despues.contains(&antes[0]));
        let nuevo = despues
            .iter()
            .find(|m| Some(m.id) == ajuste.id)
            .expect("nuevo apunte");
        assert_ne!(nuevo.id, antes[0].id);
        assert_eq!((nuevo.tipo.as_str(), nuevo.cantidad), ("ajuste", -3),);
        assert_eq!(ajuste.existencias, 5);
    })
    .await;
}

// T-ALM-B04
#[tokio::test]
async fn rf31_solo_una_salida_concurrente_se_lleva_la_ultima_unidad() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let alm = almacen(&s, actor, "a").await;
        let art = articulo(pool, actor, "pieza").await;
        mover(&s, actor, movimiento(art, alm, TipoMovimiento::Entrada, 1))
            .await
            .expect("última unidad");
        let salida = movimiento(art, alm, TipoMovimiento::Salida, 1);
        let (primera, segunda) = tokio::join!(
            s.registrar_movimiento(actor, &salida),
            s.registrar_movimiento(actor, &salida),
        );
        let correcta = match (primera, segunda) {
            (Ok(m), Err(ErrorNucleo::Conflicto(_))) | (Err(ErrorNucleo::Conflicto(_)), Ok(m)) => m,
            resultados => panic!("se esperaba una salida y un conflicto: {resultados:?}"),
        };
        assert_eq!(correcta.existencias, 0);
        let filtro = FiltroListadoExistencias {
            articulo_id: Some(art),
            almacen_id: Some(alm),
            ..Default::default()
        };
        let stock = s
            .listar_existencias(actor, &filtro)
            .await
            .expect("stock final");
        assert_eq!(stock.total, 1);
        assert_eq!(stock.datos[0].cantidad, 0);
        let historial = movimientos(&s, actor, art, alm).await;
        assert_eq!(historial.len(), 2);
        assert_eq!(historial.iter().filter(|m| m.tipo == "salida").count(), 1,);
    })
    .await;
}

// T-ALM-C01
// [PROVISIONAL · D-01] La recepción usa el permiso de modificar compras.
#[tokio::test]
async fn rf31_compras_registra_la_entrada_con_su_linea_y_albaran() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let alm = almacen(&s, actor, "a").await;
        let art = articulo(pool, actor, "pieza").await;
        let (proveedor_id, _) = ServicioTerceros::new(pool.clone())
            .crear_proveedor(
                actor,
                &NuevoProveedor {
                    razon_social: "Proveedor ficticio de almacén",
                    documento_fiscal: "73651001X",
                    email: "prueba-almacen-repo-proveedor@externo.example",
                    telefono: "910123456",
                    direccion: direccion(),
                    condiciones: None,
                },
            )
            .await
            .expect("proveedor");
        ServicioCatalogo::new(pool.clone())
            .anadir_proveedor_de_articulo(
                actor,
                art,
                &NuevoProveedorDeArticulo {
                    proveedor_id,
                    referencia_proveedor: None,
                    precio_compra_cent: 200,
                    moneda: "EUR",
                    plazo_entrega_dias: None,
                    preferente: None,
                },
            )
            .await
            .expect("vincular el proveedor");
        let compras = ServicioCompras::new(pool.clone());
        let (ped, codigo) = compras
            .crear_pedido(
                actor,
                &NuevoPedidoCompra {
                    proveedor_id,
                    almacen_destino_id: alm,
                    pedido_venta_id: None,
                    lineas: &[LineaNueva {
                        articulo_id: art,
                        cantidad: 2,
                        precio_unitario: None,
                    }],
                },
            )
            .await
            .expect("pedido de compra");
        compras.enviar_pedido(actor, ped).await.expect("envío");
        let recepcion = compras
            .registrar_recepcion(
                actor,
                ped,
                &NuevaRecepcion {
                    albaran_proveedor: "prueba-almacen-repo-ab",
                    lineas: &[LineaRecibida {
                        linea: 1,
                        cantidad: 2,
                        ubicacion_id: None,
                    }],
                },
            )
            .await
            .expect("recepción de las piezas");

        let historial = movimientos(&s, actor, art, alm).await;
        assert_eq!(historial.len(), 1);
        let entrada = &historial[0];
        assert_eq!(recepcion.movimientos, [entrada.id]);
        assert_eq!((entrada.tipo.as_str(), entrada.cantidad), ("entrada", 2),);
        assert_eq!(entrada.origen_tipo, "compra");
        assert!(entrada.origen_id.is_some());
        assert_eq!(entrada.usuario_id, Some(actor.usuario_id));
        let referencia = entrada.observaciones.as_deref().expect("albarán y pedido");
        assert!(referencia.contains("prueba-almacen-repo-ab"));
        assert!(referencia.contains(&codigo));
        let ficha = compras.consultar_pedido(actor, ped).await.expect("compra");
        assert_eq!(ficha.recepciones.len(), 1);
        assert_eq!(ficha.recepciones[0].linea, 1);
        assert_eq!(ficha.recepciones[0].movimiento_id, entrada.id);
    })
    .await;
}

async fn pedido(pool: &MySqlPool, actor: &Sujeto, art: u64) -> (u64, String) {
    let (cliente_id, _) = ServicioTerceros::new(pool.clone())
        .crear_cliente(
            actor,
            &NuevoCliente {
                tipo: TipoCliente::Particular,
                nombre: "Cliente ficticio",
                apellidos: Some("De almacén"),
                documento_fiscal: "73651002B",
                email: "prueba-almacen-repo-cliente@externo.example",
                telefono: "910123456",
                direccion: direccion(),
                es_comercial: Some(true),
                es_logistico: None,
            },
        )
        .await
        .expect("cliente");
    ServicioPedidos::new(pool.clone(), nucleo::eventos::BusEventos::new(8), false)
        .crear_pedido(
            actor,
            &NuevoPedido {
                cliente_id,
                canal: Canal::Telefono,
                direccion_entrega_id: None,
                observaciones: None,
                lineas: &[LineaVenta {
                    articulo_id: art,
                    cantidad: 2,
                    descuento_pct: None,
                }],
            },
        )
        .await
        .expect("pedido comercial")
}

// T-ALM-C01
#[tokio::test]
async fn rf31_facturacion_registra_la_salida_con_su_albaran() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let alm = almacen(&s, actor, "a").await;
        let art = articulo(pool, actor, "pieza").await;
        let (pedido_id, _) = pedido(pool, actor, art).await;
        mover(&s, actor, movimiento(art, alm, TipoMovimiento::Entrada, 2))
            .await
            .expect("piezas en el almacén");
        let facturacion = ServicioFacturacion::new(pool.clone());
        let (id, codigo) = facturacion
            .crear_albaran(
                actor,
                &NuevoAlbaran {
                    pedido_id,
                    fecha: None,
                    lineas: &[],
                },
            )
            .await
            .expect("albarán");
        let ficha = facturacion
            .consultar_albaran(actor, id)
            .await
            .expect("albarán");
        assert_eq!(ficha.lineas[0].articulo_id, art);
        assert_eq!(ficha.lineas[0].cantidad, 2);

        let historial = movimientos(&s, actor, art, alm).await;
        let salida = historial
            .iter()
            .find(|m| m.tipo == "salida")
            .expect("salida del albarán");
        assert_eq!(salida.cantidad, -2);
        assert_eq!(salida.origen_tipo, "albaran");
        assert!(
            salida.origen_id.is_some(),
            "falta la línea del albarán {codigo}"
        );
        assert_eq!(salida.usuario_id, Some(actor.usuario_id));
    })
    .await;
}

fn destino() -> DireccionDestino<'static> {
    DireccionDestino {
        destinatario: "Destinatario ficticio de almacén",
        linea1: "prueba-almacen-repo-destino",
        linea2: None,
        codigo_postal: "29001",
        localidad: "Málaga",
        provincia: "Málaga",
        pais: "ES",
    }
}

async fn preparar_envio(
    tx: &mut MySqlConnection,
    usuario: u64,
    pedido: (u64, &str),
    articulo_id: u64,
    almacen_id: u64,
    plazo_entrega: NaiveDate,
) -> u64 {
    interfaz::reservar_para_pedido(
        tx,
        &ReservaPedido {
            articulo_id,
            cantidad: 2,
            pedido_id: pedido.0,
            almacen_preferido: Some(almacen_id),
            usuario_id: Some(usuario),
        },
    )
    .await
    .expect("reserva");
    let orden = envios_if::crear_orden(
        tx,
        &NuevaOrden {
            pedido_id: pedido.0,
            pedido_codigo: pedido.1,
            cliente_usuario_id: None,
            origen: envios_if::Origen::AlmacenPropio,
            almacen_id: Some(almacen_id),
            unidades: 2,
            destino: destino(),
            direccion_destino_id: None,
            punto_recogida: None,
            plazo_entrega,
            peso_g: Some(500),
            recogidas: &[],
        },
        usuario,
    )
    .await
    .expect("orden de entrega");
    avanzar(tx, usuario, orden.id, Estado::EnPreparacion).await;
    envios_if::marcar_preparada(tx, orden.id)
        .await
        .expect("paquete preparado");
    orden.id
}

async fn avanzar(tx: &mut MySqlConnection, usuario: u64, orden: u64, estado: Estado) {
    envios_if::avanzar(
        tx,
        orden,
        estado,
        envios_if::OrigenCambio::Sistema,
        Some(usuario),
        None,
    )
    .await
    .expect("avance de la orden");
}

async fn stock(tx: &mut MySqlConnection, art: u64, alm: u64) -> (u32, u32) {
    let filas = interfaz::existencias_de_articulo(tx, art)
        .await
        .expect("existencias");
    let fila = filas
        .iter()
        .find(|e| e.almacen_id == alm)
        .expect("stock del almacén");
    (fila.cantidad, fila.cantidad_reservada)
}

async fn existencias_iniciales(s: &ServicioAlmacen, actor: &Sujeto, art: u64, alm: u64) {
    mover(s, actor, movimiento(art, alm, TipoMovimiento::Entrada, 2))
        .await
        .expect("piezas en el almacén");
}

// T-ALM-C01
// [PROVISIONAL · PI-120] Envíos descuenta las reservas al pasar a en tránsito.
#[tokio::test]
async fn rf31_envios_registra_la_salida_de_la_reserva_con_su_pedido() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let alm = almacen(&s, actor, "a").await;
        let art = articulo(pool, actor, "pieza").await;
        let (ped, codigo) = pedido(pool, actor, art).await;
        existencias_iniciales(&s, actor, art, alm).await;
        let mut tx = pool.begin().await.expect("transacción del envío");
        let usuario = actor.usuario_id;
        let plazo = Utc::now().date_naive() + Days::new(1);
        let orden = preparar_envio(&mut tx, usuario, (ped, &codigo), art, alm, plazo).await;
        assert_eq!(stock(&mut tx, art, alm).await, (2, 2));
        avanzar(&mut tx, usuario, orden, Estado::EnTransito).await;
        assert_eq!(stock(&mut tx, art, alm).await, (0, 0));
        let historial = repositorio::movimientos_de_origen(&mut tx, "pedido", &[ped])
            .await
            .expect("movimientos del pedido");
        assert_eq!(historial.len(), 1);
        let salida = &historial[0];
        assert_eq!((salida.tipo.as_str(), salida.cantidad), ("salida", -2),);
        assert_eq!((salida.articulo_id, salida.almacen_id), (art, alm),);
        assert_eq!(salida.origen_id, Some(ped));
        assert_eq!(salida.usuario_id, Some(usuario));
        tx.rollback().await.expect("retirar el envío ficticio");
    })
    .await;
}

async fn albaran(pool: &MySqlPool, actor: &Sujeto, pedido_id: u64) {
    ServicioFacturacion::new(pool.clone())
        .crear_albaran(
            actor,
            &NuevoAlbaran {
                pedido_id,
                fecha: None,
                lineas: &[],
            },
        )
        .await
        .expect("albarán");
}

async fn total_salido(s: &ServicioAlmacen, actor: &Sujeto, art: u64, alm: u64) -> i64 {
    movimientos(s, actor, art, alm)
        .await
        .iter()
        .filter(|m| m.tipo == "salida")
        .map(|m| i64::from(m.cantidad))
        .sum()
}

// T-ALM-C01 · QA-25: la mercancía sale con el que llegue antes (albarán o
// envío en tránsito) y nunca se descuenta dos veces.
#[tokio::test]
async fn qa25_albaran_y_despues_envio_descuentan_una_sola_vez() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let alm = almacen(&s, actor, "a").await;
        let art = articulo(pool, actor, "pieza").await;
        let (ped, codigo) = pedido(pool, actor, art).await;
        existencias_iniciales(&s, actor, art, alm).await;
        let usuario = actor.usuario_id;
        let plazo = Utc::now().date_naive() + Days::new(1);
        let mut tx = pool.begin().await.expect("transacción del envío");
        let orden = preparar_envio(&mut tx, usuario, (ped, &codigo), art, alm, plazo).await;
        tx.commit().await.expect("envío preparado");

        albaran(pool, actor, ped).await;
        let mut tx = pool.begin().await.expect("transacción");
        assert_eq!(stock(&mut tx, art, alm).await, (0, 0));
        avanzar(&mut tx, usuario, orden, Estado::EnTransito).await;
        assert_eq!(stock(&mut tx, art, alm).await, (0, 0));
        tx.commit().await.expect("en tránsito");
        assert_eq!(total_salido(&s, actor, art, alm).await, -2);
    })
    .await;
}

// T-ALM-C01 · QA-25
#[tokio::test]
async fn qa25_envio_y_despues_albaran_descuentan_una_sola_vez() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let alm = almacen(&s, actor, "a").await;
        let art = articulo(pool, actor, "pieza").await;
        let (ped, codigo) = pedido(pool, actor, art).await;
        existencias_iniciales(&s, actor, art, alm).await;
        let usuario = actor.usuario_id;
        let plazo = Utc::now().date_naive() + Days::new(1);
        let mut tx = pool.begin().await.expect("transacción del envío");
        let orden = preparar_envio(&mut tx, usuario, (ped, &codigo), art, alm, plazo).await;
        avanzar(&mut tx, usuario, orden, Estado::EnTransito).await;
        tx.commit().await.expect("en tránsito");

        albaran(pool, actor, ped).await;
        let mut tx = pool.begin().await.expect("transacción");
        assert_eq!(stock(&mut tx, art, alm).await, (0, 0));
        tx.rollback().await.expect("solo lectura");
        assert_eq!(total_salido(&s, actor, art, alm).await, -2);
    })
    .await;
}

// T-ALM-C02
// [PROVISIONAL · PI-112] La orden de vuelta tiene su pago simulado.
#[tokio::test]
async fn rf32_recibir_la_devolucion_suma_existencias_con_su_orden() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        let alm = almacen(&s, actor, "a").await;
        let art = articulo(pool, actor, "pieza").await;
        let (ped, codigo) = pedido(pool, actor, art).await;
        existencias_iniciales(&s, actor, art, alm).await;
        let mut tx = pool.begin().await.expect("transacción de la devolución");
        let usuario = actor.usuario_id;
        let plazo = Utc::now().date_naive() + Days::new(1);
        let orden = preparar_envio(&mut tx, usuario, (ped, &codigo), art, alm, plazo).await;
        for estado in [Estado::EnTransito, Estado::EnReparto, Estado::Entregada] {
            avanzar(&mut tx, usuario, orden, estado).await;
        }
        let vuelta = envios_if::crear_devolucion(
            &mut tx,
            &NuevaDevolucion {
                pedido_id: ped,
                motivo: Some("Devolución ficticia"),
                almacen_id: alm,
                destino: destino(),
                plazo_entrega: plazo,
            },
            usuario,
        )
        .await
        .expect("orden de devolución");
        for estado in [
            Estado::RecogidaPendiente,
            Estado::Recogida,
            Estado::EnTransito,
        ] {
            avanzar(&mut tx, usuario, vuelta.id, estado).await;
        }
        assert_eq!(stock(&mut tx, art, alm).await, (0, 0));
        envios_if::registrar_entrada_centro(&mut tx, vuelta.id, Some(alm), Some(usuario))
            .await
            .expect("recepción en el centro logístico");
        let orden = envios_if::destino_de_orden(&mut tx, vuelta.id)
            .await
            .expect("consulta del envío")
            .expect("orden de vuelta");
        assert_eq!(orden.estado, Estado::EnCentro);
        assert_eq!(stock(&mut tx, art, alm).await, (2, 0));
        let historial = repositorio::movimientos_de_origen(&mut tx, "devolucion", &[vuelta.id])
            .await
            .expect("movimientos de la devolución");
        assert_eq!(historial.len(), 1);
        let entrada = &historial[0];
        assert_eq!((entrada.tipo.as_str(), entrada.cantidad), ("devolucion", 2),);
        assert_eq!((entrada.articulo_id, entrada.almacen_id), (art, alm),);
        assert_eq!(entrada.origen_id, Some(vuelta.id));
        tx.rollback().await.expect("retirar la devolución ficticia");
    })
    .await;
}

async fn preparar_furgoneta(pool: &MySqlPool, actor: &Sujeto) {
    let (empleado_id, _) = ServicioRrhh::new(pool.clone())
        .crear_empleado(
            actor,
            &NuevoEmpleado {
                nombre: "Repartidor",
                apellidos: "Ficticio de almacén",
                documento_identidad: "73651003N",
                email_corporativo: LOGIN,
                telefono: "600123451",
                direccion: direccion(),
                departamento: "LOG",
                sector: None,
                puesto: None,
                es_repartidor: true,
                permiso_conducir: Some("B"),
                usuario_id: None,
            },
        )
        .await
        .expect("repartidor de prueba");
    let flota = ServicioFlota::new(pool.clone());
    let vehiculo_id = flota
        .crear_vehiculo(
            actor,
            &NuevoVehiculo {
                matricula: MATRICULA,
                ..Default::default()
            },
        )
        .await
        .expect("furgoneta de prueba");
    flota
        .asignar_vehiculo(
            actor,
            &NuevaAsignacion {
                vehiculo_id,
                empleado_id,
                desde: None,
                hasta: None,
            },
        )
        .await
        .expect("asignación de furgoneta");
}

// T-ALM-C03
#[tokio::test]
async fn rn10_cerrar_la_ruta_repone_lo_no_entregado_con_su_pedido() {
    probar(async |pool, actor| {
        let s = ServicioAlmacen::new(pool.clone());
        almacen(&s, actor, "a").await;
        let art = articulo(pool, actor, "pieza").await;
        let (ped, codigo) = pedido(pool, actor, art).await;
        preparar_furgoneta(pool, actor).await;
        let mut conexion = pool.acquire().await.expect("conexión");
        let (alm, _) = reparto::interfaz::centro_logistico(&mut conexion)
            .await
            .expect("centro elegido por reparto");
        drop(conexion);
        existencias_iniciales(&s, actor, art, alm).await;

        let mut tx = pool.begin().await.expect("transacción de la ruta");
        let dia = Utc::now().date_naive() + Days::new(12);
        let usuario = actor.usuario_id;
        let orden = preparar_envio(&mut tx, usuario, (ped, &codigo), art, alm, dia).await;
        let ordenes = BTreeSet::from([orden]);
        let plan = reparto::interfaz::planificar_solo(&mut tx, dia, &ordenes)
            .await
            .expect("planificación de la entrega");
        assert_eq!(plan.rutas.len(), 1);
        let ruta = plan.rutas[0];
        reparto::interfaz::iniciar_ruta(&mut tx, ruta)
            .await
            .expect("inicio de ruta");
        let antes = envios_if::destino_de_orden(&mut tx, orden)
            .await
            .expect("consulta del envío")
            .expect("orden de entrega");
        assert_eq!(antes.estado, Estado::EnReparto);
        envios_if::avanzar(
            &mut tx,
            orden,
            Estado::Cancelada,
            envios_if::OrigenCambio::Panel,
            Some(usuario),
            Some("Cancelación ficticia durante el reparto"),
        )
        .await
        .expect("cancelación durante reparto");
        assert_eq!(stock(&mut tx, art, alm).await, (0, 0));
        reparto::interfaz::cerrar_ruta(&mut tx, ruta)
            .await
            .expect("cierre de ruta");
        let destino = envios_if::destino_de_orden(&mut tx, orden)
            .await
            .expect("consulta del envío")
            .expect("orden de entrega");
        assert_eq!(destino.estado, Estado::Cancelada);
        assert_eq!(stock(&mut tx, art, alm).await, (2, 0));
        let filtro = FiltroMovimientos {
            articulo_id: Some(art),
            almacen_id: Some(alm),
            limite: 10,
            ..Default::default()
        };
        let (historial, total) = repositorio::listar_movimientos(&mut tx, &filtro)
            .await
            .expect("historial del pedido no entregado");
        assert_eq!(total, 3);
        assert_eq!(historial[0].cantidad, 2);
        assert_eq!(historial[0].origen_tipo, "pedido");
        assert_eq!(historial[0].origen_id, Some(ped));
        tx.rollback().await.expect("retirar la ruta ficticia");
    })
    .await;
}
