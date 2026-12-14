//! Fichas de clientes contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Todos los datos son ficticios (RF-06) y se
//! borran al empezar y al terminar.

use ident::ModuloIdent;
use ident::permisos::{RolAsignado, Sujeto};
use nucleo::ErrorNucleo;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use sqlx::MySqlPool;
use terceros::ModuloTerceros;
use terceros::clientes::{CambiosCliente, DatosDireccion, FiltroListado, NuevoCliente};
use terceros::dominio::{EstadoFicha, TipoCliente};
use terceros::servicio::ServicioTerceros;

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE d FROM terceros_direccion d \
         JOIN terceros_cliente_direccion cd ON cd.direccion_id = d.id \
         JOIN terceros_cliente c ON c.id = cd.cliente_id \
         WHERE c.email LIKE 'prueba-%@cliente.example'",
        "DELETE FROM terceros_cliente WHERE email LIKE 'prueba-%@cliente.example'",
    ] {
        // La relación cliente-dirección cae en cascada con el cliente; la dirección, antes.
        let _ = sqlx::query(sql).execute(pool).await;
    }
    sqlx::query(
        "DELETE d FROM terceros_direccion d \
         LEFT JOIN terceros_cliente_direccion cd ON cd.direccion_id = d.id \
         WHERE cd.id IS NULL AND d.linea1 LIKE 'Calle de la Prueba%'",
    )
    .execute(pool)
    .await
    .expect("limpieza de direcciones");
}

/// Los permisos se deciden por los roles del sujeto; no hace falta una cuenta real.
fn sujeto(id: u64, rol: &str, departamento: Option<&str>) -> Sujeto {
    Sujeto {
        usuario_id: id,
        activo: true,
        roles: vec![RolAsignado::new(rol, departamento)],
    }
}

fn prohibido<T>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::Prohibido { .. }))
}

fn conflicto<T>(r: &Result<T, ErrorNucleo>) -> bool {
    matches!(r, Err(ErrorNucleo::Conflicto(_)))
}

fn no_valido<T>(r: &Result<T, ErrorNucleo>, campo_esperado: &str) -> bool {
    matches!(r, Err(ErrorNucleo::Validacion { campo, .. }) if campo == campo_esperado)
}

fn direccion() -> DatosDireccion<'static> {
    DatosDireccion {
        linea1: "Calle de la Prueba 1",
        linea2: None,
        codigo_postal: "28001",
        localidad: "Madrid",
        provincia: "Madrid",
        pais: None,
    }
}

fn particular(documento: &'static str, email: &'static str) -> NuevoCliente<'static> {
    NuevoCliente {
        tipo: TipoCliente::Particular,
        nombre: "Ana",
        apellidos: Some("Prueba López"),
        documento_fiscal: documento,
        email,
        telefono: "600 123 456",
        direccion: direccion(),
        es_comercial: None,
        es_logistico: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fichas_de_clientes() {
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
    registro.registrar(ModuloIdent).expect("ident");
    registro.registrar(docs::ModuloDocs).expect("docs");
    registro.registrar(ModuloTerceros).expect("terceros");
    let activos = registro
        .resolver(&[
            "ident".to_string(),
            "docs".to_string(),
            "terceros".to_string(),
        ])
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;

    let servicio = ServicioTerceros::new(pool.clone());
    let admin = sujeto(900_001, "ADMIN", Some("ADM"));
    let vendedor = sujeto(900_002, "VENTAS", Some("VENT"));
    let jefe_ventas = sujeto(900_003, "JEFE_DEPTO", Some("VENT"));
    let jefe_compras = sujeto(900_004, "JEFE_DEPTO", Some("COMP"));
    let comprador = sujeto(900_005, "COMPRAS", Some("COMP"));
    let contable = sujeto(900_006, "CONTABILIDAD", Some("CONT"));

    // --- Alta: ventas crea clientes; compras no; contabilidad solo consulta.
    let (id, codigo) = servicio
        .crear_cliente(
            &vendedor,
            &particular(" 12345678-z ", " Prueba-Ana@Cliente.example "),
        )
        .await
        .expect("alta");
    assert_eq!(codigo, format!("CLI-{id:06}"));
    let r = servicio
        .crear_cliente(
            &comprador,
            &particular("00000000T", "prueba-otro@cliente.example"),
        )
        .await;
    assert!(prohibido(&r), "{r:?}");
    let r = servicio
        .crear_cliente(
            &contable,
            &particular("00000000T", "prueba-otro@cliente.example"),
        )
        .await;
    assert!(prohibido(&r), "{r:?}");
    let (accion, resultado): (String, String) = sqlx::query_as(
        "SELECT CAST(accion AS CHAR), CAST(resultado AS CHAR) FROM nucleo_auditoria \
         WHERE entidad = 'terceros_cliente' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .expect("apunte");
    assert_eq!((accion.as_str(), resultado.as_str()), ("alta", "denegado"));

    // --- Ficha: datos normalizados y dirección; el apunte no guarda el documento entero.
    let ficha = servicio
        .consultar_cliente(&contable, id)
        .await
        .expect("contabilidad consulta");
    assert_eq!(ficha.documento_fiscal, "12345678Z");
    assert_eq!(ficha.email, "prueba-ana@cliente.example");
    assert_eq!(ficha.telefono, "600123456");
    assert_eq!(ficha.estado, "alta");
    assert!(ficha.es_comercial && !ficha.es_logistico && !ficha.tiene_cuenta);
    let d = ficha.direccion.expect("dirección de facturación");
    assert_eq!(
        (d.linea1.as_str(), d.codigo_postal.as_str(), d.pais.as_str()),
        ("Calle de la Prueba 1", "28001", "ES")
    );
    let (apunte, departamento): (String, Option<u64>) = sqlx::query_as(
        "SELECT valores_despues, departamento_id FROM nucleo_auditoria \
         WHERE entidad = 'terceros_cliente' AND entidad_id = ? AND accion = 'alta'",
    )
    .bind(id.to_string())
    .fetch_one(&pool)
    .await
    .expect("apunte del alta");
    assert!(apunte.contains("******78Z") && !apunte.contains("12345678Z"));
    assert!(departamento.is_some());
    // PI-94: abrir la ficha queda apuntado, con quién y qué ficha, sin copiar su contenido.
    let (quien, departamento, despues): (Option<u64>, Option<u64>, Option<String>) =
        sqlx::query_as(
            "SELECT usuario_id, departamento_id, valores_despues FROM nucleo_auditoria \
         WHERE entidad = 'terceros_cliente' AND entidad_id = ? AND accion = 'consulta' \
         ORDER BY id DESC LIMIT 1",
        )
        .bind(id.to_string())
        .fetch_one(&pool)
        .await
        .expect("apunte de la consulta");
    assert_eq!(quien, Some(contable.usuario_id));
    assert!(departamento.is_some());
    assert!(despues.is_none());
    let r = servicio.consultar_cliente(&comprador, id).await;
    assert!(prohibido(&r), "{r:?}");
    let r = servicio.consultar_cliente(&admin, u64::MAX).await;
    assert!(matches!(r, Err(ErrorNucleo::NoEncontrado(_))), "{r:?}");

    // --- Validaciones y duplicados (PI-97).
    let r = servicio
        .crear_cliente(
            &vendedor,
            &particular("12345678Z", "prueba-otro@cliente.example"),
        )
        .await;
    assert!(conflicto(&r), "{r:?}");
    let r = servicio
        .crear_cliente(
            &vendedor,
            &particular("00000000T", "prueba-ana@cliente.example"),
        )
        .await;
    assert!(conflicto(&r), "{r:?}");
    let r = servicio
        .crear_cliente(
            &vendedor,
            &particular("12345678A", "prueba-otro@cliente.example"),
        )
        .await;
    assert!(no_valido(&r, "documento_fiscal"), "{r:?}");
    let mut sin_apellidos = particular("00000000T", "prueba-otro@cliente.example");
    sin_apellidos.apellidos = None;
    let r = servicio.crear_cliente(&vendedor, &sin_apellidos).await;
    assert!(no_valido(&r, "apellidos"), "{r:?}");
    let mut mal_cp = particular("00000000T", "prueba-otro@cliente.example");
    mal_cp.direccion.codigo_postal = "2800";
    let r = servicio.crear_cliente(&vendedor, &mal_cp).await;
    assert!(no_valido(&r, "codigo_postal"), "{r:?}");
    let empresa = NuevoCliente {
        tipo: TipoCliente::Empresa,
        nombre: "Comercial de Prueba, S. L.",
        apellidos: None,
        documento_fiscal: "A58818501",
        email: "prueba-empresa@cliente.example",
        telefono: "+34 910 000 000",
        direccion: direccion(),
        es_comercial: Some(false),
        es_logistico: Some(true),
    };
    let (empresa_id, _) = servicio
        .crear_cliente(&admin, &empresa)
        .await
        .expect("alta de empresa");

    // --- Listado: filtros, búsqueda y permiso.
    let buscar = |texto: &'static str| FiltroListado {
        buscar: Some(texto),
        ..FiltroListado::default()
    };
    let pagina = servicio
        .listar_clientes(&vendedor, &buscar("@cliente.example"))
        .await
        .expect("listado");
    assert_eq!(pagina.total, 2);
    let pagina = servicio
        .listar_clientes(
            &jefe_compras,
            &FiltroListado {
                tipo: Some(TipoCliente::Empresa),
                ..buscar("prueba-")
            },
        )
        .await
        .expect("los jefes consultan todos los departamentos (P-03)");
    assert_eq!(pagina.total, 1);
    assert_eq!(pagina.datos[0].id, empresa_id);
    let r = servicio
        .listar_clientes(&comprador, &FiltroListado::default())
        .await;
    assert!(prohibido(&r), "{r:?}");
    let r = servicio
        .listar_clientes(
            &vendedor,
            &FiltroListado {
                tam: 500,
                ..FiltroListado::default()
            },
        )
        .await;
    assert!(no_valido(&r, "tam"), "{r:?}");

    // --- Modificar: el jefe de otro departamento no; cambios parciales y dirección.
    let r = servicio
        .modificar_cliente(
            &jefe_compras,
            id,
            &CambiosCliente {
                telefono: Some("611222333"),
                ..CambiosCliente::default()
            },
        )
        .await;
    assert!(prohibido(&r), "{r:?}");
    servicio
        .modificar_cliente(
            &jefe_ventas,
            id,
            &CambiosCliente {
                telefono: Some("611 222 333"),
                direccion: Some(DatosDireccion {
                    linea1: "Calle de la Prueba 2",
                    linea2: Some("2.º B"),
                    codigo_postal: "29001",
                    localidad: "Málaga",
                    provincia: "Málaga",
                    pais: Some("es"),
                }),
                ..CambiosCliente::default()
            },
        )
        .await
        .expect("modificación");
    let ficha = servicio
        .consultar_cliente(&vendedor, id)
        .await
        .expect("ficha");
    assert_eq!(ficha.telefono, "611222333");
    assert_eq!(ficha.nombre, "Ana");
    let d = ficha.direccion.expect("dirección");
    assert_eq!(
        (d.linea1.as_str(), d.linea2.as_deref(), d.localidad.as_str()),
        ("Calle de la Prueba 2", Some("2.º B"), "Málaga")
    );
    let (direcciones,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM terceros_cliente_direccion WHERE cliente_id = ?")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("direcciones");
    assert_eq!(direcciones, 1);
    let r = servicio
        .modificar_cliente(
            &vendedor,
            id,
            &CambiosCliente {
                email: Some("prueba-empresa@cliente.example"),
                ..CambiosCliente::default()
            },
        )
        .await;
    assert!(conflicto(&r), "{r:?}");
    let r = servicio
        .modificar_cliente(
            &vendedor,
            empresa_id,
            &CambiosCliente {
                apellidos: Some("López"),
                ..CambiosCliente::default()
            },
        )
        .await;
    assert!(no_valido(&r, "apellidos"), "{r:?}");
    let r = servicio
        .modificar_cliente(&vendedor, id, &CambiosCliente::default())
        .await;
    assert!(no_valido(&r, "nombre"), "{r:?}");
    let r = servicio
        .modificar_cliente(
            &vendedor,
            id,
            &CambiosCliente {
                es_comercial: Some(false),
                ..CambiosCliente::default()
            },
        )
        .await;
    assert!(no_valido(&r, "es_comercial"), "{r:?}");

    // --- Baja y reactivación (PI-98).
    let r = servicio.dar_de_baja_cliente(&contable, id, None).await;
    assert!(prohibido(&r), "{r:?}");
    servicio
        .dar_de_baja_cliente(&vendedor, id, Some(" Ya no compra "))
        .await
        .expect("baja");
    let ficha = servicio
        .consultar_cliente(&vendedor, id)
        .await
        .expect("ficha");
    assert_eq!(ficha.estado, "baja");
    assert!(ficha.fecha_baja.is_some());
    assert_eq!(ficha.motivo_baja.as_deref(), Some("Ya no compra"));
    let r = servicio.dar_de_baja_cliente(&vendedor, id, None).await;
    assert!(conflicto(&r), "{r:?}");
    let pagina = servicio
        .listar_clientes(
            &vendedor,
            &FiltroListado {
                estado: Some(EstadoFicha::Baja),
                ..buscar("prueba-")
            },
        )
        .await
        .expect("listado de bajas");
    assert_eq!(pagina.total, 1);
    servicio
        .reactivar_cliente(&vendedor, id)
        .await
        .expect("reactivación");
    let ficha = servicio
        .consultar_cliente(&vendedor, id)
        .await
        .expect("ficha");
    assert_eq!(ficha.estado, "alta");
    assert!(ficha.fecha_baja.is_none() && ficha.motivo_baja.is_none());
    let r = servicio.reactivar_cliente(&vendedor, id).await;
    assert!(conflicto(&r), "{r:?}");

    limpiar(&pool).await;
}
