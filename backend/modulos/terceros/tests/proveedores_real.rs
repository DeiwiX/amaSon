//! Fichas de proveedores contra una MariaDB real.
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
use terceros::clientes::DatosDireccion;
use terceros::dominio::EstadoFicha;
use terceros::proveedores::{CambiosProveedor, FiltroListado, NuevoProveedor};
use terceros::servicio::ServicioTerceros;

async fn limpiar(pool: &MySqlPool) {
    // El proveedor cita su domicilio: primero el proveedor y después la dirección.
    sqlx::query("DELETE FROM terceros_proveedor WHERE email LIKE 'prueba-%@proveedor.example'")
        .execute(pool)
        .await
        .expect("limpieza de proveedores");
    sqlx::query(
        "DELETE d FROM terceros_direccion d \
         LEFT JOIN terceros_proveedor p ON p.direccion_id = d.id \
         WHERE p.id IS NULL AND d.linea1 LIKE 'Poligono de la Prueba%'",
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
        linea1: "Poligono de la Prueba, nave 1",
        linea2: None,
        codigo_postal: "28001",
        localidad: "Madrid",
        provincia: "Madrid",
        pais: None,
    }
}

fn proveedor(documento: &'static str, email: &'static str) -> NuevoProveedor<'static> {
    NuevoProveedor {
        razon_social: "Suministros de Prueba, S. A.",
        documento_fiscal: documento,
        email,
        telefono: "910 000 000",
        direccion: direccion(),
        condiciones: Some("  Pago a 30 días.  "),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fichas_de_proveedores() {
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
    let admin = sujeto(900_101, "ADMIN", Some("ADM"));
    let comprador = sujeto(900_102, "COMPRAS", Some("COMP"));
    let jefe_compras = sujeto(900_103, "JEFE_DEPTO", Some("COMP"));
    let jefe_ventas = sujeto(900_104, "JEFE_DEPTO", Some("VENT"));
    let vendedor = sujeto(900_105, "VENTAS", Some("VENT"));
    let contable = sujeto(900_106, "CONTABILIDAD", Some("CONT"));
    let mozo = sujeto(900_107, "ALMACEN", Some("ALM"));

    // --- Alta: compras crea proveedores; ventas no, y el intento queda apuntado.
    let (id, codigo) = servicio
        .crear_proveedor(
            &comprador,
            &proveedor(" a-58818501 ", " Prueba-Uno@Proveedor.example "),
        )
        .await
        .expect("alta");
    assert_eq!(codigo, format!("PRV-{id:06}"));
    let r = servicio
        .crear_proveedor(
            &vendedor,
            &proveedor("00000000T", "prueba-otro@proveedor.example"),
        )
        .await;
    assert!(prohibido(&r), "{r:?}");
    let r = servicio
        .crear_proveedor(
            &jefe_ventas,
            &proveedor("00000000T", "prueba-otro@proveedor.example"),
        )
        .await;
    assert!(prohibido(&r), "{r:?}");
    let (accion, resultado): (String, String) = sqlx::query_as(
        "SELECT CAST(accion AS CHAR), CAST(resultado AS CHAR) FROM nucleo_auditoria \
         WHERE entidad = 'terceros_proveedor' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .expect("apunte");
    assert_eq!((accion.as_str(), resultado.as_str()), ("alta", "denegado"));

    // --- Ficha: datos normalizados y domicilio; contabilidad y almacén consultan, ventas no.
    let ficha = servicio
        .consultar_proveedor(&contable, id)
        .await
        .expect("contabilidad consulta");
    assert_eq!(ficha.documento_fiscal, "A58818501");
    assert_eq!(ficha.email, "prueba-uno@proveedor.example");
    assert_eq!(ficha.telefono, "910000000");
    assert_eq!(ficha.condiciones.as_deref(), Some("Pago a 30 días."));
    assert_eq!(ficha.estado, "alta");
    let d = ficha.direccion.expect("domicilio");
    assert_eq!(
        (d.linea1.as_str(), d.codigo_postal.as_str(), d.pais.as_str()),
        ("Poligono de la Prueba, nave 1", "28001", "ES")
    );
    servicio
        .consultar_proveedor(&mozo, id)
        .await
        .expect("almacén consulta");
    servicio
        .consultar_proveedor(&jefe_ventas, id)
        .await
        .expect("los jefes consultan todos los departamentos (P-03)");
    let r = servicio.consultar_proveedor(&vendedor, id).await;
    assert!(prohibido(&r), "{r:?}");
    let r = servicio.consultar_proveedor(&admin, u64::MAX).await;
    assert!(matches!(r, Err(ErrorNucleo::NoEncontrado(_))), "{r:?}");
    let (apunte, departamento): (String, Option<u64>) = sqlx::query_as(
        "SELECT valores_despues, departamento_id FROM nucleo_auditoria \
         WHERE entidad = 'terceros_proveedor' AND entidad_id = ? AND accion = 'alta'",
    )
    .bind(id.to_string())
    .fetch_one(&pool)
    .await
    .expect("apunte del alta");
    assert!(apunte.contains("501") && !apunte.contains("A58818501"));
    assert!(departamento.is_some());

    // --- Validaciones y duplicados (PI-97).
    let r = servicio
        .crear_proveedor(
            &comprador,
            &proveedor("A58818501", "prueba-otro@proveedor.example"),
        )
        .await;
    assert!(conflicto(&r), "{r:?}");
    let r = servicio
        .crear_proveedor(
            &comprador,
            &proveedor("00000000T", "prueba-uno@proveedor.example"),
        )
        .await;
    assert!(conflicto(&r), "{r:?}");
    let r = servicio
        .crear_proveedor(
            &comprador,
            &proveedor("A58818502", "prueba-otro@proveedor.example"),
        )
        .await;
    assert!(no_valido(&r, "documento_fiscal"), "{r:?}");
    let mut sin_nombre = proveedor("00000000T", "prueba-otro@proveedor.example");
    sin_nombre.razon_social = "  ";
    let r = servicio.crear_proveedor(&comprador, &sin_nombre).await;
    assert!(no_valido(&r, "razon_social"), "{r:?}");
    let largas = "x".repeat(5001);
    let mut demasiado = proveedor("00000000T", "prueba-otro@proveedor.example");
    demasiado.condiciones = Some(&largas);
    let r = servicio.crear_proveedor(&comprador, &demasiado).await;
    assert!(no_valido(&r, "condiciones"), "{r:?}");
    let autonomo = NuevoProveedor {
        razon_social: "Autónomo de Prueba",
        condiciones: None,
        ..proveedor("00000000T", "prueba-dos@proveedor.example")
    };
    let (autonomo_id, _) = servicio
        .crear_proveedor(&admin, &autonomo)
        .await
        .expect("alta de un autónomo con DNI");

    // --- Listado: búsqueda, estado y permiso.
    let buscar = |texto: &'static str| FiltroListado {
        buscar: Some(texto),
        ..FiltroListado::default()
    };
    let pagina = servicio
        .listar_proveedores(&comprador, &buscar("@proveedor.example"))
        .await
        .expect("listado");
    assert_eq!(pagina.total, 2);
    let pagina = servicio
        .listar_proveedores(&contable, &buscar("Autónomo de Prueba"))
        .await
        .expect("listado por razón social");
    assert_eq!(pagina.total, 1);
    assert_eq!(pagina.datos[0].id, autonomo_id);
    let r = servicio
        .listar_proveedores(&vendedor, &FiltroListado::default())
        .await;
    assert!(prohibido(&r), "{r:?}");
    let r = servicio
        .listar_proveedores(
            &comprador,
            &FiltroListado {
                tam: 500,
                ..FiltroListado::default()
            },
        )
        .await;
    assert!(no_valido(&r, "tam"), "{r:?}");

    // --- Modificar: el jefe de otro departamento no; cambios parciales y domicilio.
    let r = servicio
        .modificar_proveedor(
            &jefe_ventas,
            id,
            &CambiosProveedor {
                telefono: Some("911222333"),
                ..CambiosProveedor::default()
            },
        )
        .await;
    assert!(prohibido(&r), "{r:?}");
    servicio
        .modificar_proveedor(
            &jefe_compras,
            id,
            &CambiosProveedor {
                telefono: Some("911 222 333"),
                condiciones: Some(""),
                direccion: Some(DatosDireccion {
                    linea1: "Poligono de la Prueba, nave 2",
                    linea2: Some("Muelle 4"),
                    codigo_postal: "29001",
                    localidad: "Málaga",
                    provincia: "Málaga",
                    pais: Some("es"),
                }),
                ..CambiosProveedor::default()
            },
        )
        .await
        .expect("modificación");
    let ficha = servicio
        .consultar_proveedor(&comprador, id)
        .await
        .expect("ficha");
    assert_eq!(ficha.telefono, "911222333");
    assert_eq!(ficha.razon_social, "Suministros de Prueba, S. A.");
    assert!(ficha.condiciones.is_none());
    let d = ficha.direccion.expect("domicilio");
    assert_eq!(
        (d.linea1.as_str(), d.linea2.as_deref(), d.localidad.as_str()),
        ("Poligono de la Prueba, nave 2", Some("Muelle 4"), "Málaga")
    );
    let r = servicio
        .modificar_proveedor(
            &comprador,
            id,
            &CambiosProveedor {
                email: Some("prueba-dos@proveedor.example"),
                ..CambiosProveedor::default()
            },
        )
        .await;
    assert!(conflicto(&r), "{r:?}");
    let r = servicio
        .modificar_proveedor(&comprador, id, &CambiosProveedor::default())
        .await;
    assert!(no_valido(&r, "razon_social"), "{r:?}");

    // --- Baja y reactivación (PI-98).
    let r = servicio.dar_de_baja_proveedor(&contable, id, None).await;
    assert!(prohibido(&r), "{r:?}");
    servicio
        .dar_de_baja_proveedor(&comprador, id, Some(" Cierra el negocio "))
        .await
        .expect("baja");
    let ficha = servicio
        .consultar_proveedor(&comprador, id)
        .await
        .expect("ficha");
    assert_eq!(ficha.estado, "baja");
    assert!(ficha.fecha_baja.is_some());
    assert_eq!(ficha.motivo_baja.as_deref(), Some("Cierra el negocio"));
    let r = servicio.dar_de_baja_proveedor(&comprador, id, None).await;
    assert!(conflicto(&r), "{r:?}");
    let pagina = servicio
        .listar_proveedores(
            &comprador,
            &FiltroListado {
                estado: Some(EstadoFicha::Baja),
                ..buscar("prueba-")
            },
        )
        .await
        .expect("listado de bajas");
    assert_eq!(pagina.total, 1);
    servicio
        .reactivar_proveedor(&comprador, id)
        .await
        .expect("reactivación");
    let ficha = servicio
        .consultar_proveedor(&comprador, id)
        .await
        .expect("ficha");
    assert_eq!(ficha.estado, "alta");
    assert!(ficha.fecha_baja.is_none() && ficha.motivo_baja.is_none());
    let r = servicio.reactivar_proveedor(&comprador, id).await;
    assert!(conflicto(&r), "{r:?}");

    limpiar(&pool).await;
}
