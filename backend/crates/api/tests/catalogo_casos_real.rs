//! Casos de catálogo contra la BD de AMASON_BD_URL_PRUEBAS. Datos ficticios (RF-06).
//! QA-21 (T-CAT-E02, corregido): el precio de compra solo va a quien mantiene los artículos.

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::http::{Method, StatusCode};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta, dni};
use serde_json::{Value, json};
use tokio::sync::Mutex;

const ARTICULOS: &str = "/api/v1/catalogo/articulos";
const IMPUESTOS: &str = "/api/v1/catalogo/impuestos";
const PEDIDOS: &str = "/api/v1/pedidos/pedidos";
const IMPUESTO: &str = "PRUEBA_CAT_API";
const ALMACEN: &str = "PRUEBA-CATALOGO-API";
static TURNO: Mutex<()> = Mutex::const_new(());

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(mut e) = qa_comun::preparar("catalogo-casos").await else {
        return;
    };
    e.prefijo = "prueba-catalogo-api-".into();
    limpiar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    limpiar(&e).await;
    if let Err(error) = resultado {
        resume_unwind(error);
    }
}

async fn limpiar(e: &Entorno) {
    e.limpiar_facturacion().await;
    let interno = format!("{}%@amason.example", e.prefijo);
    let externo = format!("{}%@externo.example", e.prefijo);
    let patron = format!("{}%", e.prefijo);
    sqlx::query(
        "DELETE a FROM nucleo_auditoria a LEFT JOIN ident_usuario u ON u.id = a.usuario_id \
         LEFT JOIN ident_usuario alta ON a.entidad = 'ident_usuario' AND a.usuario_id IS NULL \
             AND a.entidad_id = CAST(alta.id AS CHAR) \
         WHERE u.login LIKE ? OR alta.login LIKE ?",
    )
    .bind(&interno)
    .bind(&interno)
    .execute(&e.pool)
    .await
    .expect("limpieza de auditoría");

    // Las órdenes del Marketplace apuntan al pedido. Ambos se borran antes que el cliente.
    for (sql, valor) in [
        (
            "DELETE a FROM marketplace_aviso_logistica a JOIN envios_orden o \
             ON o.codigo = a.orden_codigo JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE a FROM envios_aviso a JOIN envios_orden o ON o.id = a.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM envios_evento x JOIN envios_paquete q ON q.id = x.paquete_id \
             JOIN envios_envio ev ON ev.id = q.envio_id \
             JOIN pedidos_pedido p ON p.id = ev.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE q FROM envios_paquete q JOIN envios_envio ev ON ev.id = q.envio_id \
             JOIN pedidos_pedido p ON p.id = ev.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE ev FROM envios_envio ev JOIN pedidos_pedido p ON p.id = ev.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE ev FROM envios_orden_evento ev JOIN envios_orden o ON o.id = ev.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE o FROM envios_orden o JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE p FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id \
             WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM almacen_reserva x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo = ?",
            ALMACEN,
        ),
        (
            "DELETE x FROM almacen_alerta_stock x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo = ?",
            ALMACEN,
        ),
        (
            "DELETE x FROM almacen_movimiento x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo = ?",
            ALMACEN,
        ),
        (
            "DELETE x FROM almacen_existencia x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo = ?",
            ALMACEN,
        ),
        ("DELETE FROM almacen_almacen WHERE codigo = ?", ALMACEN),
        ("DELETE FROM catalogo_articulo WHERE nombre LIKE ?", &patron),
        (
            "DELETE FROM catalogo_tipo_impuesto WHERE codigo = ?",
            IMPUESTO,
        ),
    ] {
        sqlx::query(sql)
            .bind(valor)
            .execute(&e.pool)
            .await
            .unwrap_or_else(|error| panic!("limpieza: {sql}: {error}"));
    }
    e.limpiar().await;
    sqlx::query("DELETE FROM terceros_direccion WHERE linea1 LIKE ?")
        .bind(patron)
        .execute(&e.pool)
        .await
        .expect("limpieza de direcciones");
}

async fn sesion(e: &Entorno, raiz: &str, rol: &str, departamento: &str) -> (String, String) {
    let correo = e.interno(&format!("{rol}-{departamento}").to_ascii_lowercase());
    let id = e
        .alta(raiz, &correo, "interno", rol, Some(departamento))
        .await;
    (id, e.entrar(&correo).await)
}

fn estado(r: &Respuesta, esperado: StatusCode) {
    assert_eq!(r.status, esperado, "{}", r.cuerpo);
}

fn problema(r: &Respuesta, esperado: StatusCode, codigo: &str, campo: Option<&str>) {
    estado(r, esperado);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["status"], esperado.as_u16());
    assert_eq!(r.cuerpo["codigo"], codigo);
    assert_eq!(
        r.cuerpo["type"],
        format!("https://amason.local/problemas/{codigo}")
    );
    for texto in ["title", "detail"] {
        assert!(r.cuerpo[texto].as_str().is_some_and(|s| !s.is_empty()));
    }
    if let Some(campo) = campo {
        assert_eq!(r.cuerpo["campo"], campo);
    }
}

async fn pedir(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: &str,
    cuerpo: Option<Value>,
    esperado: StatusCode,
) -> Value {
    let r = e.pedir(metodo.clone(), ruta, Some(token), cuerpo).await;
    assert_eq!(r.status, esperado, "{metodo} {ruta}: {}", r.cuerpo);
    r.cuerpo
}

async fn acceso_denegado(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    sin_permiso: &str,
    cuerpo: Option<Value>,
) {
    let r = e.pedir(metodo.clone(), ruta, None, cuerpo.clone()).await;
    problema(&r, StatusCode::UNAUTHORIZED, "no_autenticado", None);
    let r = e.pedir(metodo, ruta, Some(sin_permiso), cuerpo).await;
    problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
}

fn id(cuerpo: &Value) -> &str {
    cuerpo["id"].as_str().expect("identificador")
}

fn importe(centimos: i64) -> Value {
    json!({ "centimos": centimos, "moneda": "EUR" })
}

fn articulo(e: &Entorno, sufijo: &str) -> Value {
    json!({
        "nombre": format!("{}{sufijo}", e.prefijo),
        "fabricante": "Taller Ficticio",
        "precio_venta": importe(1250),
        "impuesto": "IVA21",
        "gestiona_stock": true,
        "origen_stock": "almacen_propio",
    })
}

fn direccion(e: &Entorno) -> Value {
    json!({
        "linea1": format!("{}calle", e.prefijo),
        "codigo_postal": "28001",
        "localidad": "Madrid",
        "provincia": "Madrid",
    })
}

async fn proveedor(e: &Entorno, token: &str) -> String {
    let alta = pedir(
        e,
        Method::POST,
        "/api/v1/terceros/proveedores",
        token,
        Some(json!({
            "razon_social": format!("{}proveedor", e.prefijo),
            "documento_fiscal": dni(73_221_001),
            "email": e.externo("proveedor"),
            "telefono": "910123456",
            "direccion": direccion(e),
        })),
        StatusCode::CREATED,
    )
    .await;
    id(&alta).to_owned()
}

async fn cliente(e: &Entorno, token: &str, sufijo: &str, numero: u32) -> String {
    let alta = pedir(
        e,
        Method::POST,
        "/api/v1/terceros/clientes",
        token,
        Some(json!({
            "tipo": "particular",
            "nombre": "Cliente ficticio",
            "apellidos": "De catálogo",
            "documento_fiscal": dni(numero),
            "email": e.externo(sufijo),
            "telefono": "910123456",
            "direccion": direccion(e),
        })),
        StatusCode::CREATED,
    )
    .await;
    id(&alta).to_owned()
}

fn vinculo(proveedor: &str) -> Value {
    json!({ "proveedor_id": proveedor, "precio_compra": importe(425) })
}

fn impuesto(e: &Entorno) -> Value {
    json!({
        "codigo": IMPUESTO,
        "nombre": format!("{}impuesto", e.prefijo),
        "porcentaje": 5.5,
        "vigente_desde": "2020-01-01",
    })
}

async fn ficha_nueva(e: &Entorno, token: &str, datos: Value) -> String {
    let alta = pedir(
        e,
        Method::POST,
        ARTICULOS,
        token,
        Some(datos),
        StatusCode::CREATED,
    )
    .await;
    format!("{ARTICULOS}/{}", id(&alta))
}

// T-CAT-D01
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf05_crud_de_articulos_y_problemas_rfc9457() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let mut datos = articulo(e, "crud");
        datos["codigo"] = json!("prueba-catalogo-crud");
        let ficha = ficha_nueva(e, &raiz, datos.clone()).await;
        let inicial = pedir(e, Method::GET, &ficha, &raiz, None, StatusCode::OK).await;
        assert_eq!(inicial["codigo"], "PRUEBA-CATALOGO-CRUD");
        assert_eq!(inicial["precio_venta"], importe(1250));

        for (campo, valor) in [("precio_venta", importe(-1)), ("impuesto", json!(""))] {
            let mut invalido = articulo(e, "invalido");
            invalido[campo] = valor;
            let r = e
                .pedir(Method::POST, ARTICULOS, Some(&raiz), Some(invalido))
                .await;
            problema(
                &r,
                StatusCode::UNPROCESSABLE_ENTITY,
                "validacion",
                Some(campo),
            );
        }
        let r = e
            .pedir(Method::POST, ARTICULOS, Some(&raiz), Some(datos))
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let r = e
            .pedir(
                Method::POST,
                &format!("{ficha}/eliminar"),
                Some(&raiz),
                None,
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        pedir(
            e,
            Method::PATCH,
            &ficha,
            &raiz,
            Some(json!({ "precio_venta": importe(1700) })),
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::DELETE,
            &ficha,
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let baja = pedir(e, Method::GET, &ficha, &raiz, None, StatusCode::OK).await;
        assert_eq!(baja["estado"], "baja");
        assert_eq!(baja["precio_venta"], importe(1700));
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/reactivar"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let alta = pedir(e, Method::GET, &ficha, &raiz, None, StatusCode::OK).await;
        assert_eq!(alta["estado"], "alta");
        pedir(
            e,
            Method::DELETE,
            &ficha,
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/eliminar"),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e.pedir(Method::GET, &ficha, Some(&raiz), None).await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
    })
    .await;
}

// T-CAT-D02
// [PROVISIONAL · PI-120] Se incluye el filtro de origen de la mercancía.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf114_todos_los_filtros_de_catalogo_se_combinan_y_paginan() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let proveedor = proveedor(e, &raiz).await;
        let mut esperados = Vec::new();
        for (sufijo, campo, valor) in [
            ("filtro-a", "", Value::Null),
            ("filtro-b", "", Value::Null),
            ("fuera-del-texto", "", Value::Null),
            ("filtro-baja", "", Value::Null),
            ("filtro-sin-proveedor", "", Value::Null),
            ("filtro-iva", "impuesto", json!("IVA10")),
            ("filtro-fabricante", "fabricante", json!("Otro fabricante")),
            ("filtro-minimo", "precio_venta", importe(999)),
            ("filtro-maximo", "precio_venta", importe(1501)),
            ("filtro-gestion", "gestiona_stock", json!(false)),
            ("filtro-origen", "origen_stock", json!("vendedor")),
        ] {
            let mut datos = articulo(e, sufijo);
            if !campo.is_empty() {
                datos[campo] = valor;
            }
            let ficha = ficha_nueva(e, &raiz, datos).await;
            if sufijo != "filtro-sin-proveedor" {
                pedir(
                    e,
                    Method::POST,
                    &format!("{ficha}/proveedores"),
                    &raiz,
                    Some(vinculo(&proveedor)),
                    StatusCode::CREATED,
                )
                .await;
            }
            if sufijo == "filtro-baja" {
                pedir(
                    e,
                    Method::DELETE,
                    &ficha,
                    &raiz,
                    None,
                    StatusCode::NO_CONTENT,
                )
                .await;
            }
            if matches!(sufijo, "filtro-a" | "filtro-b") {
                esperados.push(ficha.rsplit('/').next().expect("id").to_owned());
            }
        }
        let ruta = format!(
            "{ARTICULOS}?buscar={}filtro-&estado=alta&proveedor_id={proveedor}\
             &impuesto=IVA21&fabricante=Taller%20Ficticio&precio_desde=1000&precio_hasta=1500\
             &gestiona_stock=true&origen_stock=almacen_propio&tam=1",
            e.prefijo,
        );
        for (pagina, esperado) in [(1, &esperados[0]), (2, &esperados[1])] {
            let lista = pedir(
                e,
                Method::GET,
                &format!("{ruta}&pagina={pagina}"),
                &raiz,
                None,
                StatusCode::OK,
            )
            .await;
            assert_eq!(lista["total"], 2);
            assert_eq!(lista["pagina"], pagina);
            assert_eq!(lista["tam"], 1);
            let filas = lista["datos"].as_array().expect("página");
            assert_eq!(filas.len(), 1);
            assert_eq!(id(&filas[0]), esperado.as_str());
        }
        let lista = pedir(
            e,
            Method::GET,
            &format!("{ruta}&pagina=3"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(lista["total"], 2);
        assert_eq!(lista["datos"], json!([]));
        // Existencias reales (QA-20): ninguno tiene unidades en almacén.
        for (con, total) in [(true, 0), (false, 2)] {
            let lista = pedir(
                e,
                Method::GET,
                &format!("{ruta}&con_existencias={con}"),
                &raiz,
                None,
                StatusCode::OK,
            )
            .await;
            assert_eq!(lista["total"], total, "con_existencias={con}");
        }
    })
    .await;
}

// T-CAT-D03
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pi104_alta_consulta_y_cambio_de_vigencia_del_impuesto() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, contabilidad) = sesion(e, &raiz, "CONTABILIDAD", "CONT").await;
        let datos = impuesto(e);
        let mut invalido = datos.clone();
        invalido["porcentaje"] = json!(100.01);
        let r = e
            .pedir(Method::POST, IMPUESTOS, Some(&contabilidad), Some(invalido))
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("porcentaje"),
        );
        let alta = pedir(
            e,
            Method::POST,
            IMPUESTOS,
            &contabilidad,
            Some(datos.clone()),
            StatusCode::CREATED,
        )
        .await;
        let id_impuesto = id(&alta);
        let r = e
            .pedir(Method::POST, IMPUESTOS, Some(&contabilidad), Some(datos))
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let vigentes = format!("{IMPUESTOS}?vigentes=true");
        let lista = pedir(
            e,
            Method::GET,
            &vigentes,
            &contabilidad,
            None,
            StatusCode::OK,
        )
        .await;
        let creado = lista
            .as_array()
            .expect("tipos vigentes")
            .iter()
            .find(|fila| id(fila) == id_impuesto)
            .expect("tipo recién creado");
        assert_eq!(creado["codigo"], IMPUESTO);
        assert_eq!(creado["porcentaje"], 5.5);
        let ficha = format!("{IMPUESTOS}/{id_impuesto}");
        let nombre = "Tipo ficticio cerrado";
        pedir(
            e,
            Method::PATCH,
            &ficha,
            &contabilidad,
            Some(json!({ "nombre": nombre, "vigente_hasta": "2020-12-31" })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let lista = pedir(
            e,
            Method::GET,
            IMPUESTOS,
            &contabilidad,
            None,
            StatusCode::OK,
        )
        .await;
        let cerrado = lista
            .as_array()
            .expect("todos los tipos")
            .iter()
            .find(|fila| id(fila) == id_impuesto)
            .expect("tipo cerrado");
        assert_eq!(cerrado["nombre"], nombre);
        assert_eq!(cerrado["porcentaje"], 5.5);
        assert_eq!(cerrado["vigente_hasta"], "2020-12-31");
        assert_eq!(cerrado["vigente"], false);
        let lista = pedir(
            e,
            Method::GET,
            &vigentes,
            &contabilidad,
            None,
            StatusCode::OK,
        )
        .await;
        assert!(
            lista
                .as_array()
                .expect("tipos vigentes")
                .iter()
                .all(|fila| id(fila) != id_impuesto)
        );
        let r = e
            .pedir(
                Method::PATCH,
                &format!("{IMPUESTOS}/{}", u64::MAX),
                Some(&contabilidad),
                Some(json!({ "nombre": nombre })),
            )
            .await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
    })
    .await;
}

// T-CAT-E01
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf05_compras_edita_y_ventas_y_almacen_solo_consultan() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, compras) = sesion(e, &raiz, "COMPRAS", "COMP").await;
        let (_, ventas) = sesion(e, &raiz, "VENTAS", "VENT").await;
        let (_, almacen) = sesion(e, &raiz, "ALMACEN", "ALM").await;
        let (_, repartidor) = sesion(e, &raiz, "REPARTIDOR", "LOG").await;
        let (_, admin) = sesion(e, &raiz, "ADMIN", "ADM").await;
        let proveedor = proveedor(e, &compras).await;
        let ficha = ficha_nueva(e, &compras, articulo(e, "permisos")).await;
        let proveedores = format!("{ficha}/proveedores");
        let relacion = format!("{proveedores}/{proveedor}");
        let reactivar = format!("{ficha}/reactivar");
        let eliminar = format!("{ficha}/eliminar");
        pedir(
            e,
            Method::POST,
            &proveedores,
            &compras,
            Some(vinculo(&proveedor)),
            StatusCode::CREATED,
        )
        .await;

        for ruta in [ARTICULOS, ficha.as_str()] {
            acceso_denegado(e, Method::GET, ruta, &repartidor, None).await;
            for autorizado in [&compras, &ventas, &almacen] {
                pedir(e, Method::GET, ruta, autorizado, None, StatusCode::OK).await;
            }
        }
        let cambio = json!({ "precio_venta": importe(1600) });
        let cambio_proveedor = json!({ "precio_compra": importe(500) });
        for (metodo, ruta, cuerpo) in [
            (Method::POST, ARTICULOS, Some(articulo(e, "denegado"))),
            (Method::PATCH, ficha.as_str(), Some(cambio.clone())),
            (Method::DELETE, ficha.as_str(), None),
            (Method::POST, reactivar.as_str(), None),
            (Method::POST, eliminar.as_str(), None),
            (
                Method::POST,
                proveedores.as_str(),
                Some(vinculo(&proveedor)),
            ),
            (
                Method::PATCH,
                relacion.as_str(),
                Some(cambio_proveedor.clone()),
            ),
            (Method::DELETE, relacion.as_str(), None),
        ] {
            acceso_denegado(e, metodo.clone(), ruta, &ventas, cuerpo.clone()).await;
            let r = e.pedir(metodo, ruta, Some(&almacen), cuerpo).await;
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        }
        pedir(
            e,
            Method::PATCH,
            &ficha,
            &compras,
            Some(cambio),
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::PATCH,
            &relacion,
            &compras,
            Some(cambio_proveedor),
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::DELETE,
            &relacion,
            &compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::DELETE,
            &ficha,
            &compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::POST,
            &reactivar,
            &compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::DELETE,
            &ficha,
            &compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e.pedir(Method::POST, &eliminar, Some(&compras), None).await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        pedir(
            e,
            Method::POST,
            &eliminar,
            &admin,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
    })
    .await;
}

// T-CAT-E02
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf05_el_precio_de_compra_exige_permiso_de_compras() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, compras) = sesion(e, &raiz, "COMPRAS", "COMP").await;
        let (_, ventas) = sesion(e, &raiz, "VENTAS", "VENT").await;
        let (_, almacen) = sesion(e, &raiz, "ALMACEN", "ALM").await;
        let proveedor = proveedor(e, &compras).await;
        let ficha = ficha_nueva(e, &compras, articulo(e, "precio-compra")).await;
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/proveedores"),
            &compras,
            Some(vinculo(&proveedor)),
            StatusCode::CREATED,
        )
        .await;
        let lectura = pedir(e, Method::GET, &ficha, &compras, None, StatusCode::OK).await;
        assert_eq!(lectura["proveedores"][0]["precio_compra"], importe(425));
        for token in [&ventas, &almacen] {
            let lectura = pedir(e, Method::GET, &ficha, token, None, StatusCode::OK).await;
            assert_eq!(lectura["proveedores"][0]["proveedor_id"], proveedor);
            assert!(lectura["proveedores"][0]["precio_compra"].is_null());
        }
    })
    .await;
}

// T-CAT-E03
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p07_solo_los_roles_autorizados_gestionan_impuestos() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, compras) = sesion(e, &raiz, "COMPRAS", "COMP").await;
        let (_, repartidor) = sesion(e, &raiz, "REPARTIDOR", "LOG").await;
        let (_, admin) = sesion(e, &raiz, "ADMIN", "ADM").await;
        let (_, contabilidad) = sesion(e, &raiz, "CONTABILIDAD", "CONT").await;
        let (_, jefe_cont) = sesion(e, &raiz, "JEFE_DEPTO", "CONT").await;
        let (_, jefe_alm) = sesion(e, &raiz, "JEFE_DEPTO", "ALM").await;
        acceso_denegado(e, Method::GET, IMPUESTOS, &repartidor, None).await;
        pedir(e, Method::GET, IMPUESTOS, &compras, None, StatusCode::OK).await;
        let datos = impuesto(e);
        acceso_denegado(e, Method::POST, IMPUESTOS, &compras, Some(datos.clone())).await;
        let r = e
            .pedir(
                Method::POST,
                IMPUESTOS,
                Some(&jefe_alm),
                Some(datos.clone()),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        let alta = pedir(
            e,
            Method::POST,
            IMPUESTOS,
            &admin,
            Some(datos),
            StatusCode::CREATED,
        )
        .await;
        let ficha = format!("{IMPUESTOS}/{}", id(&alta));
        let cambio = json!({ "nombre": "Tipo ficticio revisado" });
        acceso_denegado(e, Method::PATCH, &ficha, &compras, Some(cambio.clone())).await;
        let r = e
            .pedir(Method::PATCH, &ficha, Some(&jefe_alm), Some(cambio.clone()))
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        pedir(
            e,
            Method::PATCH,
            &ficha,
            &jefe_cont,
            Some(cambio),
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::PATCH,
            &ficha,
            &contabilidad,
            Some(json!({ "nombre": "Tipo ficticio validado" })),
            StatusCode::NO_CONTENT,
        )
        .await;
    })
    .await;
}

// T-CAT-F01
// [PROVISIONAL · PI-112] Auditoría de actividad de trabajadores.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf106_la_auditoria_registra_el_precio_anterior_y_el_nuevo() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (actor, compras) = sesion(e, &raiz, "COMPRAS", "COMP").await;
        let ficha = ficha_nueva(e, &compras, articulo(e, "auditoria")).await;
        pedir(
            e,
            Method::PATCH,
            &ficha,
            &compras,
            Some(json!({ "precio_venta": importe(1695) })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let id_articulo = ficha.rsplit('/').next().expect("id");
        let ruta = format!(
            "/api/v1/ident/auditoria?modulo=catalogo&entidad=catalogo_articulo\
             &entidad_id={id_articulo}&resultado=ok&accion=modificacion"
        );
        let auditoria = pedir(e, Method::GET, &ruta, &raiz, None, StatusCode::OK).await;
        let apuntes = auditoria["datos"].as_array().expect("apuntes");
        assert_eq!(apuntes.len(), 1);
        let apunte = &apuntes[0];
        assert_eq!(apunte["accion"], "modificacion");
        assert_eq!(apunte["entidad_id"], id_articulo);
        assert_eq!(apunte["usuario"]["id"], actor);
        assert_eq!(apunte["valores_antes"]["precio_venta_cent"], 1250);
        assert_eq!(apunte["valores_despues"]["precio_venta_cent"], 1695);
        assert_eq!(apunte["valores_antes"]["moneda"], "EUR");
        assert_eq!(apunte["valores_despues"]["moneda"], "EUR");
    })
    .await;
}

// T-CAT-C03
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf08_eliminar_un_articulo_de_un_pedido_devuelve_conflicto() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, "cliente-pedido", 73_221_002).await;
        let ficha = ficha_nueva(e, &raiz, articulo(e, "pedido")).await;
        let articulo_id = ficha.rsplit('/').next().expect("id");
        pedir(
            e,
            Method::POST,
            PEDIDOS,
            &raiz,
            Some(json!({
                "cliente_id": cliente,
                "canal": "telefono",
                "lineas": [{ "articulo_id": articulo_id, "cantidad": 1 }],
            })),
            StatusCode::CREATED,
        )
        .await;
        pedir(
            e,
            Method::DELETE,
            &ficha,
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e
            .pedir(
                Method::POST,
                &format!("{ficha}/eliminar"),
                Some(&raiz),
                None,
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let baja = pedir(e, Method::GET, &ficha, &raiz, None, StatusCode::OK).await;
        assert_eq!(baja["estado"], "baja");
    })
    .await;
}

// T-CAT-C01
// [PROPUESTA · RL2] Marketplace crea un pedido comercial y copia el precio y el impuesto.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rn22_el_pedido_del_marketplace_conserva_el_precio_y_el_impuesto_copiados() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, "cliente-marketplace", 73_221_003).await;
        let correo = e.interno("comprador");
        let usuario = e.alta(&raiz, &correo, "cliente", "CLIENTE", None).await;
        let token = e.entrar(&correo).await;
        // PI-68: se prepara el vínculo de la ficha con la cuenta del portal.
        sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
            .bind(usuario.parse::<u64>().expect("id de la cuenta"))
            .bind(cliente.parse::<u64>().expect("id del cliente"))
            .execute(&e.pool)
            .await
            .expect("vincular cliente de prueba");

        let ficha = ficha_nueva(e, &raiz, articulo(e, "marketplace")).await;
        let articulo_id = ficha.rsplit('/').next().expect("id");
        let almacen = pedir(
            e,
            Method::POST,
            "/api/v1/almacen/almacenes",
            &raiz,
            Some(json!({ "codigo": ALMACEN, "nombre": ALMACEN, "direccion": direccion(e) })),
            StatusCode::CREATED,
        )
        .await;
        pedir(
            e,
            Method::POST,
            "/api/v1/almacen/movimientos",
            &raiz,
            Some(json!({
                "articulo_id": articulo_id,
                "almacen_id": id(&almacen),
                "tipo": "entrada",
                "cantidad": 7,
            })),
            StatusCode::CREATED,
        )
        .await;
        let compra = pedir(
            e,
            Method::POST,
            "/api/v1/marketplace/compras",
            &token,
            Some(json!({ "lineas": [{ "articulo_id": articulo_id, "cantidad": 2 }] })),
            StatusCode::CREATED,
        )
        .await;
        let pedido_id = compra["pedido_id"].as_str().expect("id del pedido");
        let ruta = format!("{PEDIDOS}/{pedido_id}");
        let antes = pedir(e, Method::GET, &ruta, &raiz, None, StatusCode::OK).await;
        assert_eq!(antes["canal"], "marketplace");
        let lineas = antes["lineas"].as_array().expect("líneas");
        assert_eq!(lineas.len(), 1);
        assert_eq!(lineas[0]["articulo_id"], articulo_id);
        assert_eq!(lineas[0]["precio_unitario"], importe(1250));
        assert_eq!(lineas[0]["porcentaje_impuesto"], 21.0);
        pedir(
            e,
            Method::PATCH,
            &ficha,
            &raiz,
            Some(json!({ "precio_venta": importe(2500), "impuesto": "IVA10" })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let actual = pedir(e, Method::GET, &ficha, &raiz, None, StatusCode::OK).await;
        assert_eq!(actual["precio_venta"], importe(2500));
        assert_eq!(actual["impuesto"], "IVA10");
        let despues = pedir(e, Method::GET, &ruta, &raiz, None, StatusCode::OK).await;
        assert_eq!(despues["lineas"], antes["lineas"]);
    })
    .await;
}
