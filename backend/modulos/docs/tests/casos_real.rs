//! Repositorio e interfaz de docs contra MariaDB (AMASON_BD_URL_PRUEBAS).
//!
//! T-DOCS-C01 ya lo cubren `guarda_y_lee_ficheros_de_otros_modulos` (interfaz_real.rs)
//! y `rf93_el_adjunto_es_un_documento_versionado_de_docs` (correo_casos_real.rs).

use std::path::Path;
use std::sync::Arc;

use docs::almacen::Almacen;
use docs::carpetas::{CambiosCarpeta, NuevaCarpeta};
use docs::documentos::{FiltroListado, NuevaVersion, NuevoDocumento};
use docs::dominio::huella;
use docs::interfaz::{self, FicheroAjeno};
use docs::servicio::ServicioDocs;
use ident::permisos::{RolAsignado, Sujeto};
use ident::repositorio::{self, AltaUsuario, TipoUsuario};
use nucleo::ErrorNucleo;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use serde_json::{Value, json};
use sqlx::MySqlPool;

const PREFIJO: &str = "prueba-docs-repo-";
const AUTOR: &str = "prueba-docs-repo-autor@amason.example";
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Entorno {
    pool: MySqlPool,
    almacen: Almacen,
    docs: ServicioDocs,
    actor: Sujeto,
}

async fn limpiar(pool: &MySqlPool, ruta: &Path) {
    let patron = format!("{PREFIJO}%");
    sqlx::query("DELETE FROM docs_documento WHERE nombre LIKE ?")
        .bind(&patron)
        .execute(pool)
        .await
        .expect("limpia documentos");
    // Una carpeta puede referenciar otra, incluso tras un movimiento.
    loop {
        let n = sqlx::query(
            "DELETE c FROM docs_carpeta c \
             LEFT JOIN docs_carpeta hija ON hija.carpeta_padre_id = c.id \
             WHERE c.nombre LIKE ? AND hija.id IS NULL",
        )
        .bind(&patron)
        .execute(pool)
        .await
        .expect("limpia carpetas vacías")
        .rows_affected();
        if n == 0 {
            break;
        }
    }
    sqlx::query(
        "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login = ?",
    )
    .bind(AUTOR)
    .execute(pool)
    .await
    .expect("limpia auditoría");
    sqlx::query("DELETE FROM ident_usuario WHERE login = ?")
        .bind(AUTOR)
        .execute(pool)
        .await
        .expect("limpia usuario");
    match std::fs::remove_dir_all(ruta) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => panic!("limpieza del almacén: {e}"),
    }
}

async fn probar<F, Fut>(caso: F)
where
    F: FnOnce(Arc<Entorno>) -> Fut,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let _turno = TURNO.lock().await;
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 3,
        segundos_espera: 5,
    })
    .expect("pool");
    let mut registro = RegistroModulos::new();
    registro.registrar(ident::ModuloIdent).expect("ident");
    registro.registrar(docs::ModuloDocs).expect("docs");
    let activos = registro
        .resolver(&["ident".into(), "docs".into()])
        .expect("módulos");
    bd::migrar(&pool, &activos).await.expect("migra");
    let raiz = std::env::temp_dir().join(format!("{PREFIJO}{}", std::process::id()));
    limpiar(&pool, &raiz).await;
    let usuario_id = repositorio::crear_usuario(
        &mut pool.acquire().await.expect("conexión"),
        &AltaUsuario {
            login: AUTOR,
            tipo: TipoUsuario::Interno,
            nombre_visible: "Autor ficticio de docs",
            clave_hash: "cuenta-de-prueba-sin-acceso",
            creado_por: None,
        },
    )
    .await
    .expect("autor");
    let almacen = Almacen::new(&raiz);
    let e = Arc::new(Entorno {
        docs: ServicioDocs::new(pool.clone(), almacen.clone()),
        pool: pool.clone(),
        almacen,
        actor: Sujeto {
            usuario_id,
            activo: true,
            roles: vec![RolAsignado::new("ADMIN", Some("ADM"))],
        },
    });
    let resultado = tokio::spawn(caso(e)).await;
    limpiar(&pool, &raiz).await;
    if let Err(fallo) = resultado {
        std::panic::resume_unwind(fallo.into_panic());
    }
}

impl Entorno {
    async fn carpeta(&self, nombre: &str, padre: Option<u64>, departamento: Option<&str>) -> u64 {
        self.docs
            .crear_carpeta(
                &self.actor,
                &NuevaCarpeta {
                    nombre: &format!("{PREFIJO}{nombre}"),
                    carpeta_padre_id: padre,
                    departamento,
                },
            )
            .await
            .expect("crea carpeta")
    }

    async fn subir(
        &self,
        carpeta: u64,
        nombre: &str,
        propiedades: Option<&Value>,
        contenido: &[u8],
    ) -> u64 {
        self.docs
            .subir_documento(
                &self.actor,
                &NuevoDocumento {
                    nombre: &format!("{PREFIJO}{nombre}.pdf"),
                    carpeta_id: carpeta,
                    tipo_mime: Some("application/pdf"),
                    sensible: false,
                    propiedades,
                    comentario: None,
                },
                contenido.to_vec(),
            )
            .await
            .expect("sube documento")
    }
}

#[tokio::test]
async fn rf102_el_arbol_conserva_el_departamento_y_rechaza_ciclos() {
    // T-DOCS-B01
    probar(|e| async move {
        let ventas = e.carpeta("ventas", None, Some("VENT")).await;
        let compras = e.carpeta("compras", None, Some("COMP")).await;
        let hija = e.carpeta("hija", Some(ventas), None).await;
        let destino = e.carpeta("destino", Some(ventas), None).await;
        let mover_a = |id| CambiosCarpeta {
            carpeta_padre_id: Some(Some(id)),
            ..Default::default()
        };
        e.docs
            .modificar_carpeta(&e.actor, hija, &mover_a(destino))
            .await
            .expect("mueve dentro de ventas");
        for (origen, nuevo_padre) in [(destino, hija), (hija, compras)] {
            let error = e
                .docs
                .modificar_carpeta(&e.actor, origen, &mover_a(nuevo_padre))
                .await;
            assert!(matches!(error, Err(ErrorNucleo::Validacion { campo, .. })
                if campo == "carpeta_padre_id"));
        }
        let ficha = e
            .docs
            .consultar_carpeta(&e.actor, hija)
            .await
            .expect("carpeta");
        assert_eq!(ficha.carpeta.departamento.as_deref(), Some("VENT"));
        assert_eq!(
            ficha.ruta.iter().map(|p| p.id).collect::<Vec<_>>(),
            [ventas, destino, hija]
        );
        assert!(
            e.docs
                .listar_carpetas(&e.actor, Some(compras))
                .await
                .expect("compras")
                .is_empty()
        );
    })
    .await;
}

#[tokio::test]
async fn rf106_una_version_nueva_conserva_la_anterior() {
    // T-DOCS-B02
    probar(|e| async move {
        let carpeta = e.carpeta("versiones", None, Some("VENT")).await;
        let id = e.subir(carpeta, "oferta", None, b"oferta inicial").await;
        let numero = e
            .docs
            .subir_version(
                &e.actor,
                id,
                &NuevaVersion::default(),
                b"oferta revisada".to_vec(),
            )
            .await
            .expect("segunda versión");
        assert_eq!(numero, 2);
        let ficha = e
            .docs
            .consultar_documento(&e.actor, id)
            .await
            .expect("ficha");
        assert_eq!(ficha.resumen.version_actual, 2);
        assert_eq!(
            ficha.versiones.iter().map(|v| v.numero).collect::<Vec<_>>(),
            [2, 1]
        );
        for (version, esperado) in [
            (Some(1), &b"oferta inicial"[..]),
            (None, b"oferta revisada"),
        ] {
            let descarga = e
                .docs
                .descargar_documento(&e.actor, id, version)
                .await
                .expect("versión");
            assert_eq!(descarga.contenido, esperado);
        }
    })
    .await;
}

#[tokio::test]
async fn rf103_busca_por_nombre_propiedad_vinculo_y_combinaciones() {
    // T-DOCS-B03
    probar(|e| async move {
        let carpeta = e.carpeta("busqueda", None, Some("VENT")).await;
        let anual = json!({"ejercicio": 2026});
        let anterior = json!({"ejercicio": 2025});
        let contrato = e
            .subir(carpeta, "contrato-anual", Some(&anual), b"contrato")
            .await;
        let anexo = e
            .subir(carpeta, "contrato-anexo", Some(&anterior), b"anexo")
            .await;
        let informe = e.subir(carpeta, "informe", Some(&anual), b"informe").await;
        // La interfaz de docs admite identificadores opacos de otros módulos.
        let vinculos = [
            ("terceros_cliente", 7),
            ("pedidos_pedido", 7),
            ("rrhh_empleado", 9),
        ];
        for (entidad, id) in vinculos {
            e.docs
                .vincular_documento(&e.actor, contrato, entidad, id)
                .await
                .expect("vínculo");
        }
        e.docs
            .vincular_documento(&e.actor, anexo, "terceros_cliente", 7)
            .await
            .expect("vínculo");
        let base = FiltroListado {
            carpeta_id: Some(carpeta),
            ..Default::default()
        };
        let filtros = [
            (
                FiltroListado {
                    buscar: Some("contrato"),
                    ..base.clone()
                },
                vec![contrato, anexo],
            ),
            (
                FiltroListado {
                    propiedad: Some(("ejercicio", Some("2026"))),
                    ..base.clone()
                },
                vec![contrato, informe],
            ),
            (
                FiltroListado {
                    vinculo: Some(vinculos[0]),
                    ..base.clone()
                },
                vec![contrato, anexo],
            ),
            (
                FiltroListado {
                    vinculo: Some(vinculos[1]),
                    ..base.clone()
                },
                vec![contrato],
            ),
            (
                FiltroListado {
                    vinculo: Some(vinculos[2]),
                    ..base.clone()
                },
                vec![contrato],
            ),
            (
                FiltroListado {
                    buscar: Some("contrato"),
                    propiedad: Some(("ejercicio", Some("2026"))),
                    vinculo: Some(vinculos[0]),
                    ..base
                },
                vec![contrato],
            ),
        ];
        for (filtro, esperados) in filtros {
            let pagina = e
                .docs
                .listar_documentos(&e.actor, &filtro)
                .await
                .expect("búsqueda");
            let mut ids = pagina.datos.into_iter().map(|d| d.id).collect::<Vec<_>>();
            ids.sort_unstable();
            assert_eq!(pagina.total, esperados.len() as u64, "{filtro:?}");
            assert_eq!(ids, esperados, "{filtro:?}");
        }
    })
    .await;
}

#[tokio::test]
async fn adr0020_la_descarga_rechaza_el_fichero_alterado_en_disco() {
    // T-DOCS-B04
    probar(|e| async move {
        let carpeta = e.carpeta("integridad", None, Some("VENT")).await;
        let bytes = b"original";
        let id = e.subir(carpeta, "fichero", None, bytes).await;
        let (clave, hash): (String, String) = sqlx::query_as(
            "SELECT clave_objeto, hash_sha256 FROM docs_version \
             WHERE documento_id = ? AND numero = 1",
        )
        .bind(id)
        .fetch_one(&e.pool)
        .await
        .expect("metadatos");
        let ruta = e.almacen.raiz().join(clave);
        assert_eq!(std::fs::read(&ruta).expect("fichero en disco"), bytes);
        assert_eq!(hash, huella(bytes));
        std::fs::write(&ruta, b"alterado").expect("corrompe los bytes sin cambiar el tamaño");
        let descarga = e.docs.descargar_documento(&e.actor, id, None).await;
        assert!(matches!(descarga, Err(ErrorNucleo::Interno(m)) if m.contains("huella")));
    })
    .await;
}

#[tokio::test]
async fn rn18_caducar_en_papelera_no_borra_hasta_la_accion_manual() {
    // T-DOCS-B05
    probar(|e| async move {
        let carpeta = e.carpeta("papelera", None, Some("VENT")).await;
        let id = e
            .subir(carpeta, "caducado", None, b"fichero recuperable")
            .await;
        let clave: String =
            sqlx::query_scalar("SELECT clave_objeto FROM docs_version WHERE documento_id = ?")
                .bind(id)
                .fetch_one(&e.pool)
                .await
                .expect("clave");
        e.docs
            .enviar_documento_a_papelera(&e.actor, id)
            .await
            .expect("envía a papelera");
        sqlx::query("UPDATE docs_documento SET en_papelera_desde = '2000-01-01' WHERE id = ?")
            .bind(id)
            .execute(&e.pool)
            .await
            .expect("envejece la baja");
        assert!(matches!(
            e.docs.restaurar_documento(&e.actor, id).await,
            Err(ErrorNucleo::Conflicto(m)) if m.contains("vencido")
        ));
        let papelera = e.docs.consultar_papelera(&e.actor).await.expect("papelera");
        assert!(papelera.documentos.iter().any(|d| d.id == id));
        assert_eq!(
            e.almacen.leer(&clave).await.expect("conservado"),
            b"fichero recuperable"
        );
        e.docs
            .eliminar_documento(&e.actor, id)
            .await
            .expect("borrado manual");
        assert!(matches!(
            e.docs.consultar_documento(&e.actor, id).await,
            Err(ErrorNucleo::NoEncontrado(_))
        ));
        assert!(!e.almacen.raiz().join(clave).exists());
    })
    .await;
}

async fn archivar(e: &Entorno, modulo: &str, nombre: &str, bytes: &[u8], departamento: &str) {
    let nombre = format!("{PREFIJO}{nombre}.pdf");
    let mut tx = e.pool.begin().await.expect("transacción del módulo");
    let departamento_id = sqlx::query_scalar("SELECT id FROM ident_departamento WHERE codigo = ?")
        .bind(departamento)
        .fetch_one(&mut *tx)
        .await
        .expect("departamento");
    let id = interfaz::guardar_documento(
        &mut tx,
        &e.almacen,
        &FicheroAjeno {
            modulo,
            nombre: &nombre,
            tipo_mime: Some("application/pdf"),
            contenido: bytes,
            subido_por: Some(e.actor.usuario_id),
            departamento_id: Some(departamento_id),
        },
    )
    .await
    .expect("archiva por la interfaz");
    tx.commit().await.expect("confirma el módulo");

    let (ficha, contenido) = interfaz::contenido_documento(
        &mut e.pool.acquire().await.expect("conexión"),
        &e.almacen,
        id,
    )
    .await
    .expect("lee por la interfaz");
    assert_eq!(ficha.nombre, nombre);
    assert_eq!(ficha.tipo_mime, "application/pdf");
    assert_eq!(ficha.version_actual, 1);
    assert_eq!(ficha.hash_sha256, huella(bytes));
    assert_eq!(contenido, bytes);
    let datos: (Option<u64>, Option<u64>, String) = sqlx::query_as(
        "SELECT carpeta_id, departamento_id, JSON_UNQUOTE(JSON_EXTRACT(propiedades, '$.modulo')) \
         FROM docs_documento WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&e.pool)
    .await
    .expect("origen");
    assert_eq!(datos, (None, Some(departamento_id), modulo.to_string()));
}

#[tokio::test]
async fn rf118_rrhh_archiva_contrato_y_nomina_por_la_interfaz() {
    // T-DOCS-C02
    // RR. HH. aplica el permiso sensible antes de llamar a docs (T-DOCS-E05).
    probar(|e| async move {
        archivar(&e, "rrhh", "contrato", b"%PDF-contrato ficticio", "LOG").await;
        archivar(&e, "rrhh", "nomina", b"%PDF-nomina ficticia", "LOG").await;
    })
    .await;
}

#[tokio::test]
async fn rf137_flota_archiva_la_factura_de_mantenimiento_por_la_interfaz() {
    // T-DOCS-C03
    // `flota_real.rs` cubre la asociación al mantenimiento por la ruta de flota.
    probar(|e| async move {
        archivar(
            &e,
            "flota",
            "factura-mantenimiento",
            b"%PDF-factura ficticia",
            "LOG",
        )
        .await;
    })
    .await;
}
