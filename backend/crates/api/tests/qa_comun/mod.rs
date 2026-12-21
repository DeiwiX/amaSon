//! Utilidades compartidas por las pruebas de QA (`qa_*_real.rs`).
//!
//! Montan la API con todos los módulos que hay hoy (ident, docs, terceros, puntos, correo, notif,
//! catálogo, pedidos, almacén y envíos) sobre la BD de `AMASON_BD_URL_PRUEBAS`. Cada prueba usa su propio
//! prefijo en los correos (`prueba-qa-<tema>-…`) y lo borra al empezar y al terminar. Datos
//! ficticios (RF-06).

#![allow(dead_code)]

use std::sync::Arc;

use api::estado::{EstadoApp, InfoModulo};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use ident::ModuloIdent;
use ident::servicio::ServicioIdent;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::eventos::BusEventos;
use nucleo::registro::RegistroModulos;
use serde_json::{Value, json};
use sqlx::MySqlPool;
use tower::ServiceExt;

pub const CLAVE_INICIAL: &str = "clave-inicial-de-prueba";
pub const CLAVE_NUEVA: &str = "otra-clave-bastante-larga";
pub const MODULOS: [&str; 16] = [
    "ident",
    "docs",
    "terceros",
    "puntos",
    "correo",
    "notif",
    "catalogo",
    "pedidos",
    "almacen",
    "envios",
    "marketplace",
    "rrhh",
    "flota",
    "facturacion",
    "reparto",
    "compras",
];

/// BD de pruebas y API montada. `None` si no hay `AMASON_BD_URL_PRUEBAS`.
pub struct Entorno {
    pub pool: MySqlPool,
    pub app: Router,
    /// Prefijo de los datos de esta prueba, por ejemplo `prueba-qa-permisos-`.
    pub prefijo: String,
    /// Prefijo de los roles que cree la prueba, por ejemplo `PRUEBA_QA_PERMISOS_`.
    pub prefijo_rol: String,
}

pub async fn preparar(tema: &str) -> Option<Entorno> {
    // Sin límite de peticiones: las pruebas entran muchas veces seguidas.
    preparar_con_limites(tema, api::LimitesPeticiones::sin_limite()).await
}

/// Como [`preparar`], con los límites de peticiones indicados (QA-01, QA-02).
pub async fn preparar_con_limites(tema: &str, limites: api::LimitesPeticiones) -> Option<Entorno> {
    preparar_completo(tema, limites, None).await
}

/// Como [`preparar`], con el correo interno de la aplicación entregado por el SMTP propio
/// (`correo::interna`).
pub async fn preparar_con_entrega(
    tema: &str,
    entrega: Arc<correo::interna::EntregaInterna>,
) -> Option<Entorno> {
    preparar_completo(tema, api::LimitesPeticiones::sin_limite(), Some(entrega)).await
}

async fn preparar_completo(
    tema: &str,
    limites: api::LimitesPeticiones,
    correo_interno: Option<Arc<correo::interna::EntregaInterna>>,
) -> Option<Entorno> {
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return None;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 3,
        segundos_espera: 5,
    })
    .expect("pool");
    let mut registro = RegistroModulos::new();
    registro.registrar(ModuloIdent).expect("ident");
    registro.registrar(docs::ModuloDocs).expect("docs");
    registro
        .registrar(terceros::ModuloTerceros)
        .expect("terceros");
    registro.registrar(puntos::ModuloPuntos).expect("puntos");
    registro.registrar(correo::ModuloCorreo).expect("correo");
    registro.registrar(notif::ModuloNotif).expect("notif");
    registro
        .registrar(catalogo::ModuloCatalogo)
        .expect("catalogo");
    registro.registrar(pedidos::ModuloPedidos).expect("pedidos");
    registro.registrar(almacen::ModuloAlmacen).expect("almacen");
    registro.registrar(envios::ModuloEnvios).expect("envios");
    registro
        .registrar(facturacion::ModuloFacturacion)
        .expect("facturacion");
    registro
        .registrar(marketplace::ModuloMarketplace)
        .expect("marketplace");
    registro.registrar(rrhh::ModuloRrhh).expect("rrhh");
    registro.registrar(flota::ModuloFlota).expect("flota");
    registro.registrar(reparto::ModuloReparto).expect("reparto");
    registro.registrar(compras::ModuloCompras).expect("compras");
    let activos = registro
        .resolver(&MODULOS.map(str::to_string))
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    let app = api::router_completo(
        EstadoApp {
            pool: pool.clone(),
            eventos: BusEventos::new(8),
            modulos: Arc::new(
                MODULOS
                    .iter()
                    .map(|c| InfoModulo {
                        codigo: (*c).into(),
                        nombre: (*c).into(),
                        version: "0.1.0".into(),
                    })
                    .collect(),
            ),
            cookies_seguras: true,
            correo_publico: None,
            correo_interno,
        },
        limites,
        // Como el servidor: con las rutas de la versión nueva de la app de escritorio (ADR-0019).
        Some(version_escritorio_ficticia(tema)),
    );
    let entorno = Entorno {
        pool,
        app,
        prefijo: format!("prueba-qa-{tema}-"),
        prefijo_rol: format!("PRUEBA_QA_{}_", tema.to_uppercase()),
    };
    entorno.limpiar().await;
    Some(entorno)
}

/// Directorio de actualizaciones con una versión ficticia publicada, para que
/// `/api/v1/app/escritorio` y su instalador respondan como en el servidor (ADR-0019).
fn version_escritorio_ficticia(tema: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "amason-qa-actualizaciones-{tema}-{}",
        std::process::id()
    ));
    let escritorio = dir.join("escritorio");
    std::fs::create_dir_all(&escritorio).expect("directorio de actualizaciones");
    std::fs::write(
        escritorio.join("actual.json"),
        r#"{"version":"0.1.1","commit":"0000000","fecha":"2026-12-16T00:00:00Z","instalador":"amaSon-conectado_0.1.1_x64-setup.exe","firma":"ZmljdGljaWE="}"#,
    )
    .expect("actual.json");
    std::fs::write(
        escritorio.join("amaSon-conectado_0.1.1_x64-setup.exe"),
        b"MZ",
    )
    .expect("instalador");
    dir
}

impl Entorno {
    /// Correo interno ficticio con el prefijo de la prueba.
    pub fn interno(&self, nombre: &str) -> String {
        format!("{}{nombre}@amason.example", self.prefijo)
    }

    /// Correo externo ficticio con el prefijo de la prueba.
    pub fn externo(&self, nombre: &str) -> String {
        format!("{}{nombre}@externo.example", self.prefijo)
    }

    /// Borra las facturas, albaranes, cobros y reclamaciones de los clientes de la prueba. Va
    /// antes de borrar sus pedidos o sus clientes: la facturación apunta a ellos.
    pub async fn limpiar_facturacion(&self) {
        let externo = format!("{}%@externo.example", self.prefijo);
        for sql in [
            // Facturas guardadas en «Mis documentos» y las carpetas de la zona del cliente
            // (RF-150); las versiones se borran en cascada.
            "DELETE d FROM docs_documento d JOIN docs_carpeta c ON c.id = d.carpeta_id \
             WHERE c.zona IN ('facturas', 'publica', 'privada') \
             AND c.cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
            "DELETE FROM docs_carpeta WHERE zona IN ('facturas', 'publica', 'privada') \
             AND cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
            "DELETE FROM docs_carpeta WHERE zona = 'cliente' \
             AND cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
            // Primero los reembolsos: apuntan al cobro original.
            "DELETE FROM facturacion_pago WHERE pago_original_id IS NOT NULL \
             AND cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
            "DELETE FROM facturacion_pago \
             WHERE cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
            "DELETE FROM facturacion_reclamacion \
             WHERE cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
            "DELETE l FROM facturacion_factura_linea l \
             JOIN facturacion_factura f ON f.id = l.factura_id \
             WHERE f.cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
            "DELETE a FROM facturacion_albaran a JOIN pedidos_pedido p ON p.id = a.pedido_id \
             WHERE p.cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
            // Las rectificativas antes que las facturas que rectifican.
            "DELETE FROM facturacion_factura WHERE rectifica_id IS NOT NULL \
             AND cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
            "DELETE FROM facturacion_factura \
             WHERE cliente_id IN (SELECT id FROM terceros_cliente WHERE email LIKE ?)",
        ] {
            sqlx::query(sql)
                .bind(&externo)
                .execute(&self.pool)
                .await
                .expect("limpieza de facturación");
        }
    }

    /// Borra todo lo que la prueba haya creado con su prefijo.
    pub async fn limpiar(&self) {
        self.limpiar_facturacion().await;
        let interno = format!("{}%@amason.example", self.prefijo);
        let externo = format!("{}%@externo.example", self.prefijo);
        let rol = format!("{}%", self.prefijo_rol.replace('_', "\\_"));
        for (sql, patron) in [
            // Pedidos de compra de los usuarios de prueba (sus líneas se borran en cascada).
            (
                "DELETE c FROM compras_pedido c JOIN ident_usuario u ON u.id = c.creado_por \
                 WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            // Órdenes de envío de los usuarios de prueba (solo inserción en la aplicación; aquí
            // se borran porque son datos ficticios de la prueba).
            (
                "DELETE a FROM marketplace_aviso_logistica a JOIN envios_orden o \
                 ON o.codigo = a.orden_codigo JOIN ident_usuario u ON u.id = o.creado_por \
                 WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE a FROM envios_aviso a JOIN envios_orden o ON o.id = a.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE r FROM envios_orden_recogida r JOIN envios_orden o ON o.id = r.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            // Lo que el reparto haya hecho con esas órdenes (rutas, paradas e intentos).
            (
                "DELETE i FROM reparto_intento i JOIN envios_paquete q ON q.id = i.paquete_id \
                 JOIN envios_envio e ON e.id = q.envio_id \
                 JOIN envios_orden o ON o.id = e.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE pp FROM reparto_parada_paquete pp JOIN envios_paquete q ON q.id = pp.paquete_id \
                 JOIN envios_envio e ON e.id = q.envio_id \
                 JOIN envios_orden o ON o.id = e.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE d FROM reparto_decision d JOIN envios_orden o ON o.id = d.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE a FROM reparto_alerta a JOIN reparto_parada p ON p.ruta_id = a.ruta_id \
                 JOIN envios_orden o ON o.id = p.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE x FROM reparto_posicion x JOIN reparto_parada p ON p.ruta_id = x.ruta_id \
                 JOIN envios_orden o ON o.id = p.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE r FROM reparto_ruta r JOIN reparto_parada p ON p.ruta_id = r.id \
                 JOIN envios_orden o ON o.id = p.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE x FROM envios_evento x JOIN envios_paquete q ON q.id = x.paquete_id \
                 JOIN envios_envio e ON e.id = q.envio_id \
                 JOIN envios_orden o ON o.id = e.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE x FROM envios_cancelacion x JOIN envios_envio e ON e.id = x.envio_id \
                 JOIN envios_orden o ON o.id = e.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE x FROM envios_paquete x JOIN envios_envio e ON e.id = x.envio_id \
                 JOIN envios_orden o ON o.id = e.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE e FROM envios_envio e \
                 JOIN envios_orden o ON o.id = e.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE ev FROM envios_orden_evento ev JOIN envios_orden o ON o.id = ev.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            // Quién recogió en un punto de recogida (RF-64, PI-48).
            (
                "DELETE x FROM envios_entrega_punto x JOIN envios_orden o ON o.id = x.orden_id \
                 JOIN ident_usuario u ON u.id = o.creado_por WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            // Primero las devoluciones: apuntan a su orden de entrega.
            (
                "DELETE o FROM envios_orden o JOIN ident_usuario u ON u.id = o.creado_por \
                 WHERE o.tipo = 'devolucion' AND u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE o FROM envios_orden o JOIN ident_usuario u ON u.id = o.creado_por \
                 WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE FROM terceros_solicitud WHERE email LIKE ?",
                externo.as_str(),
            ),
            // Claves de la API para empresas de los clientes de prueba (RF-147).
            (
                "DELETE k FROM envios_credencial_api k JOIN terceros_cliente c \
                 ON c.id = k.cliente_id WHERE c.email LIKE ?",
                externo.as_str(),
            ),
            (
                "DELETE cd FROM terceros_cliente_direccion cd \
                 JOIN terceros_cliente c ON c.id = cd.cliente_id WHERE c.email LIKE ?",
                externo.as_str(),
            ),
            (
                "DELETE FROM terceros_cliente WHERE email LIKE ?",
                externo.as_str(),
            ),
            (
                "DELETE FROM terceros_proveedor WHERE email LIKE ?",
                externo.as_str(),
            ),
            (
                "DELETE d FROM terceros_direccion d \
                 LEFT JOIN terceros_cliente_direccion cd ON cd.direccion_id = d.id \
                 LEFT JOIN terceros_proveedor p ON p.direccion_id = d.id \
                 WHERE cd.id IS NULL AND p.id IS NULL AND d.linea1 LIKE ?",
                "Calle QA %",
            ),
            (
                "DELETE m FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
                 JOIN ident_usuario u ON u.id = b.usuario_id WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE b FROM correo_buzon b JOIN ident_usuario u ON u.id = b.usuario_id \
                 WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE n FROM notif_notificacion n JOIN ident_usuario u ON u.id = n.usuario_id \
                 WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE FROM notif_notificacion WHERE destino_externo LIKE ?",
                externo.as_str(),
            ),
            (
                "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
                 WHERE u.login LIKE ?",
                interno.as_str(),
            ),
            (
                "DELETE FROM ident_usuario WHERE login LIKE ?",
                interno.as_str(),
            ),
            ("DELETE FROM ident_rol WHERE codigo LIKE ?", rol.as_str()),
        ] {
            sqlx::query(sql)
                .bind(patron)
                .execute(&self.pool)
                .await
                .expect("limpieza");
        }
    }

    /// Da de alta un cliente particular ficticio y devuelve su id. `n` lo hace único.
    pub async fn cliente(&self, token: &str, nombre: &str, n: u32) -> String {
        let r = self
            .pedir(
                Method::POST,
                "/api/v1/terceros/clientes",
                Some(token),
                Some(json!({
                    "tipo": "particular",
                    "nombre": nombre,
                    "apellidos": "De Prueba",
                    "documento_fiscal": dni(70_000_000 + n),
                    "email": self.externo(&format!("cliente{n}")),
                    "telefono": format!("91000{n:04}"),
                    "direccion": {
                        "linea1": format!("Calle QA {n}"),
                        "codigo_postal": "28001",
                        "localidad": "Madrid",
                        "provincia": "Madrid",
                    },
                })),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::CREATED,
            "alta de cliente: {}",
            r.cuerpo
        );
        r.cuerpo["id"].as_str().expect("id").to_string()
    }

    /// Crea el superadministrador de la prueba, entra y devuelve su token.
    pub async fn raiz(&self) -> String {
        let correo = self.interno("root");
        ServicioIdent::new(self.pool.clone())
            .crear_primer_superadministrador(&correo, "Raíz de QA", CLAVE_INICIAL)
            .await
            .expect("superadministrador");
        self.entrar(&correo).await
    }

    /// Da de alta un usuario con un rol (y departamento, si lo lleva) y devuelve su id.
    pub async fn alta(
        &self,
        token: &str,
        correo: &str,
        tipo: &str,
        rol: &str,
        departamento: Option<&str>,
    ) -> String {
        let r = self
            .pedir(
                Method::POST,
                "/api/v1/ident/usuarios",
                Some(token),
                Some(json!({
                    "correo": correo,
                    "nombre_visible": format!("QA {rol}"),
                    "tipo": tipo,
                    "rol": rol,
                    "departamento": departamento,
                    "contrasena_inicial": CLAVE_INICIAL,
                })),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::CREATED,
            "alta de {correo}: {}",
            r.cuerpo
        );
        r.cuerpo["id"].as_str().expect("id").to_string()
    }

    /// Entra desde la aplicación, cambia la contraseña inicial y devuelve el token.
    ///
    /// Quita la bienvenida que deja ese primer cambio de contraseña, para que las pruebas que
    /// cuentan correos o avisos empiecen de cero; la bienvenida la prueba `bienvenida_real`
    /// con [`Entorno::entrar_con_bienvenida`].
    pub async fn entrar(&self, correo: &str) -> String {
        let token = self.entrar_con_bienvenida(correo).await;
        quitar_bienvenida(&self.pool, correo).await;
        token
    }

    /// Como [`Entorno::entrar`], sin quitar la bienvenida.
    pub async fn entrar_con_bienvenida(&self, correo: &str) -> String {
        let token = self.token(correo, CLAVE_INICIAL).await;
        let r = self
            .pedir(
                Method::POST,
                "/api/v1/ident/sesion/cambiar-contrasena",
                Some(&token),
                Some(
                    json!({ "contrasena_actual": CLAVE_INICIAL, "contrasena_nueva": CLAVE_NUEVA }),
                ),
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
        token
    }

    /// Inicia una sesión de aplicación y devuelve el token, sin cambiar la contraseña.
    pub async fn token(&self, correo: &str, clave: &str) -> String {
        let r = self.iniciar(correo, clave, "aplicacion").await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        r.cuerpo["token"].as_str().expect("token").to_string()
    }

    pub async fn iniciar(&self, correo: &str, clave: &str, tipo: &str) -> Respuesta {
        self.pedir(
            Method::POST,
            "/api/v1/ident/sesion",
            None,
            Some(json!({ "correo": correo, "contrasena": clave, "tipo": tipo })),
        )
        .await
    }

    pub async fn pedir(
        &self,
        metodo: Method,
        ruta: &str,
        token: Option<&str>,
        cuerpo: Option<Value>,
    ) -> Respuesta {
        // Como cualquier cliente HTTP real, con la cabecera Host.
        let mut peticion = Request::builder()
            .method(metodo)
            .uri(ruta)
            .header(header::HOST, "127.0.0.1:8080");
        if let Some(t) = token {
            peticion = peticion.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let peticion = match cuerpo {
            Some(v) => peticion
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(v.to_string())),
            None => peticion.body(Body::empty()),
        }
        .expect("petición");
        enviar(&self.app, peticion).await
    }
}

pub struct Respuesta {
    pub status: StatusCode,
    pub cabeceras: HeaderMap,
    pub cuerpo: Value,
}

impl Respuesta {
    pub fn tipo(&self) -> &str {
        self.cabeceras
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    }
}

pub async fn enviar(app: &Router, peticion: Request<Body>) -> Respuesta {
    let r = app.clone().oneshot(peticion).await.expect("respuesta");
    let status = r.status();
    let cabeceras = r.headers().clone();
    // 16 MiB: la exportación de la auditoría (CSV o PDF) de una BD de pruebas que se reutiliza
    // entre ejecuciones pasa con facilidad de 1 MiB.
    let bytes = to_bytes(r.into_body(), 1 << 24).await.expect("cuerpo");
    let cuerpo = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or(Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    Respuesta {
        status,
        cabeceras,
        cuerpo,
    }
}

/// Contrato OpenAPI generado (`backend/openapi/openapi.json`).
pub fn contrato() -> Value {
    let ruta = concat!(env!("CARGO_MANIFEST_DIR"), "/../../openapi/openapi.json");
    serde_json::from_str(&std::fs::read_to_string(ruta).expect("openapi.json")).expect("JSON")
}

/// Permiso que una operación del contrato declara en su resumen: «(permiso `x.y`)».
pub fn permiso_de(operacion: &Value) -> Option<String> {
    let texto = format!(
        "{} {}",
        operacion["summary"].as_str().unwrap_or_default(),
        operacion["description"].as_str().unwrap_or_default()
    );
    let inicio = texto.find("permiso `")? + "permiso `".len();
    let fin = texto[inicio..].find('`')?;
    Some(texto[inicio..inicio + fin].to_string())
}

/// DNI ficticio con su letra de control correcta.
pub fn dni(numero: u32) -> String {
    const LETRAS: &[u8] = b"TRWAGMYFPDXBNJZSQVHLCKE";
    format!("{numero:08}{}", LETRAS[(numero % 23) as usize] as char)
}

/// Borra el correo y el aviso de bienvenida de un usuario (ver [`Entorno::entrar`]).
pub async fn quitar_bienvenida(pool: &MySqlPool, login: &str) {
    for sql in [
        "DELETE m FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         JOIN ident_usuario u ON u.id = b.usuario_id \
         WHERE u.login = ? AND m.message_id LIKE '<bienvenida-%'",
        "DELETE n FROM notif_notificacion n JOIN ident_usuario u ON u.id = n.usuario_id \
         WHERE u.login = ? AND n.evento = 'ident.bienvenida'",
    ] {
        sqlx::query(sql)
            .bind(login)
            .execute(pool)
            .await
            .expect("quitar la bienvenida");
    }
}
