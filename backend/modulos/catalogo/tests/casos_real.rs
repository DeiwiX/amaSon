//! Dominio persistente, repositorio e interfaces de catálogo sobre AMASON_BD_URL_PRUEBAS.
//! QA-20 (T-CAT-B02, corregido): el listado filtra por las unidades reales de almacén.

use std::panic::{AssertUnwindSafe, resume_unwind};

use almacen::almacenes::NuevoAlmacen;
use almacen::dominio::TipoMovimiento;
use almacen::existencias::{FiltroListadoExistencias, NuevoMovimiento};
use almacen::servicio::ServicioAlmacen;
use catalogo::ModuloCatalogo;
use catalogo::articulos::{CambiosArticulo, FiltroExistencias, FiltroListado, NuevoArticulo};
use catalogo::dominio::EstadoFicha;
use catalogo::impuestos::NuevoTipoImpuesto;
use catalogo::proveedores::{CambiosProveedorDeArticulo, NuevoProveedorDeArticulo};
use catalogo::servicio::ServicioCatalogo;
use compras::pedidos_compra::{LineaNueva, NuevoPedidoCompra};
use compras::servicio::ServicioCompras;
use futures_util::FutureExt;
use ident::permisos::{ROL_SUPERADMIN, RolAsignado, Sujeto};
use ident::repositorio::{AltaUsuario, TipoUsuario};
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use nucleo::{ErrorNucleo, bd};
use pedidos::dominio::Canal;
use pedidos::gestion::{LineaNueva as LineaVenta, NuevoPedido};
use pedidos::servicio::ServicioPedidos;
use sqlx::MySqlPool;
use terceros::clientes::{DatosDireccion, NuevoCliente};
use terceros::dominio::TipoCliente;
use terceros::proveedores::NuevoProveedor;
use terceros::servicio::ServicioTerceros;
use tokio::sync::Mutex;

const PREFIJO: &str = "prueba-catalogo-repo-";
const CODIGO_ALMACEN: &str = "PRUEBA-CATALOGO-REPO";
const IMPUESTO: &str = "PRUEBA_CAT_REPO";
const LOGIN: &str = "prueba-catalogo-repo-actor@amason.example";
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
    registro.registrar(ModuloCatalogo).expect("catálogo");
    registro.registrar(almacen::ModuloAlmacen).expect("almacén");
    registro.registrar(pedidos::ModuloPedidos).expect("pedidos");
    registro.registrar(notif::ModuloNotif).expect("notif");
    registro.registrar(compras::ModuloCompras).expect("compras");
    let modulos = [
        "ident", "docs", "terceros", "catalogo", "almacen", "pedidos", "notif", "compras",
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
            nombre_visible: "Actor ficticio de catálogo",
            clave_hash: "sin-acceso",
            creado_por: None,
        },
    )
    .await
    .expect("usuario para las claves foráneas");
    drop(conexion);
    // Los servicios reciben el sujeto ya autenticado. No se crea una sesión en esta batería.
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
    let patron = format!("{PREFIJO}%");
    for (sql, valor) in [
        (
            "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
             WHERE u.login = ?",
            LOGIN,
        ),
        (
            "DELETE p FROM compras_pedido p JOIN ident_usuario u ON u.id = p.creado_por \
             WHERE u.login = ?",
            LOGIN,
        ),
        (
            "DELETE p FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id \
             WHERE c.email LIKE ?",
            &patron,
        ),
        (
            "DELETE x FROM almacen_reserva x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo = ?",
            CODIGO_ALMACEN,
        ),
        (
            "DELETE x FROM almacen_alerta_stock x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo = ?",
            CODIGO_ALMACEN,
        ),
        (
            "DELETE x FROM almacen_movimiento x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo = ?",
            CODIGO_ALMACEN,
        ),
        (
            "DELETE x FROM almacen_existencia x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo = ?",
            CODIGO_ALMACEN,
        ),
        (
            "DELETE FROM almacen_almacen WHERE codigo = ?",
            CODIGO_ALMACEN,
        ),
        ("DELETE FROM catalogo_articulo WHERE nombre LIKE ?", &patron),
        (
            "DELETE FROM catalogo_tipo_impuesto WHERE codigo = ?",
            IMPUESTO,
        ),
        ("DELETE FROM terceros_cliente WHERE email LIKE ?", &patron),
        ("DELETE FROM terceros_proveedor WHERE email LIKE ?", &patron),
        (
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            &patron,
        ),
        ("DELETE FROM ident_usuario WHERE login = ?", LOGIN),
    ] {
        sqlx::query(sql)
            .bind(valor)
            .execute(pool)
            .await
            .unwrap_or_else(|error| panic!("limpieza: {sql}: {error}"));
    }
}

fn articulo(nombre: &str, precio: i64) -> NuevoArticulo<'_> {
    NuevoArticulo {
        codigo: None,
        ean: None,
        nombre,
        descripcion: None,
        fabricante: None,
        precio_venta_cent: precio,
        moneda: "EUR",
        impuesto: "IVA21",
        peso_g: None,
        largo_mm: None,
        ancho_mm: None,
        alto_mm: None,
        gestiona_stock: Some(true),
        stock_minimo: Some(0),
        origen_stock: None,
    }
}

async fn crear(s: &ServicioCatalogo, actor: &Sujeto, sufijo: &str, precio: i64) -> u64 {
    s.crear_articulo(actor, &articulo(&format!("{PREFIJO}{sufijo}"), precio))
        .await
        .expect("alta del artículo")
        .0
}

fn direccion() -> DatosDireccion<'static> {
    DatosDireccion {
        linea1: "prueba-catalogo-repo-calle",
        linea2: None,
        codigo_postal: "28001",
        localidad: "Madrid",
        provincia: "Madrid",
        pais: None,
    }
}

async fn proveedor(pool: &MySqlPool, actor: &Sujeto, sufijo: &str, documento: &str) -> u64 {
    ServicioTerceros::new(pool.clone())
        .crear_proveedor(
            actor,
            &NuevoProveedor {
                razon_social: &format!("{PREFIJO}{sufijo}"),
                documento_fiscal: documento,
                email: &format!("{PREFIJO}{sufijo}@externo.example"),
                telefono: "910123456",
                direccion: direccion(),
                condiciones: None,
            },
        )
        .await
        .expect("alta del proveedor")
        .0
}

async fn vincular(
    s: &ServicioCatalogo,
    actor: &Sujeto,
    articulo: u64,
    proveedor_id: u64,
    preferente: Option<bool>,
) {
    s.anadir_proveedor_de_articulo(
        actor,
        articulo,
        &NuevoProveedorDeArticulo {
            proveedor_id,
            referencia_proveedor: Some("PIEZA-QA"),
            precio_compra_cent: 420,
            moneda: "EUR",
            plazo_entrega_dias: Some(3),
            preferente,
        },
    )
    .await
    .expect("vincular proveedor");
}

async fn almacen(pool: &MySqlPool, actor: &Sujeto) -> u64 {
    ServicioAlmacen::new(pool.clone())
        .crear_almacen(
            actor,
            &NuevoAlmacen {
                codigo: CODIGO_ALMACEN,
                nombre: "prueba-catalogo-repo-almacen",
                direccion: direccion(),
            },
        )
        .await
        .expect("alta del almacén")
}

async fn entrada(pool: &MySqlPool, actor: &Sujeto, almacen_id: u64, articulo_id: u64) {
    let movimiento = ServicioAlmacen::new(pool.clone())
        .registrar_movimiento(
            actor,
            &NuevoMovimiento {
                articulo_id,
                almacen_id,
                ubicacion_id: None,
                tipo: TipoMovimiento::Entrada,
                cantidad: 7,
                observaciones: None,
            },
        )
        .await
        .expect("entrada de almacén");
    assert_eq!(movimiento.existencias, 7);
}

// T-CAT-A01
#[tokio::test]
async fn rf05_el_alta_exige_un_impuesto_vigente() {
    probar(async |pool, actor| {
        let s = ServicioCatalogo::new(pool.clone());
        let mut datos = articulo("prueba-catalogo-repo-impuesto-obligatorio", 0);
        for invalido in ["", "PRUEBA_CAT_INEXIST"] {
            datos.impuesto = invalido;
            assert!(matches!(
                s.crear_articulo(actor, &datos).await,
                Err(ErrorNucleo::Validacion { campo, .. }) if campo == "impuesto"
            ));
        }
        datos.impuesto = "IVA21";
        s.crear_articulo(actor, &datos).await.expect("alta válida");
    })
    .await;
}

// T-CAT-A02
#[tokio::test]
async fn pi97_el_codigo_normalizado_es_unico() {
    probar(async |pool, actor| {
        let s = ServicioCatalogo::new(pool.clone());
        let mut datos = articulo("prueba-catalogo-repo-unicidad", 1250);
        datos.codigo = Some("prueba-catalogo-sku");
        let (_, codigo) = s.crear_articulo(actor, &datos).await.expect("alta válida");
        assert_eq!(codigo, "PRUEBA-CATALOGO-SKU");
        datos.codigo = Some(" PRUEBA-CATALOGO-SKU ");
        assert!(matches!(
            s.crear_articulo(actor, &datos).await,
            Err(ErrorNucleo::Conflicto(_))
        ));
    })
    .await;
}

// T-CAT-A04
#[tokio::test]
async fn pi104_la_bd_protege_un_impuesto_usado_por_un_articulo() {
    probar(async |pool, actor| {
        let s = ServicioCatalogo::new(pool.clone());
        let id = s
            .crear_impuesto(
                actor,
                &NuevoTipoImpuesto {
                    codigo: IMPUESTO,
                    nombre: "Tipo ficticio de catálogo",
                    porcentaje: 7.5,
                    vigente_desde: chrono::NaiveDate::from_ymd_opt(2020, 1, 1)
                        .expect("fecha válida"),
                    vigente_hasta: None,
                },
            )
            .await
            .expect("alta del impuesto");
        let mut datos = articulo("prueba-catalogo-repo-con-impuesto", 1200);
        datos.impuesto = IMPUESTO;
        s.crear_articulo(actor, &datos)
            .await
            .expect("alta del artículo");

        // El esquema de catálogo aplica la restricción al borrar un tipo de impuesto.
        let mut tx = pool.begin().await.expect("transacción");
        let borrado = sqlx::query("DELETE FROM catalogo_tipo_impuesto WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await;
        tx.rollback().await.expect("revertir intento de borrado");
        assert!(matches!(
            borrado,
            Err(sqlx::Error::Database(error)) if error.is_foreign_key_violation()
        ));
    })
    .await;
}

// T-CAT-B01
#[tokio::test]
async fn rf05_el_articulo_conserva_los_cambios_al_darlo_de_baja_y_reactivarlo() {
    probar(async |pool, actor| {
        let s = ServicioCatalogo::new(pool.clone());
        let id = crear(&s, actor, "ciclo", 1250).await;
        let inicial = s
            .consultar_articulo(actor, id)
            .await
            .expect("ficha inicial");
        assert_eq!(inicial.estado, "alta");
        assert_eq!(inicial.precio_venta_cent, 1250);
        s.modificar_articulo(
            actor,
            id,
            &CambiosArticulo {
                precio_venta_cent: Some(1675),
                ..Default::default()
            },
        )
        .await
        .expect("cambio de precio");
        s.dar_de_baja_articulo(actor, id, Some("Fin de temporada"))
            .await
            .expect("baja");
        let baja = s
            .consultar_articulo(actor, id)
            .await
            .expect("ficha de baja");
        assert_eq!(baja.estado, "baja");
        assert_eq!(baja.precio_venta_cent, 1675);
        assert_eq!(baja.motivo_baja.as_deref(), Some("Fin de temporada"));
        s.reactivar_articulo(actor, id).await.expect("reactivación");
        let alta = s
            .consultar_articulo(actor, id)
            .await
            .expect("ficha reactivada");
        assert_eq!(alta.estado, "alta");
        assert_eq!(alta.codigo, inicial.codigo);
        assert_eq!(alta.precio_venta_cent, 1675);
        assert!(alta.fecha_baja.is_none());
        s.dar_de_baja_articulo(actor, id, None).await.expect("baja");
        s.eliminar_articulo(actor, id).await.expect("eliminación");
        assert!(matches!(
            s.consultar_articulo(actor, id).await,
            Err(ErrorNucleo::NoEncontrado(_))
        ));
    })
    .await;
}

// T-CAT-B02
#[tokio::test]
async fn rf114_combina_texto_estado_rango_y_proveedor() {
    probar(async |pool, actor| {
        let s = ServicioCatalogo::new(pool.clone());
        let p = proveedor(pool, actor, "filtros", "73220001F").await;
        let correcto = crear(&s, actor, "filtro-valido", 1200).await;
        let barato = crear(&s, actor, "filtro-barato", 999).await;
        let caro = crear(&s, actor, "filtro-caro", 1501).await;
        let baja = crear(&s, actor, "filtro-baja", 1200).await;
        let otro_nombre = crear(&s, actor, "otro-nombre", 1200).await;
        crear(&s, actor, "filtro-sin-proveedor", 1200).await;
        for id in [correcto, barato, caro, baja, otro_nombre] {
            vincular(&s, actor, id, p, None).await;
        }
        s.dar_de_baja_articulo(actor, baja, None)
            .await
            .expect("baja");
        let pagina = s
            .listar_articulos(
                actor,
                &FiltroListado {
                    buscar: Some("prueba-catalogo-repo-filtro"),
                    estado: Some(EstadoFicha::Alta),
                    precio_desde: Some(1000),
                    precio_hasta: Some(1500),
                    proveedor_id: Some(p),
                    ..Default::default()
                },
            )
            .await
            .expect("listado");
        assert_eq!(pagina.total, 1);
        assert_eq!(pagina.datos[0].id, correcto);
    })
    .await;
}

// T-CAT-B02
#[tokio::test]
async fn rf114_el_filtro_de_existencias_distingue_articulos_con_unidades_y_sin_ellas() {
    probar(async |pool, actor| {
        let s = ServicioCatalogo::new(pool.clone());
        let p = proveedor(pool, actor, "stock", "73220001F").await;
        let con = crear(&s, actor, "stock-con-unidades", 1200).await;
        let sin = crear(&s, actor, "stock-sin-unidades", 1200).await;
        vincular(&s, actor, con, p, None).await;
        vincular(&s, actor, sin, p, None).await;
        entrada(pool, actor, almacen(pool, actor).await, con).await;
        let mut conexion = pool.acquire().await.expect("conexión");
        assert!(
            almacen::interfaz::existencias_de_articulo(&mut conexion, sin)
                .await
                .expect("existencias")
                .is_empty()
        );
        // Las unidades las da `almacen`, como hace la API (RF-114).
        let con_unidades = almacen::interfaz::articulos_con_existencias(&mut conexion)
            .await
            .expect("artículos con unidades");
        drop(conexion);

        for (con_existencias, esperado) in [(true, con), (false, sin)] {
            let pagina = s
                .listar_articulos(
                    actor,
                    &FiltroListado {
                        buscar: Some("prueba-catalogo-repo-stock"),
                        estado: Some(EstadoFicha::Alta),
                        precio_desde: Some(1000),
                        precio_hasta: Some(1500),
                        proveedor_id: Some(p),
                        gestiona_stock: Some(true),
                        existencias: Some(FiltroExistencias {
                            con: con_existencias,
                            articulos_con_unidades: &con_unidades,
                        }),
                        ..Default::default()
                    },
                )
                .await
                .expect("listado por existencias");
            assert_eq!(pagina.total, 1, "con_existencias = {con_existencias}");
            assert_eq!(pagina.datos[0].id, esperado);
        }
    })
    .await;
}

// T-CAT-A03 y T-CAT-B03
#[tokio::test]
async fn pi99_los_proveedores_cambian_de_precio_y_solo_uno_es_preferente() {
    probar(async |pool, actor| {
        let s = ServicioCatalogo::new(pool.clone());
        let id = crear(&s, actor, "proveedores", 1200).await;
        let primero = proveedor(pool, actor, "primero", "73220001F").await;
        let segundo = proveedor(pool, actor, "segundo", "73220002P").await;
        vincular(&s, actor, id, primero, None).await;
        vincular(&s, actor, id, segundo, Some(true)).await;
        let ficha = s.consultar_articulo(actor, id).await.expect("proveedores");
        assert_eq!(ficha.proveedores.len(), 2);
        assert!(
            ficha
                .proveedores
                .iter()
                .all(|p| p.preferente == (p.proveedor_id == segundo))
        );

        s.modificar_proveedor_de_articulo(
            actor,
            id,
            primero,
            &CambiosProveedorDeArticulo {
                precio_compra_cent: Some(575),
                preferente: Some(true),
                ..Default::default()
            },
        )
        .await
        .expect("cambiar preferente y precio");
        let ficha = s
            .consultar_articulo(actor, id)
            .await
            .expect("proveedores actualizados");
        assert_eq!(ficha.proveedores.len(), 2);
        let preferentes: Vec<_> = ficha.proveedores.iter().filter(|p| p.preferente).collect();
        assert_eq!(preferentes.len(), 1);
        assert_eq!(preferentes[0].proveedor_id, primero);
        assert_eq!(preferentes[0].precio_compra_cent, Some(575));

        s.quitar_proveedor_de_articulo(actor, id, primero)
            .await
            .expect("desvincular");
        let ficha = s
            .consultar_articulo(actor, id)
            .await
            .expect("proveedor restante");
        assert_eq!(ficha.proveedores.len(), 1);
        assert_eq!(ficha.proveedores[0].proveedor_id, segundo);
        assert!(!ficha.proveedores[0].preferente);
    })
    .await;
}

// T-CAT-C01
#[tokio::test]
async fn rn22_el_pedido_conserva_el_precio_y_el_impuesto_copiados() {
    probar(async |pool, actor| {
        let catalogo = ServicioCatalogo::new(pool.clone());
        let id = crear(&catalogo, actor, "pedido", 1250).await;
        let (cliente_id, _) = ServicioTerceros::new(pool.clone())
            .crear_cliente(
                actor,
                &NuevoCliente {
                    tipo: TipoCliente::Particular,
                    nombre: "Cliente ficticio",
                    apellidos: Some("De catálogo"),
                    documento_fiscal: "73220003D",
                    email: "prueba-catalogo-repo-cliente@externo.example",
                    telefono: "910123456",
                    direccion: direccion(),
                    es_comercial: Some(true),
                    es_logistico: None,
                },
            )
            .await
            .expect("alta del cliente");
        let pedidos =
            ServicioPedidos::new(pool.clone(), nucleo::eventos::BusEventos::new(8), false);
        let (pedido, _) = pedidos
            .crear_pedido(
                actor,
                &NuevoPedido {
                    cliente_id,
                    canal: Canal::Telefono,
                    direccion_entrega_id: None,
                    observaciones: None,
                    lineas: &[LineaVenta {
                        articulo_id: id,
                        cantidad: 2,
                        descuento_pct: None,
                    }],
                },
            )
            .await
            .expect("alta del pedido");
        let antes = pedidos
            .consultar_pedido(actor, pedido)
            .await
            .expect("pedido");
        assert_eq!(antes.lineas.len(), 1);
        assert_eq!(antes.lineas[0].articulo_id, id);
        assert_eq!(antes.lineas[0].precio_unitario_cent, 1250);
        assert!((antes.lineas[0].porcentaje_impuesto - 21.0).abs() < f64::EPSILON);
        catalogo
            .modificar_articulo(
                actor,
                id,
                &CambiosArticulo {
                    precio_venta_cent: Some(2500),
                    impuesto: Some("IVA10"),
                    ..Default::default()
                },
            )
            .await
            .expect("cambio en el catálogo");
        let actual = catalogo
            .consultar_articulo(actor, id)
            .await
            .expect("artículo actualizado");
        assert_eq!(actual.precio_venta_cent, 2500);
        assert_eq!(actual.impuesto, "IVA10");
        let despues = pedidos
            .consultar_pedido(actor, pedido)
            .await
            .expect("pedido");
        assert_eq!(despues.lineas, antes.lineas);
    })
    .await;
}

// T-CAT-C02
#[tokio::test]
async fn rf113_almacen_y_compras_usan_los_datos_del_catalogo() {
    probar(async |pool, actor| {
        let s = ServicioCatalogo::new(pool.clone());
        let nombre = "prueba-catalogo-repo-interfaz";
        let (id, codigo) = s
            .crear_articulo(actor, &articulo(nombre, 1250))
            .await
            .expect("alta del artículo");
        let almacen_id = almacen(pool, actor).await;
        entrada(pool, actor, almacen_id, id).await;
        let existencias = ServicioAlmacen::new(pool.clone())
            .listar_existencias(
                actor,
                &FiltroListadoExistencias {
                    almacen_id: Some(almacen_id),
                    buscar: Some(nombre),
                    ..Default::default()
                },
            )
            .await
            .expect("existencias");
        assert_eq!(existencias.datos.len(), 1);
        let existencia = &existencias.datos[0];
        assert_eq!(existencia.articulo_id, id);
        assert_eq!(existencia.articulo_codigo, codigo);
        assert_eq!(existencia.articulo_nombre, nombre);
        assert_eq!(existencia.cantidad, 7);

        let proveedor_id = proveedor(pool, actor, "compra", "73220001F").await;
        vincular(&s, actor, id, proveedor_id, None).await;
        let compras = ServicioCompras::new(pool.clone());
        let (pedido, _) = compras
            .crear_pedido(
                actor,
                &NuevoPedidoCompra {
                    proveedor_id,
                    almacen_destino_id: almacen_id,
                    pedido_venta_id: None,
                    lineas: &[LineaNueva {
                        articulo_id: id,
                        cantidad: 2,
                        precio_unitario: None,
                    }],
                },
            )
            .await
            .expect("alta del pedido de compra");
        let ficha = compras
            .consultar_pedido(actor, pedido)
            .await
            .expect("compra");
        assert_eq!(ficha.lineas.len(), 1);
        let linea = &ficha.lineas[0];
        assert_eq!(linea.articulo_id, id);
        assert_eq!(linea.articulo_codigo, codigo);
        assert_eq!(linea.articulo_nombre, nombre);
        assert_eq!(linea.precio_unitario_cent, 420);
        assert!((linea.porcentaje_impuesto - 21.0).abs() < f64::EPSILON);
    })
    .await;
}

// T-CAT-C03
#[tokio::test]
async fn rnf08_no_se_elimina_un_articulo_con_movimientos() {
    probar(async |pool, actor| {
        let s = ServicioCatalogo::new(pool.clone());
        let id = crear(&s, actor, "referenciado", 1250).await;
        entrada(pool, actor, almacen(pool, actor).await, id).await;
        s.dar_de_baja_articulo(actor, id, None).await.expect("baja");
        assert!(matches!(
            s.eliminar_articulo(actor, id).await,
            Err(ErrorNucleo::Conflicto(_))
        ));
        let ficha = s
            .consultar_articulo(actor, id)
            .await
            .expect("ficha conservada");
        assert_eq!(ficha.estado, "baja");
    })
    .await;
}
