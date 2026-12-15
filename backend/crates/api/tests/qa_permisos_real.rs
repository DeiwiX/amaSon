//! QA · Control de acceso de principio a fin, contra una MariaDB real.
//!
//! Comprueba que el servidor aplica la matriz de permisos aprobada (PI-67) en todas las rutas del
//! contrato, y las reglas del §8.1 que no salen de la matriz: efecto inmediato (P-21), roles con
//! fecha de fin (P-19), límites del administrador (P-07) y altas de los jefes (P-12).
//! Requisitos: RNF-05, RF-14, RF-16, RN-17 y ADR-0011.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use std::collections::{BTreeMap, BTreeSet};

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, contrato, permiso_de, preparar};
use serde_json::json;

/// Rol, tipo de usuario y departamento con que se da de alta a cada perfil de la matriz.
const PERFILES: [(&str, &str, Option<&str>); 11] = [
    ("ADMIN", "interno", Some("ADM")),
    ("ADMINISTRATIVO", "interno", Some("ADM")),
    ("JEFE_DEPTO", "interno", Some("VENT")),
    ("COMPRAS", "interno", Some("COMP")),
    ("VENTAS", "interno", Some("VENT")),
    ("CONTABILIDAD", "interno", Some("CONT")),
    ("LOGISTICA", "interno", Some("LOG")),
    ("ALMACEN", "interno", Some("ALM")),
    ("REPARTIDOR", "interno", Some("LOG")),
    ("CLIENTE", "cliente", None),
    ("COMERCIO", "comercio", None),
];

/// Columna de la matriz que corresponde a cada rol.
const COLUMNAS: [(&str, &str); 11] = [
    ("Administrador", "ADMIN"),
    ("Administrativo", "ADMINISTRATIVO"),
    ("Jefe de departamento", "JEFE_DEPTO"),
    ("Compras", "COMPRAS"),
    ("Ventas", "VENTAS"),
    ("Contabilidad", "CONTABILIDAD"),
    ("Logística", "LOGISTICA"),
    ("Almacén", "ALMACEN"),
    ("Repartidor", "REPARTIDOR"),
    ("Cliente", "CLIENTE"),
    ("Comercio", "COMERCIO"),
];

/// Filas de la matriz de módulos que ya existen pero cuyos casos de uso aún no han llegado, así
/// que sus permisos todavía no se siembran. `envios` solo tiene, por ahora, las órdenes de envío
/// del Marketplace (HU-17, [PROPUESTA · RL2]); el resto de sus filas llega con sus casos de uso.
const PENDIENTES: &[&str] = &[
    "envios.envios_ver",
    "envios.envios_crear",
    "envios.envios_modificar",
    "envios.envios_dar_baja",
    "envios.envios_eliminar",
    "envios.tarifas_gestionar",
    "envios.devoluciones_gestionar",
    "envios.incidencias_gestionar",
    "envios.mis_envios_ver",
    "envios.mis_envios_cancelar_devolver",
];

/// Concesiones sembradas: (rol, permiso) → ámbitos y departamentos.
type Concesiones = BTreeMap<(String, String), Vec<(String, Option<String>)>>;

async fn concesiones(e: &Entorno) -> Concesiones {
    let filas: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT r.codigo, p.codigo, rp.ambito, d.codigo FROM ident_rol_permiso rp \
         JOIN ident_rol r ON r.id = rp.rol_id JOIN ident_permiso p ON p.id = rp.permiso_id \
         LEFT JOIN ident_departamento d ON d.id = rp.departamento_id",
    )
    .fetch_all(&e.pool)
    .await
    .expect("concesiones");
    let mut mapa = Concesiones::new();
    for (rol, permiso, ambito, departamento) in filas {
        mapa.entry((rol, permiso))
            .or_default()
            .push((ambito, departamento));
    }
    mapa
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn el_servidor_aplica_la_matriz_de_permisos() {
    let Some(e) = preparar("permisos").await else {
        return;
    };
    let concedidas = concesiones(&e).await;

    // --- 1. Lo sembrado en BD es lo que dice la matriz aprobada (PI-67), en los módulos que
    //        existen hoy. Una fila vacía es «sin permiso»; «Su dpto.» y «Lo suyo», ámbito propio;
    //        «Todos», ámbito todos; «Solo X y Y», ámbito todos en esos departamentos.
    let csv = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/requisitos/permisos/matriz-permisos.csv"
    ))
    .expect("matriz-permisos.csv");
    let mut lineas = csv.trim_start_matches('\u{feff}').lines();
    let cabecera: Vec<&str> = lineas.next().expect("cabecera").split(';').collect();
    let columna = |nombre: &str| cabecera.iter().position(|c| *c == nombre).expect(nombre);
    let mut diferencias = Vec::new();
    for linea in lineas {
        let campos: Vec<&str> = linea.split(';').collect();
        let permiso = campos[1];
        let modulo = permiso.split('.').next().unwrap_or_default();
        if !qa_comun::MODULOS.contains(&modulo) || PENDIENTES.contains(&permiso) {
            continue;
        }
        let sensible_bd: Option<(bool,)> =
            sqlx::query_as("SELECT sensible FROM ident_permiso WHERE codigo = ?")
                .bind(permiso)
                .fetch_optional(&e.pool)
                .await
                .expect("permiso");
        let Some((sensible_bd,)) = sensible_bd else {
            diferencias.push(format!("{permiso}: está en la matriz y no en la BD"));
            continue;
        };
        if sensible_bd != (campos[columna("Sensible")] == "Sí") {
            diferencias.push(format!("{permiso}: marca de sensible distinta"));
        }
        for (nombre, rol) in COLUMNAS {
            let valor = campos[columna(nombre)].trim();
            let mut esperado: BTreeSet<(String, Option<String>)> = BTreeSet::new();
            match valor {
                "" => {}
                "Todos" => {
                    esperado.insert(("todos".into(), None));
                }
                "Su dpto." | "Lo suyo" => {
                    esperado.insert(("propio".into(), None));
                }
                otro if otro.starts_with("Solo ") => {
                    for d in otro.trim_start_matches("Solo ").split(" y ") {
                        esperado.insert(("todos".into(), Some(d.trim().into())));
                    }
                }
                otro => diferencias.push(format!("{permiso}/{rol}: valor desconocido «{otro}»")),
            }
            let obtenido: BTreeSet<(String, Option<String>)> = concedidas
                .get(&(rol.to_string(), permiso.to_string()))
                .map(|v| v.iter().cloned().collect())
                .unwrap_or_default();
            if esperado != obtenido {
                diferencias.push(format!(
                    "{permiso}/{rol}: matriz «{valor}», BD {obtenido:?}"
                ));
            }
        }
    }
    assert!(
        diferencias.is_empty(),
        "la BD no coincide con la matriz:\n{}",
        diferencias.join("\n")
    );

    // --- 2. Toda ruta protegida responde 401 sin sesión, con formato de problema; las públicas,
    //        no (ADR-0010).
    let contrato = contrato();
    let mut sin_401 = Vec::new();
    for (ruta, operaciones) in contrato["paths"].as_object().expect("paths") {
        for (metodo, operacion) in operaciones.as_object().expect("operaciones") {
            let concreta = ruta
                .replace("{id}", "1")
                .replace("{codigo}", "VENTAS")
                .replace("{clave}", "docs.papelera_dias")
                .replace("{concesion_id}", "1")
                .replace("{asignacion_id}", "1");
            let metodo = Method::from_bytes(metodo.to_uppercase().as_bytes()).expect("método");
            let cuerpo = matches!(metodo, Method::POST | Method::PATCH).then(|| json!({}));
            let r = e.pedir(metodo.clone(), &concreta, None, cuerpo).await;
            // Cerrar sesión no falla si no la hay: el contrato solo declara el 204.
            let protegida =
                operacion.get("security").is_some() && operacion["responses"].get("401").is_some();
            if protegida
                && (r.status != StatusCode::UNAUTHORIZED || r.tipo() != "application/problem+json")
            {
                sin_401.push(format!("{metodo} {ruta} → {}", r.status));
            }
            if !protegida && r.status == StatusCode::UNAUTHORIZED {
                sin_401.push(format!("{metodo} {ruta} es pública y pide sesión"));
            }
        }
    }
    assert!(
        sin_401.is_empty(),
        "rutas sin el 401 esperado:\n{}",
        sin_401.join("\n")
    );

    // --- 3. Cada perfil, en cada listado del contrato: con el permiso entra (aunque luego la
    //        consulta pida parámetros) y sin él recibe 403 (RF-14, RF-16, RNF-05).
    let raiz = e.raiz().await;
    let mut tokens = BTreeMap::new();
    let mut ids = BTreeMap::new();
    for (rol, tipo, departamento) in PERFILES {
        let correo = e.interno(&rol.to_lowercase().replace('_', "-"));
        ids.insert(rol, e.alta(&raiz, &correo, tipo, rol, departamento).await);
        tokens.insert(rol, e.entrar(&correo).await);
    }
    let mut fallos = Vec::new();
    for (ruta, operaciones) in contrato["paths"].as_object().expect("paths") {
        let Some(operacion) = operaciones.get("get") else {
            continue;
        };
        if ruta.contains('{') {
            continue;
        }
        let Some(permiso) = permiso_de(operacion) else {
            continue;
        };
        for (rol, _, _) in PERFILES {
            let tiene = concedidas.contains_key(&(rol.to_string(), permiso.clone()));
            let r = e.pedir(Method::GET, ruta, Some(&tokens[rol]), None).await;
            let denegada = r.status == StatusCode::FORBIDDEN;
            if tiene == denegada || r.status == StatusCode::UNAUTHORIZED {
                fallos.push(format!(
                    "GET {ruta} ({permiso}) con {rol}: {} (¿tiene permiso? {tiene})",
                    r.status
                ));
            }
        }
    }
    assert!(
        fallos.is_empty(),
        "listados mal protegidos:\n{}",
        fallos.join("\n")
    );

    // --- 4. Sin permiso de alta, la creación se rechaza con 403 y no crea nada.
    let direccion = json!({
        "linea1": "Calle de la Prueba QA, 1",
        "codigo_postal": "28001",
        "localidad": "Madrid",
        "provincia": "Madrid",
    });
    let altas = [
        (
            "/api/v1/ident/roles",
            "ident.roles_gestionar",
            json!({ "codigo": format!("{}DENEGADO", e.prefijo_rol), "nombre": "Rol de QA" }),
        ),
        (
            "/api/v1/ident/usuarios",
            "ident.usuarios_crear",
            json!({
                "correo": e.interno("intruso"),
                "nombre_visible": "Intruso",
                "tipo": "interno",
                "rol": "VENTAS",
                "departamento": "VENT",
                "contrasena_inicial": qa_comun::CLAVE_INICIAL,
            }),
        ),
        (
            "/api/v1/terceros/proveedores",
            "terceros.proveedores_crear",
            json!({
                "razon_social": "Proveedor Denegado QA, S. L.",
                "documento_fiscal": "B00000000",
                "email": e.externo("proveedor"),
                "telefono": "910 000 001",
                "direccion": direccion,
            }),
        ),
        (
            "/api/v1/terceros/clientes",
            "terceros.clientes_crear",
            json!({
                "tipo": "particular",
                "nombre": "Cliente Denegado",
                "documento_fiscal": "00000000T",
                "email": e.externo("cliente"),
                "telefono": "910 000 002",
                "direccion": direccion,
            }),
        ),
        (
            "/api/v1/correo/mensajes",
            "correo.mi_buzon_usar",
            json!({ "para": [e.interno("ventas")], "cuerpo": "Hola" }),
        ),
    ];
    for (ruta, permiso, cuerpo) in &altas {
        for (rol, _, _) in PERFILES {
            if concedidas.contains_key(&(rol.to_string(), permiso.to_string())) {
                continue;
            }
            let r = e
                .pedir(Method::POST, ruta, Some(&tokens[rol]), Some(cuerpo.clone()))
                .await;
            if r.status != StatusCode::FORBIDDEN {
                fallos.push(format!("POST {ruta} con {rol}: {} {}", r.status, r.cuerpo));
            }
        }
    }
    assert!(
        fallos.is_empty(),
        "altas sin el 403 esperado:\n{}",
        fallos.join("\n")
    );

    // --- 5. Nadie lee ni toca el correo de otro buzón: 404, como si no existiera (ADR-0010).
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/mensajes",
            Some(&tokens["VENTAS"]),
            Some(json!({ "para": [e.interno("compras")], "asunto": "Privado", "cuerpo": "Solo para Compras" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/correo/mensajes",
            Some(&tokens["COMPRAS"]),
            None,
        )
        .await;
    let ajeno = r.cuerpo["datos"][0]["id"]
        .as_str()
        .expect("id del correo")
        .to_string();
    let ruta = format!("/api/v1/correo/mensajes/{ajeno}");
    for (metodo, sufijo, cuerpo) in [
        (Method::GET, "", None),
        (Method::GET, "/hilo", None),
        (Method::PATCH, "", Some(json!({ "leido": true }))),
        (Method::DELETE, "", None),
        (Method::POST, "/restaurar", None),
    ] {
        let r = e
            .pedir(
                metodo.clone(),
                &format!("{ruta}{sufijo}"),
                Some(&tokens["ALMACEN"]),
                cuerpo,
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::NOT_FOUND,
            "{metodo} {ruta}{sufijo} desde otro buzón: {}",
            r.cuerpo
        );
    }
    let r = e
        .pedir(Method::GET, &ruta, Some(&tokens["COMPRAS"]), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "el destinatario sí lo lee");
    assert_eq!(r.cuerpo["leido"], false, "otro buzón lo marcó como leído");

    // --- 6. Retirar un rol surte efecto al instante, sin cerrar sesión (P-21).
    let usuarios = "/api/v1/ident/usuarios";
    let t = &tokens["ADMINISTRATIVO"];
    let r = e.pedir(Method::GET, usuarios, Some(t), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let (asignacion,): (u64,) = sqlx::query_as(
        "SELECT ur.id FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login = ?",
    )
    .bind(e.interno("administrativo"))
    .fetch_one(&e.pool)
    .await
    .expect("asignación");
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{usuarios}/{}/roles/{asignacion}", ids["ADMINISTRATIVO"]),
            Some(&raiz),
            None,
        )
        .await;
    assert!(
        r.status.is_success(),
        "retirar rol: {} {}",
        r.status,
        r.cuerpo
    );
    let r = e.pedir(Method::GET, usuarios, Some(t), None).await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "el permiso sigue vivo tras retirar el rol"
    );

    // --- 7. Un rol con la fecha de fin vencida ya no da permisos (P-19).
    let caducado = e.interno("caducado");
    e.alta(&raiz, &caducado, "interno", "ADMINISTRATIVO", Some("ADM"))
        .await;
    let t_caducado = e.entrar(&caducado).await;
    let r = e
        .pedir(Method::GET, usuarios, Some(&t_caducado), None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    sqlx::query(
        "UPDATE ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         SET ur.desde = UTC_DATE() - INTERVAL 2 DAY, ur.hasta = UTC_DATE() - INTERVAL 1 DAY \
         WHERE u.login = ?",
    )
    .bind(&caducado)
    .execute(&e.pool)
    .await
    .expect("vencer el rol");
    let r = e
        .pedir(Method::GET, usuarios, Some(&t_caducado), None)
        .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "un rol vencido sigue dando permisos"
    );

    // --- 8. El administrador no toca superadministradores ni parámetros (P-07).
    let t_admin = &tokens["ADMIN"];
    let (id_raiz,): (u64,) = sqlx::query_as("SELECT id FROM ident_usuario WHERE login = ?")
        .bind(e.interno("root"))
        .fetch_one(&e.pool)
        .await
        .expect("id de la raíz");
    for (metodo, ruta, cuerpo) in [
        (
            Method::PATCH,
            "/api/v1/ident/parametros/docs.papelera_dias".to_string(),
            json!({ "valor": "30" }),
        ),
        (
            Method::PATCH,
            format!("{usuarios}/{id_raiz}"),
            json!({ "nombre_visible": "Cambiado por el administrador" }),
        ),
        (
            Method::POST,
            format!("{usuarios}/{}/roles", ids["VENTAS"]),
            json!({ "rol": "SUPERADMIN" }),
        ),
        (
            Method::POST,
            usuarios.to_string(),
            json!({
                "correo": e.interno("nuevo-super"),
                "nombre_visible": "Nuevo super",
                "tipo": "interno",
                "rol": "SUPERADMIN",
                "contrasena_inicial": qa_comun::CLAVE_INICIAL,
            }),
        ),
    ] {
        let r = e
            .pedir(metodo.clone(), &ruta, Some(t_admin), Some(cuerpo))
            .await;
        assert_eq!(
            r.status,
            StatusCode::FORBIDDEN,
            "ADMIN {metodo} {ruta}: {}",
            r.cuerpo
        );
    }
    let r = e
        .pedir(
            Method::POST,
            &format!("{usuarios}/{id_raiz}/eliminar"),
            Some(t_admin),
            None,
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "ADMIN elimina al superadministrador: {}",
        r.cuerpo
    );

    // --- 9. Un jefe da altas solo en su departamento y solo con roles de empleado (P-12).
    let t_jefe = &tokens["JEFE_DEPTO"];
    let alta_jefe = |nombre: &str, rol: &str, departamento: &str| {
        json!({
            "correo": e.interno(nombre),
            "nombre_visible": nombre,
            "tipo": "interno",
            "rol": rol,
            "departamento": departamento,
            "contrasena_inicial": qa_comun::CLAVE_INICIAL,
        })
    };
    for (nombre, rol, departamento) in [
        ("otro-dpto", "COMPRAS", "COMP"),
        ("nuevo-admin", "ADMIN", "VENT"),
        ("nuevo-jefe", "JEFE_DEPTO", "VENT"),
    ] {
        let r = e
            .pedir(
                Method::POST,
                usuarios,
                Some(t_jefe),
                Some(alta_jefe(nombre, rol, departamento)),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::FORBIDDEN,
            "el jefe de VENT da de alta {rol} en {departamento}: {}",
            r.cuerpo
        );
    }
    let r = e
        .pedir(
            Method::POST,
            usuarios,
            Some(t_jefe),
            Some(alta_jefe("empleado-vent", "VENTAS", "VENT")),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);

    e.limpiar().await;
}
