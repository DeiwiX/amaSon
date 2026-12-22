//! Catálogo de facturación contra MariaDB de pruebas. Todos los datos son ficticios.

use std::future::Future;

use chrono::NaiveDate;
use facturacion::ModuloFacturacion;
use facturacion::albaranes::{LineaServida, NuevoAlbaran};
use facturacion::dominio::{TipoFactura, serie};
use facturacion::facturas::EmisionManual;
use facturacion::interfaz;
use facturacion::pagos::NuevoCobro;
use facturacion::repositorio as repo;
use facturacion::servicio::ServicioFacturacion;
use ident::permisos::{RolAsignado, Sujeto};
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use nucleo::{ErrorNucleo, bd};
use sqlx::MySqlPool;
use tokio::sync::Mutex;

const PREFIJO: &str = "prueba-facturacion-repo-";
static TURNO: Mutex<()> = Mutex::const_new(());

struct Entorno {
    pool: MySqlPool,
    servicio: ServicioFacturacion,
    actor: Sujeto,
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
    registro
        .registrar(ident::ModuloIdent)
        .expect("registrar módulo");
    registro
        .registrar(docs::ModuloDocs)
        .expect("registrar módulo");
    registro.registrar(notif::ModuloNotif).expect("dependencia");
    registro
        .registrar(terceros::ModuloTerceros)
        .expect("registrar módulo");
    registro
        .registrar(puntos::ModuloPuntos)
        .expect("registrar módulo");
    registro
        .registrar(catalogo::ModuloCatalogo)
        .expect("registrar módulo");
    registro
        .registrar(almacen::ModuloAlmacen)
        .expect("registrar módulo");
    registro
        .registrar(pedidos::ModuloPedidos)
        .expect("registrar módulo");
    registro
        .registrar(envios::ModuloEnvios)
        .expect("registrar módulo");
    registro
        .registrar(ModuloFacturacion)
        .expect("registrar módulo");
    let codigos = [
        "ident",
        "docs",
        "terceros",
        "puntos",
        "catalogo",
        "notif",
        "almacen",
        "pedidos",
        "envios",
        facturacion::CODIGO,
    ]
    .map(str::to_string);
    let activos = registro.resolver(&codigos).expect("módulos activos");
    bd::migrar(&pool, &activos).await.expect("migraciones");
    Some(pool)
}

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE a FROM nucleo_auditoria a JOIN terceros_cliente c
         ON JSON_VALUE(a.valores_despues, '$.cliente_id') = c.id
         WHERE a.modulo = 'facturacion' AND c.email LIKE ?",
        "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id
         WHERE u.login LIKE ?",
        // Primero los reembolsos: apuntan al cobro original.
        "DELETE FROM facturacion_pago WHERE pago_original_id IS NOT NULL
         AND cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
        "DELETE FROM facturacion_pago
         WHERE cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
        "DELETE l FROM facturacion_factura_linea l JOIN facturacion_factura f ON f.id = l.factura_id
         JOIN terceros_cliente c ON c.id = f.cliente_id WHERE c.email LIKE ?",
        "DELETE a FROM facturacion_albaran a JOIN pedidos_pedido p ON p.id = a.pedido_id
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
        "DELETE FROM facturacion_factura WHERE rectifica_id IS NOT NULL
         AND cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
        "DELETE FROM facturacion_factura
         WHERE cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
        "DELETE p FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id
         WHERE c.email LIKE ?",
        "DELETE FROM terceros_cliente WHERE email LIKE ?",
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
    // Una tarea permite recuperar el pánico y limpiar antes de propagarlo.
    let resultado = tokio::spawn(async move {
        let usuario_id = sqlx::query(
            "INSERT INTO ident_usuario (login, tipo, nombre_visible) VALUES (?, 'interno', ?)",
        )
        .bind(format!("{PREFIJO}actor@amason.example"))
        .bind(format!("{PREFIJO}actor"))
        .execute(&conexion)
        .await
        .expect("actor ficticio")
        .last_insert_id();
        let entorno = Entorno {
            servicio: ServicioFacturacion::new(conexion.clone()),
            pool: conexion,
            actor: Sujeto {
                usuario_id,
                activo: true,
                roles: vec![RolAsignado::new("CONTABILIDAD", Some("CONT"))],
            },
        };
        caso(entorno).await;
    })
    .await;
    limpiar(&pool).await;
    resultado.expect("caso de facturación");
}

impl Entorno {
    async fn cliente(&self, nombre: &str) -> u64 {
        sqlx::query(
            "INSERT INTO terceros_cliente (codigo, tipo, nombre, documento_fiscal, email, telefono)
             VALUES (LEFT(REPLACE(UUID(), '-', ''), 20), 'particular', ?, ?, ?, '910000318')",
        )
        .bind(format!("{PREFIJO}{nombre}"))
        .bind(format!("QAFAC-{nombre}"))
        .bind(format!("{PREFIJO}{nombre}@externo.example"))
        .execute(&self.pool)
        .await
        .expect("cliente ficticio")
        .last_insert_id()
    }

    async fn pedido(&self, cliente: u64, canal: &str) -> u64 {
        let articulo = sqlx::query(
            // Sin stock propio: estas pruebas son de facturación y el albarán no debe depender de
            // las existencias (QA-25).
            "INSERT INTO catalogo_articulo
             (codigo, nombre, precio_venta_cent, moneda, tipo_impuesto_id, gestiona_stock)
             SELECT LEFT(REPLACE(UUID(), '-', ''), 20), ?, 1000, 'EUR', id, FALSE
             FROM catalogo_tipo_impuesto WHERE codigo = 'IVA21'",
        )
        .bind(format!("{PREFIJO}articulo"))
        .execute(&self.pool)
        .await
        .expect("artículo ficticio")
        .last_insert_id();
        let pedido = sqlx::query(
            "INSERT INTO pedidos_pedido (codigo, cliente_id, canal, moneda, creado_por)
             VALUES (LEFT(REPLACE(UUID(), '-', ''), 20), ?, ?, 'EUR', ?)",
        )
        .bind(cliente)
        .bind(canal)
        .bind(self.actor.usuario_id)
        .execute(&self.pool)
        .await
        .expect("pedido ficticio")
        .last_insert_id();
        sqlx::query(
            "INSERT INTO pedidos_linea
             (pedido_id, linea, articulo_id, cantidad, precio_unitario_cent,
              tipo_impuesto_id, porcentaje_impuesto)
             SELECT ?, 1, id, 2, precio_venta_cent, tipo_impuesto_id, 21
             FROM catalogo_articulo WHERE id = ?",
        )
        .bind(pedido)
        .bind(articulo)
        .execute(&self.pool)
        .await
        .expect("línea ficticia");
        pedido
    }

    async fn albaran(&self, pedido_id: u64, cantidad: u32, fecha: Option<NaiveDate>) -> u64 {
        self.servicio
            .crear_albaran(
                &self.actor,
                &NuevoAlbaran {
                    pedido_id,
                    fecha,
                    lineas: &[LineaServida { linea: 1, cantidad }],
                },
            )
            .await
            .expect("albarán")
            .0
    }

    async fn emitir(
        &self,
        albaranes: &[u64],
    ) -> nucleo::Resultado<facturacion::emision::FacturaEmitida> {
        self.servicio
            .emitir_factura(
                &self.actor,
                &EmisionManual {
                    albaranes,
                    a_peticion_del_cliente: false,
                },
            )
            .await
    }

    async fn acumular(&self, cliente: u64) {
        use facturacion::condiciones::CambioCondiciones;
        // La prueba de permisos para cambiar las condiciones está en la API.
        let administrador = Sujeto {
            roles: vec![RolAsignado::new("ADMIN", Some("ADM"))],
            ..self.actor.clone()
        };
        self.servicio
            .cambiar_condiciones(
                &administrador,
                cliente,
                &CambioCondiciones {
                    modalidad_pago: Some("acumulado"),
                    dia_cobro: Some(Some(15)),
                    ..CambioCondiciones::default()
                },
            )
            .await
            .expect("autorizar cobro acumulado");
    }
}

fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).expect("fecha ficticia")
}

#[tokio::test]
async fn pi66_cada_serie_nueva_empieza_en_uno_y_no_comparte_numeracion() {
    // T-FACT-A01, T-FACT-A02
    probar(|e| async move {
        let cliente = e.cliente("series").await;
        let mut tx = e.pool.begin().await.expect("transacción");
        let ordinaria = serie(TipoFactura::Ordinaria, 2098);
        let rectificativa = serie(TipoFactura::Rectificativa, 2098);
        let nuevo_anio = serie(TipoFactura::Ordinaria, 2099);
        let dia = fecha(2098, 12, 31);
        let numero = repo::siguiente_numero(&mut tx, &ordinaria)
            .await
            .expect("operación de facturación");
        assert_eq!(numero, 1);
        repo::crear_factura(
            &mut tx,
            &repo::DatosFactura {
                serie: &ordinaria,
                numero,
                cliente_id: cliente,
                pedido_id: None,
                fecha_emision: dia,
                periodo_desde: None,
                periodo_hasta: None,
                fecha_vencimiento: dia,
                moneda: "EUR",
                base_cent: 1000,
                impuestos_cent: 210,
                total_cent: 1210,
                origen: "manual",
                rectifica_id: None,
                emitida_por: Some(e.actor.usuario_id),
            },
        )
        .await
        .expect("factura de la serie ordinaria");
        assert_eq!(
            repo::siguiente_numero(&mut tx, &ordinaria)
                .await
                .expect("operación de facturación"),
            2
        );
        assert_eq!(
            repo::siguiente_numero(&mut tx, &rectificativa)
                .await
                .expect("operación de facturación"),
            1
        );
        assert_eq!(
            repo::siguiente_numero(&mut tx, &nuevo_anio)
                .await
                .expect("operación de facturación"),
            1
        );
        tx.rollback().await.expect("revertir la preparación");
    })
    .await;
}

#[tokio::test]
async fn pi101_agrupa_bases_y_cuotas_por_trimestre_y_tipo() {
    // T-FACT-A06
    probar(|e| async move {
        let cliente = e.cliente("iva").await;
        let mut tx = e.pool.begin().await.expect("transacción");
        for (numero, mes, tipos) in [
            (1, 1, &[1000, 2100][..]),
            (2, 3, &[2100][..]),
            (3, 4, &[2100][..]),
        ] {
            let fecha_emision = fecha(2097, mes, 1);
            let lineas: Vec<_> = tipos
                .iter()
                .map(|&tipo| repo::DatosLineaFactura {
                    albaran_linea_id: None,
                    concepto: "Artículo ficticio".into(),
                    cantidad: 1,
                    precio_unitario_cent: 1000,
                    porcentaje_centesimas: tipo,
                    base_cent: 1000,
                    cuota_cent: tipo / 10,
                })
                .collect();
            let base_cent = lineas.iter().map(|l| l.base_cent).sum();
            let impuestos_cent = lineas.iter().map(|l| l.cuota_cent).sum();
            let factura = repo::crear_factura(
                &mut tx,
                &repo::DatosFactura {
                    serie: "A2097",
                    numero,
                    cliente_id: cliente,
                    pedido_id: None,
                    fecha_emision,
                    periodo_desde: None,
                    periodo_hasta: None,
                    fecha_vencimiento: fecha_emision,
                    moneda: "EUR",
                    base_cent,
                    impuestos_cent,
                    total_cent: base_cent + impuestos_cent,
                    origen: "manual",
                    rectifica_id: None,
                    emitida_por: Some(e.actor.usuario_id),
                },
            )
            .await
            .expect("factura ficticia");
            repo::crear_lineas_factura(&mut tx, factura, &lineas)
                .await
                .expect("líneas de IVA");
        }
        let resumen: Vec<_> = repo::iva_del_anio(&mut tx, 2097)
            .await
            .expect("IVA trimestral")
            .into_iter()
            .map(|f| {
                (
                    f.trimestre,
                    f.moneda,
                    f.porcentaje_centesimas,
                    f.base_cent,
                    f.cuota_cent,
                )
            })
            .collect();
        assert_eq!(
            resumen,
            [
                (1, "EUR".to_owned(), 1000, 1000, 100),
                (1, "EUR".to_owned(), 2100, 2000, 420),
                (2, "EUR".to_owned(), 2100, 1000, 210),
            ]
        );
        tx.rollback().await.expect("revertir la preparación");
    })
    .await;
}

#[tokio::test]
async fn rf07_albaranes_vinculados_al_pedido_en_entregas_parciales() {
    // T-FACT-B01
    probar(|e| async move {
        let pedido = e.pedido(e.cliente("parcial").await, "telefono").await;
        let primero = e.albaran(pedido, 1, None).await;
        let segundo = e.albaran(pedido, 1, None).await;
        assert_ne!(primero, segundo);
        let mut conexion = e.pool.acquire().await.expect("conexión de pruebas");
        for id in [primero, segundo] {
            let albaran = repo::albaran_por_id(&mut conexion, id, false)
                .await
                .expect("consulta de repositorio")
                .expect("fila de prueba");
            assert_eq!(albaran.pedido_id, pedido);
            let detalle = e
                .servicio
                .consultar_albaran(&e.actor, id)
                .await
                .expect("operación de facturación");
            assert_eq!(detalle.lineas.len(), 1);
            assert_eq!(
                (detalle.lineas[0].linea, detalle.lineas[0].cantidad),
                (1, 1)
            );
        }
        let sobrante = e
            .servicio
            .crear_albaran(
                &e.actor,
                &NuevoAlbaran {
                    pedido_id: pedido,
                    fecha: None,
                    lineas: &[],
                },
            )
            .await;
        assert!(
            matches!(sobrante, Err(ErrorNucleo::Conflicto(_))),
            "{sobrante:?}"
        );
    })
    .await;
}

#[tokio::test]
async fn rf122_una_factura_agrupa_albaranes_del_mismo_cliente() {
    // T-FACT-B02
    probar(|e| async move {
        let cliente = e.cliente("grupo").await;
        let primero = e.albaran(e.pedido(cliente, "telefono").await, 1, None).await;
        let segundo = e.albaran(e.pedido(cliente, "telefono").await, 2, None).await;
        let otro = e.cliente("ajeno").await;
        let ajeno = e.albaran(e.pedido(otro, "telefono").await, 1, None).await;
        let mezclados = e.emitir(&[primero, ajeno]).await;
        assert!(matches!(&mezclados, Err(ErrorNucleo::Validacion { campo, .. }) if campo == "albaranes"),
            "{mezclados:?}");

        let factura = e.emitir(&[primero, segundo]).await.expect("albaranes del mismo cliente");
        assert_eq!(factura.cliente_id, cliente);
        assert_eq!(factura.total_cent, 3630);
        let detalle = e.servicio.consultar_factura(&e.actor, factura.id).await.expect("operación de facturación");
        let mut ids: Vec<_> = detalle.albaranes.iter().map(|(id, _)| *id).collect();
        ids.sort_unstable();
        assert_eq!(ids, [primero, segundo]);
        assert_eq!(detalle.lineas.len(), 2);
        let ajeno = e.servicio.consultar_albaran(&e.actor, ajeno).await.expect("operación de facturación");
        assert_eq!(ajeno.albaran.factura_id, None);
    }).await;
}

#[tokio::test]
#[ignore = "QA-65"]
async fn pi66_dos_emisiones_simultaneas_reciben_numeros_correlativos() {
    // T-FACT-B03
    probar(|e| async move {
        let cliente = e.cliente("turno").await;
        let inicial = e
            .albaran(e.pedido(cliente, "telefono").await, 2, None)
            .await;
        let primera = e
            .albaran(e.pedido(cliente, "telefono").await, 2, None)
            .await;
        let segunda = e
            .albaran(e.pedido(cliente, "telefono").await, 2, None)
            .await;
        let inicial = e
            .emitir(&[inicial])
            .await
            .expect("factura anterior a las emisiones");
        let albaranes_primera = [primera];
        let albaranes_segunda = [segunda];
        let (a, b) = tokio::join!(e.emitir(&albaranes_primera), e.emitir(&albaranes_segunda));
        let a = a.expect("primera emisión simultánea");
        let b = b.expect("segunda emisión simultánea");
        let mut conexion = e.pool.acquire().await.expect("conexión de pruebas");
        let x = repo::factura_por_id(&mut conexion, a.id, false)
            .await
            .expect("consulta de repositorio")
            .expect("fila de prueba");
        let y = repo::factura_por_id(&mut conexion, b.id, false)
            .await
            .expect("consulta de repositorio")
            .expect("fila de prueba");
        let inicial = repo::factura_por_id(&mut conexion, inicial.id, false)
            .await
            .expect("consulta de repositorio")
            .expect("fila de prueba");
        assert_ne!(a.id, b.id);
        assert_eq!(x.serie, inicial.serie);
        assert_eq!(y.serie, inicial.serie);
        assert_eq!(x.numero.min(y.numero), inicial.numero + 1);
        assert_eq!(x.numero.max(y.numero), inicial.numero + 2);
    })
    .await;
}

#[tokio::test]
async fn rf123_el_cobro_emite_y_vincula_la_factura_al_pedido() {
    // T-FACT-C01
    probar(|e| async move {
        let cliente = e.cliente("pago").await;
        let pedido = e.pedido(cliente, "telefono").await;
        let albaran = e.albaran(pedido, 1, None).await;
        let cobrado = e
            .servicio
            .cobrar_pedido(
                &e.actor,
                pedido,
                &NuevoCobro {
                    modalidad: "efectivo",
                    referencia: None,
                },
            )
            .await
            .expect("cobro del pedido");
        let mut conexion = e.pool.acquire().await.expect("conexión de pruebas");
        let factura = repo::factura_de_pedido(&mut conexion, pedido)
            .await
            .expect("consulta de repositorio")
            .expect("fila de prueba");
        assert_eq!(factura.id, cobrado.factura.expect("factura al contado").id);
        assert_eq!(factura.pedido_id, Some(pedido));
        assert_eq!(factura.cliente_id, cliente);
        assert_eq!(factura.estado, "emitida");
        assert_eq!(factura.origen, "automatica");
        assert_eq!(factura.total_cent, 2420);
        let detalle = e
            .servicio
            .consultar_factura(&e.actor, factura.id)
            .await
            .expect("operación de facturación");
        assert_eq!(detalle.factura.estado_pago, "pagada");
        assert_eq!(detalle.cobros[0].pago_id, cobrado.pago_id);
        assert_eq!(detalle.albaranes[0].0, albaran);
    })
    .await;
}

#[tokio::test]
async fn pi66_los_albaranes_posteriores_apuntan_a_la_factura_del_pedido() {
    // T-FACT-C02
    probar(|e| async move {
        let pedido = e.pedido(e.cliente("posterior").await, "telefono").await;
        let cobrado = e
            .servicio
            .cobrar_pedido(
                &e.actor,
                pedido,
                &NuevoCobro {
                    modalidad: "efectivo",
                    referencia: None,
                },
            )
            .await
            .expect("cobro antes de la salida");
        let factura_id = cobrado.factura.expect("factura al contado").id;
        for _ in 0..2 {
            let albaran = e.albaran(pedido, 1, None).await;
            let detalle = e
                .servicio
                .consultar_albaran(&e.actor, albaran)
                .await
                .expect("operación de facturación");
            assert_eq!(detalle.albaran.factura_id, Some(factura_id));
        }
        let detalle = e
            .servicio
            .consultar_factura(&e.actor, factura_id)
            .await
            .expect("operación de facturación");
        assert_eq!(detalle.albaranes.len(), 2);
    })
    .await;
}

#[tokio::test]
async fn rf86_el_cierre_mensual_emite_la_factura_del_cliente_acumulado() {
    // T-FACT-C03
    probar(|e| async move {
        let cliente = e.cliente("cierre").await;
        e.acumular(cliente).await;
        let pedido = e.pedido(cliente, "telefono").await;
        let albaran = e.albaran(pedido, 2, Some(fecha(2026, 2, 15))).await;
        let abierto = e
            .servicio
            .cerrar_periodos(fecha(2026, 2, 28), None)
            .await
            .expect("operación de facturación");
        assert!(!abierto.emitidas.iter().any(|f| f.cliente_id == cliente));
        let cerrado = e
            .servicio
            .cerrar_periodos(fecha(2026, 3, 1), None)
            .await
            .expect("operación de facturación");
        assert!(
            !cerrado.errores.iter().any(|(id, _)| *id == cliente),
            "{cerrado:?}"
        );
        let factura = cerrado
            .emitidas
            .iter()
            .find(|f| f.cliente_id == cliente)
            .expect("factura mensual");
        let detalle = e
            .servicio
            .consultar_factura(&e.actor, factura.id)
            .await
            .expect("operación de facturación");
        assert_eq!(detalle.factura.periodo_hasta, Some(fecha(2026, 2, 28)));
        assert_eq!(detalle.factura.origen, "automatica");
        assert_eq!(detalle.factura.cobrado_cent, 0);
        assert_eq!(detalle.albaranes[0].0, albaran);
    })
    .await;
}

#[tokio::test]
async fn pi66_el_cierre_aplica_el_cobro_a_cuenta_descontando_lo_devuelto() {
    probar(|e| async move {
        let cliente = e.cliente("acuenta").await;
        e.acumular(cliente).await;
        let pedido = e.pedido(cliente, "telefono").await;
        let cobro = NuevoCobro {
            modalidad: "efectivo",
            referencia: None,
        };
        let cobrado = e
            .servicio
            .cobrar_pedido(&e.actor, pedido, &cobro)
            .await
            .expect("cobro a cuenta");
        assert!(cobrado.factura.is_none());
        assert!(matches!(
            e.servicio.cobrar_pedido(&e.actor, pedido, &cobro).await,
            Err(ErrorNucleo::Conflicto(_))
        ));
        let devolucion = e
            .servicio
            .reembolsar(&e.actor, cobrado.pago_id, Some(100), "Antes del cierre")
            .await
            .expect("reembolso del anticipo");
        assert!(devolucion.factura.is_none());
        e.albaran(pedido, 2, Some(fecha(2026, 2, 15))).await;
        let cierre = e
            .servicio
            .cerrar_periodos(fecha(2026, 3, 1), None)
            .await
            .expect("cierre del periodo");
        let factura = cierre
            .emitidas
            .iter()
            .find(|f| f.cliente_id == cliente)
            .expect("factura del periodo");
        let detalle = e
            .servicio
            .consultar_factura(&e.actor, factura.id)
            .await
            .expect("detalle de la factura");
        assert_eq!(detalle.factura.cobrado_cent, 2320);
        assert_eq!(detalle.factura.pendiente_cent, 100);
        assert_eq!(detalle.factura.reembolsado_cent, Some(0));
        assert_eq!(detalle.cobros.len(), 1);
        assert_eq!(detalle.cobros[0].importe_cent, 2320);

        let devolucion = e
            .servicio
            .reembolsar(&e.actor, cobrado.pago_id, Some(100), "Después del cierre")
            .await
            .expect("reembolso del cobro aplicado");
        let rectificativa = devolucion.rectificativa.expect("rectificativa parcial");
        assert_eq!(rectificativa.total_cent, -100);
        let detalle = e
            .servicio
            .consultar_factura(&e.actor, factura.id)
            .await
            .expect("detalle de la factura");
        assert_eq!(detalle.factura.reembolsado_cent, Some(100));
        assert_eq!(detalle.rectificativas_parciales.len(), 1);
    })
    .await;
}

// [PROPUESTA · RL2]
// [PROVISIONAL · PI-112]
#[tokio::test]
async fn rf143_marketplace_cobra_por_la_interfaz_de_facturacion() {
    // T-FACT-C04
    probar(|e| async move {
        let cliente = e.cliente("market").await;
        let pedido = e.pedido(cliente, "marketplace").await;
        let mut tx = e.pool.begin().await.expect("transacción de compra");
        let comprador = sqlx::query(
            "INSERT INTO ident_usuario (login, tipo, nombre_visible) VALUES (?, 'cliente', ?)",
        )
        .bind(format!("{PREFIJO}comprador@externo.example"))
        .bind(format!("{PREFIJO}comprador"))
        .execute(&mut *tx)
        .await
        .expect("comprador ficticio")
        .last_insert_id();
        sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
            .bind(comprador)
            .bind(cliente)
            .execute(&mut *tx)
            .await
            .expect("vincular al comprador con su ficha");
        let cobrado = interfaz::cobrar_pedido_con_tarjeta(&mut tx, pedido, comprador, None)
            .await
            .expect("cobro desde la interfaz");
        let pago = repo::pago_por_id(&mut tx, cobrado.pago_id, false)
            .await
            .expect("consulta de repositorio")
            .expect("fila de prueba");
        assert_eq!(pago.cliente_id, Some(cliente));
        assert_eq!(pago.modalidad, "tarjeta");
        assert_eq!(pago.estado, "confirmado");
        assert_eq!(pago.registrado_por, Some(comprador));
        assert_eq!(pago.importe_cent, 2420);
        assert!(pago.referencia_redsys.is_some());
        tx.commit().await.expect("confirmar la compra");
        let detalle = e
            .servicio
            .consultar_factura(&e.actor, cobrado.factura.expect("factura al contado").id)
            .await
            .expect("operación de facturación");
        assert_eq!(detalle.factura.pedido_id, Some(pedido));
        assert_eq!(detalle.factura.estado_pago, "pagada");
        assert_eq!(detalle.cobros[0].pago_id, cobrado.pago_id);
    })
    .await;
}
