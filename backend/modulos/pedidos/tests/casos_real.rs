//! Catálogo de repositorio e interfaz de Pedidos. Datos ficticios (RF-06).
//! Solo se ejecuta con AMASON_BD_URL_PRUEBAS.

use std::future::Future;

use ident::permisos::{RolAsignado, Sujeto};
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::eventos::BusEventos;
use nucleo::registro::RegistroModulos;
use pedidos::dominio::{Canal, ImportesLinea};
use pedidos::gestion::{LineaNueva, NuevoPedido};
use pedidos::interfaz::{self, LineaMarketplace, PedidoCreado, PedidoMarketplace};
use pedidos::repositorio as repo;
use pedidos::servicio::ServicioPedidos;
use sqlx::MySqlPool;
use tokio::sync::Mutex;

const PREFIJO: &str = "prueba-pedidos-repo-";
static TURNO: Mutex<()> = Mutex::const_new(());

struct Entorno {
    pool: MySqlPool,
    servicio: ServicioPedidos,
    actor: Sujeto,
    cliente: u64,
}

async fn preparar() -> Option<MySqlPool> {
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return None;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 4,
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
    registro.registrar(pedidos::ModuloPedidos).expect("pedidos");
    let modulos = [
        "ident",
        "docs",
        "terceros",
        catalogo::CODIGO,
        pedidos::CODIGO,
    ];
    let activos = registro
        .resolver(&modulos.map(str::to_string))
        .expect("módulos");
    bd::migrar(&pool, &activos).await.expect("migraciones");
    Some(pool)
}

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id
         WHERE u.login LIKE ?",
        "DELETE p FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id
         WHERE c.email LIKE ?",
        "DELETE FROM terceros_cliente WHERE email LIKE ?",
        "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
        "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
        "DELETE FROM ident_usuario WHERE login LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(format!("{PREFIJO}%"))
            .execute(pool)
            .await
            .expect(sql);
    }
}

async fn probar<F, Fut>(caso: F)
where
    F: FnOnce(Entorno) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let _turno = TURNO.lock().await;
    let Some(pool) = preparar().await else { return };
    limpiar(&pool).await;
    let conexion = pool.clone();
    let resultado = tokio::spawn(async move {
        let usuario_id = sqlx::query(
            "INSERT INTO ident_usuario (login, tipo, nombre_visible) VALUES (?, 'interno', ?)",
        )
        .bind(format!("{PREFIJO}ventas@amason.example"))
        .bind(format!("{PREFIJO}ventas"))
        .execute(&conexion)
        .await
        .expect("usuario ficticio")
        .last_insert_id();
        let cliente = sqlx::query(
            "INSERT INTO terceros_cliente (codigo, tipo, nombre, documento_fiscal, email, telefono)
             VALUES ('prueba-pedidos-repo', 'particular', ?, 'QAPED-REPO', ?, '910000419')",
        )
        .bind(format!("{PREFIJO}cliente"))
        .bind(format!("{PREFIJO}cliente@externo.example"))
        .execute(&conexion)
        .await
        .expect("cliente ficticio")
        .last_insert_id();
        caso(Entorno {
            servicio: ServicioPedidos::new(conexion.clone(), BusEventos::new(8), false),
            pool: conexion,
            actor: Sujeto {
                usuario_id,
                activo: true,
                roles: vec![RolAsignado::new("VENTAS", Some("VENT"))],
            },
            cliente,
        })
        .await;
    })
    .await;
    limpiar(&pool).await;
    resultado.expect("caso de pedidos");
}

impl Entorno {
    async fn articulo(&self, sufijo: &str, centimos: i64, impuesto: &str) -> u64 {
        sqlx::query(
            "INSERT INTO catalogo_articulo (codigo, nombre, precio_venta_cent, moneda, tipo_impuesto_id)
             SELECT ?, ?, ?, 'EUR', id FROM catalogo_tipo_impuesto WHERE codigo = ?",
        )
        .bind(format!("prueba-pedidos-r-{sufijo}"))
        .bind(format!("{PREFIJO}articulo-{sufijo}"))
        .bind(centimos)
        .bind(impuesto)
        .execute(&self.pool)
        .await
        .expect("artículo ficticio")
        .last_insert_id()
    }

    async fn alta(&self, canal: Canal, lineas: &[LineaNueva]) -> (u64, String) {
        self.servicio
            .crear_pedido(
                &self.actor,
                &NuevoPedido {
                    cliente_id: self.cliente,
                    canal,
                    direccion_entrega_id: None,
                    observaciones: Some("Pedido ficticio"),
                    lineas,
                },
            )
            .await
            .expect("alta del pedido")
    }

    async fn alta_marketplace(&self, articulo_id: u64) -> PedidoCreado {
        let mut tx = self.pool.begin().await.expect("transacción");
        let direccion = sqlx::query(
            "INSERT INTO terceros_direccion (linea1, codigo_postal, localidad, provincia)
             VALUES (?, '28001', 'Madrid', 'Madrid')",
        )
        .bind(format!("{PREFIJO}direccion"))
        .execute(&mut *tx)
        .await
        .expect("dirección ficticia")
        .last_insert_id();
        sqlx::query(
            "INSERT INTO terceros_cliente_direccion (cliente_id, direccion_id, tipo)
             VALUES (?, ?, 'envio')",
        )
        .bind(self.cliente)
        .bind(direccion)
        .execute(&mut *tx)
        .await
        .expect("dirección del cliente");
        let pedido = interfaz::crear_pedido_marketplace(
            &mut tx,
            &PedidoMarketplace {
                cliente_id: self.cliente,
                direccion_entrega_id: direccion,
                lineas: &[LineaMarketplace {
                    articulo_id,
                    cantidad: 2,
                }],
            },
            self.actor.usuario_id,
        )
        .await
        .expect("alta desde Marketplace");
        tx.commit().await.expect("confirmar la compra");
        pedido
    }
}

fn linea(articulo_id: u64, cantidad: u32) -> LineaNueva {
    LineaNueva {
        articulo_id,
        cantidad,
        descuento_pct: None,
    }
}

#[tokio::test]
async fn rf18_un_pedido_admite_varios_articulos() {
    // T-PED-B01
    probar(|e| async move {
        let primero = e.articulo("a", 1250, "IVA21").await;
        let segundo = e.articulo("b", 501, "IVA10").await;
        let mut con_descuento = linea(segundo, 2);
        con_descuento.descuento_pct = Some(12.5);
        let (id, codigo) = e
            .alta(Canal::Telefono, &[linea(primero, 3), con_descuento])
            .await;
        let ficha = e
            .servicio
            .consultar_pedido(&e.actor, id)
            .await
            .expect("ficha");
        assert_eq!(ficha.resumen.codigo, codigo);
        assert_eq!(ficha.resumen.cliente_id, e.cliente);
        assert_eq!(ficha.observaciones.as_deref(), Some("Pedido ficticio"));
        assert_eq!(ficha.resumen.numero_lineas, 2);
        let guardadas: Vec<_> = ficha
            .lineas
            .iter()
            .map(|l| {
                (
                    l.linea,
                    l.articulo_id,
                    l.cantidad,
                    l.precio_unitario_cent,
                    l.descuento_pct,
                    l.porcentaje_impuesto,
                )
            })
            .collect();
        assert_eq!(
            guardadas,
            [
                (1, primero, 3, 1250, 0.0, 21.0),
                (2, segundo, 2, 501, 12.5, 10.0)
            ]
        );
        assert_eq!(
            ficha.resumen.importes,
            ImportesLinea {
                base: 4627,
                impuesto: 876,
                total: 5503,
            }
        );
    })
    .await;
}

#[tokio::test]
async fn pi10_el_canal_de_alta_se_conserva() {
    // T-PED-B02
    probar(|e| async move {
        let articulo = e.articulo("a", 1000, "IVA21").await;
        let mut guardados = Vec::new();
        for (canal, esperado) in [
            (Canal::Portal, "portal"),
            (Canal::Telefono, "telefono"),
            (Canal::Correo, "correo"),
            (Canal::Otro, "otro"),
        ] {
            guardados.push((e.alta(canal, &[linea(articulo, 1)]).await.0, esperado));
        }
        guardados.push((e.alta_marketplace(articulo).await.id, "marketplace"));
        let mut conexion = e.pool.acquire().await.expect("conexión");
        for (id, esperado) in guardados {
            let fila = repo::pedido_por_id(&mut conexion, id, false)
                .await
                .expect("lectura")
                .expect("pedido");
            assert_eq!(fila.canal, esperado);
        }
    })
    .await;
}

#[tokio::test]
async fn rf18_la_numeracion_es_correlativa_y_no_se_repite_en_paralelo() {
    // T-PED-B03
    probar(|e| async move {
        let articulo = e.articulo("a", 1000, "IVA21").await;
        let lineas = [linea(articulo, 1)];
        let primera = e.alta(Canal::Portal, &lineas).await;
        let segunda = e.alta(Canal::Portal, &lineas).await;
        let (tercera, cuarta) = tokio::join!(
            e.alta(Canal::Portal, &lineas),
            e.alta(Canal::Portal, &lineas),
        );
        let numero = |codigo: &str| {
            let (serie, numero) = codigo.rsplit_once('-').expect("serie y número");
            assert!(serie.starts_with("PED-"), "{codigo}");
            numero.parse::<u64>().expect("número de pedido")
        };
        assert_eq!(numero(&segunda.1), numero(&primera.1) + 1);
        assert_ne!(numero(&tercera.1), numero(&cuarta.1));
        let mut conexion = e.pool.acquire().await.expect("conexión");
        for (id, codigo) in [primera, segunda, tercera, cuarta] {
            assert_eq!(numero(&codigo), id);
            let fila = repo::pedido_por_codigo(&mut conexion, &codigo)
                .await
                .expect("lectura por código")
                .expect("pedido");
            assert_eq!(fila.id, id);
        }
    })
    .await;
}

#[tokio::test]
async fn rf143_marketplace_copia_el_precio_y_el_impuesto_del_catalogo() {
    // T-PED-C01
    // [PROPUESTA · RL2]
    probar(|e| async move {
        let articulo = e.articulo("a", 1337, "IVA10").await;
        let creado = e.alta_marketplace(articulo).await;
        let mut conexion = e.pool.acquire().await.expect("conexión");
        let (pedidos, total) = interfaz::pedidos_de_cliente(
            &mut conexion,
            e.cliente,
            Some(Canal::Marketplace),
            50,
            0,
            nucleo::orden::Orden::default(),
        )
        .await
        .expect("pedidos del Marketplace");
        assert_eq!(total, 1);
        assert_eq!(pedidos[0].id, creado.id);
        assert_eq!(pedidos[0].codigo, creado.codigo);
        let para_facturar = interfaz::pedido_para_facturar(&mut conexion, creado.id, false)
            .await
            .expect("lectura")
            .expect("pedido");
        assert_eq!(para_facturar.lineas.len(), 1);
        let linea = &para_facturar.lineas[0];
        assert_eq!((linea.articulo_id, linea.cantidad), (articulo, 2));
        assert_eq!(
            (linea.precio_unitario_cent, linea.porcentaje_centesimas),
            (1337, 1000)
        );
        assert_eq!(
            creado.importes,
            ImportesLinea {
                base: 2674,
                impuesto: 267,
                total: 2941,
            }
        );
        assert_eq!(pedidos[0].importes, creado.importes);
    })
    .await;
}

#[tokio::test]
async fn rn22_las_interfaces_comparten_la_referencia_al_pedido_comercial() {
    // T-PED-C02
    probar(|e| async move {
        let articulo = e.articulo("a", 1000, "IVA21").await;
        let (id, codigo) = e.alta(Canal::Portal, &[linea(articulo, 2)]).await;
        let mut conexion = e.pool.acquire().await.expect("conexión");
        let breve = interfaz::pedido(&mut conexion, id)
            .await
            .expect("lectura")
            .expect("pedido");
        let facturable = interfaz::pedido_para_facturar(&mut conexion, id, false)
            .await
            .expect("lectura")
            .expect("pedido facturable");
        assert_eq!(
            (breve.id, breve.codigo, breve.cliente_id),
            (id, codigo.clone(), e.cliente)
        );
        assert_eq!(
            (facturable.id, facturable.codigo, facturable.cliente_id),
            (id, codigo.clone(), e.cliente)
        );
        assert_eq!(facturable.lineas.len(), 1);
        assert_eq!(facturable.lineas[0].pedido_id, id);
        let referencias = interfaz::codigos_de_pedidos(&mut conexion, &[id])
            .await
            .expect("referencias comerciales");
        assert_eq!(referencias, [(id, codigo)]);
        let originales = interfaz::lineas_para_facturar(&mut conexion, &[facturable.lineas[0].id])
            .await
            .expect("referencias a las líneas comerciales");
        assert_eq!(originales, facturable.lineas);
    })
    .await;
}

#[tokio::test]
async fn rf18_un_pedido_conserva_su_precio_si_cambia_el_catalogo() {
    // T-PED-C03
    probar(|e| async move {
        let articulo = e.articulo("a", 1000, "IVA21").await;
        let lineas = [linea(articulo, 2)];
        let (anterior, _) = e.alta(Canal::Portal, &lineas).await;
        sqlx::query("UPDATE catalogo_articulo SET precio_venta_cent = 1600 WHERE id = ?")
            .bind(articulo)
            .execute(&e.pool)
            .await
            .expect("nuevo precio de catálogo");
        let (posterior, _) = e.alta(Canal::Portal, &lineas).await;
        let anterior = e
            .servicio
            .consultar_pedido(&e.actor, anterior)
            .await
            .expect("pedido anterior");
        let posterior = e
            .servicio
            .consultar_pedido(&e.actor, posterior)
            .await
            .expect("pedido posterior");
        assert_eq!(anterior.lineas[0].precio_unitario_cent, 1000);
        assert_eq!(anterior.resumen.importes.total, 2420);
        assert_eq!(posterior.lineas[0].precio_unitario_cent, 1600);
        assert_eq!(posterior.resumen.importes.total, 3872);
    })
    .await;
}
