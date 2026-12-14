//! Interfaz de `docs` para otros módulos (adjuntos del correo…) contra una MariaDB real.
//!
//! Solo se ejecuta si existe la variable `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06).

use docs::almacen::Almacen;
use docs::interfaz::{self, FicheroAjeno};
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;

#[tokio::test]
async fn guarda_y_lee_ficheros_de_otros_modulos() {
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 2,
        segundos_espera: 5,
    })
    .expect("pool");
    let mut registro = RegistroModulos::new();
    registro.registrar(ident::ModuloIdent).expect("dependencia");
    registro.registrar(docs::ModuloDocs).expect("registro");
    let activos = registro
        .resolver(&["ident".to_string(), docs::CODIGO.to_string()])
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    let raiz = std::env::temp_dir().join(format!("amason-docs-interfaz-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let almacen = Almacen::new(&raiz);

    // Autor: un usuario de prueba (si aún no hay superadministrador, se crea uno de prueba).
    let _ = ident::servicio::ServicioIdent::new(pool.clone())
        .crear_primer_superadministrador(
            "prueba-docs-interfaz@amason.example",
            "Prueba",
            "clave-inicial-de-prueba",
        )
        .await;
    let (autor,): (u64,) = sqlx::query_as("SELECT id FROM ident_usuario ORDER BY id LIMIT 1")
        .fetch_one(&pool)
        .await
        .expect("hay algún usuario");

    // Dentro de la transacción del llamante: si la confirma, el documento queda.
    let mut tx = pool.begin().await.expect("transacción");
    let id = interfaz::guardar_documento(
        &mut tx,
        &almacen,
        &FicheroAjeno {
            modulo: "correo",
            nombre: "presupuesto-prueba.pdf",
            tipo_mime: Some("application/pdf"),
            contenido: b"%PDF-ficticio",
            subido_por: Some(autor),
            departamento_id: None,
        },
    )
    .await
    .expect("guarda");
    tx.commit().await.expect("confirma");

    let mut conexion = pool.acquire().await.expect("conexión");
    let ficha = interfaz::ficha_documento(&mut conexion, id)
        .await
        .expect("ficha")
        .expect("existe");
    assert_eq!(ficha.nombre, "presupuesto-prueba.pdf");
    assert_eq!(ficha.tipo_mime, "application/pdf");
    assert_eq!(ficha.tamano_bytes, 13);
    assert_eq!(ficha.version_actual, 1);
    let (f, contenido) = interfaz::contenido_documento(&mut conexion, &almacen, id)
        .await
        .expect("contenido");
    assert_eq!(f, ficha);
    assert_eq!(contenido, b"%PDF-ficticio");
    assert!(
        interfaz::ficha_documento(&mut conexion, u64::MAX)
            .await
            .expect("consulta")
            .is_none()
    );

    // Un fichero vacío no se guarda.
    let mut tx = pool.begin().await.expect("transacción");
    assert!(
        interfaz::guardar_documento(
            &mut tx,
            &almacen,
            &FicheroAjeno {
                modulo: "correo",
                nombre: "vacio.txt",
                tipo_mime: None,
                contenido: b"",
                subido_por: Some(autor),
                departamento_id: None,
            },
        )
        .await
        .is_err()
    );
    drop(tx);

    // Si el fichero cambia en el almacén, la lectura lo detecta (RNF-08).
    let clave = raiz.join(format!("documentos/{id}"));
    for e in std::fs::read_dir(&clave).expect("directorio").flatten() {
        std::fs::write(e.path(), b"alterado").expect("altera");
    }
    assert!(
        interfaz::contenido_documento(&mut conexion, &almacen, id)
            .await
            .is_err()
    );

    sqlx::query("DELETE FROM docs_documento WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .expect("limpieza");
    for sql in [
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login = 'prueba-docs-interfaz@amason.example'",
        "DELETE FROM ident_usuario WHERE login = 'prueba-docs-interfaz@amason.example'",
    ] {
        let _ = sqlx::query(sql).execute(&pool).await;
    }
    let _ = std::fs::remove_dir_all(&raiz);
}
