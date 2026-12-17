//! Casos de repositorio e interfaz de terceros con datos ficticios (RF-06).
//! QA-10 (T-TERC-B03): el listado no admite filtrar por población.

use std::future::Future;
use std::panic::resume_unwind;

use ident::ModuloIdent;
use ident::permisos::{RolAsignado, Sujeto};
use nucleo::ErrorNucleo;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use sqlx::MySqlPool;
use terceros::ModuloTerceros;
use terceros::clientes::{CambiosCliente, DatosDireccion, FiltroListado, NuevoCliente};
use terceros::dominio::{self, EstadoFicha, TipoCliente};
use terceros::interfaz::{self, ClienteBreve};
use terceros::proveedores::{CambiosProveedor, NuevoProveedor};
use terceros::servicio::ServicioTerceros;
use terceros::solicitudes::{CorreoDeNoRegistrado, MENSAJE_ACEPTADA_PUNTO};
use tokio::sync::Mutex;

const PREFIJO: &str = "prueba-terceros-repo-";
const CALLE_INICIAL: &str = "prueba-terceros-repo-calle inicial";
const ACTOR: u64 = 900_310;
static TURNO: Mutex<()> = Mutex::const_new(());

async fn limpiar(pool: &MySqlPool) {
    let patron = format!("{PREFIJO}%");
    for sql in [
        "DELETE a FROM nucleo_auditoria a LEFT JOIN terceros_solicitud s \
         ON a.entidad = 'terceros_solicitud' AND a.entidad_id = CAST(s.id AS CHAR) \
         WHERE (a.modulo = 'terceros' AND a.usuario_id = 900310) OR s.email LIKE ?",
        "DELETE FROM terceros_solicitud WHERE email LIKE ?",
        "DELETE FROM terceros_cliente WHERE email LIKE ?",
        "DELETE FROM terceros_proveedor WHERE email LIKE ?",
        "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
        "DELETE FROM ident_usuario WHERE login LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&patron)
            .execute(pool)
            .await
            .expect("limpieza del caso de terceros");
    }
}

async fn probar<F>(caso: impl FnOnce(MySqlPool) -> F)
where
    F: Future<Output = ()> + Send + 'static,
{
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    };
    let _turno = TURNO.lock().await;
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
        .resolver(&["ident".into(), "docs".into(), "terceros".into()])
        .expect("módulos activos");
    bd::migrar(&pool, &activos).await.expect("migraciones");
    limpiar(&pool).await;
    let resultado = tokio::spawn(caso(pool.clone())).await;
    limpiar(&pool).await;
    if let Err(error) = resultado {
        resume_unwind(error.into_panic());
    }
}

fn sujeto(usuario_id: u64) -> Sujeto {
    Sujeto {
        usuario_id,
        activo: true,
        roles: vec![RolAsignado::new("ADMIN", Some("ADM"))],
    }
}

fn correo(sufijo: &str) -> String {
    format!("{PREFIJO}{sufijo}@repo.example")
}

fn dni(numero: u32) -> String {
    let letras = b"TRWAGMYFPDXBNJZSQVHLCKE";
    format!("{numero:08}{}", char::from(letras[(numero % 23) as usize]))
}

fn direccion(linea1: &str) -> DatosDireccion<'_> {
    DatosDireccion {
        linea1,
        linea2: None,
        codigo_postal: "28001",
        localidad: "Villa Ficticia",
        provincia: "Madrid",
        pais: None,
    }
}

fn particular<'a>(documento: &'a str, email: &'a str) -> NuevoCliente<'a> {
    NuevoCliente {
        tipo: TipoCliente::Particular,
        nombre: "Alicia",
        apellidos: Some("De Prueba"),
        documento_fiscal: documento,
        email,
        telefono: "600 310 010",
        direccion: direccion(CALLE_INICIAL),
        es_comercial: None,
        es_logistico: None,
    }
}

async fn preparar_contacto(pool: &MySqlPool, cliente: Option<u64>, proveedor: Option<u64>) -> u64 {
    sqlx::query(
        "INSERT INTO terceros_contacto (cliente_id, proveedor_id, nombre, email) VALUES (?, ?, ?, ?)",
    )
    .bind(cliente)
    .bind(proveedor)
    .bind("Persona de contacto ficticia")
    .bind(correo("contacto"))
    .execute(pool)
    .await
    .expect("contacto asociado")
    .last_insert_id()
}

// T-TERC-B01 · RN-16.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf03_cliente_con_direcciones_y_contactos_conserva_su_ficha() {
    probar(|pool| async move {
        let servicio = ServicioTerceros::new(pool.clone());
        let actor = sujeto(ACTOR);
        let email = correo("cliente");
        let documento = dni(73_220_001);
        let alta = particular(&documento, &email);
        let (id, codigo) = servicio.crear_cliente(&actor, &alta).await.expect("alta");
        let ficha = servicio.consultar_cliente(&actor, id).await.expect("ficha");
        assert_eq!(ficha.estado, "alta");
        assert_eq!(ficha.email, email);
        assert_eq!(ficha.telefono, "600310010");
        assert_eq!(
            ficha.direccion.expect("facturación").linea1,
            alta.direccion.linea1
        );

        let contacto = preparar_contacto(&pool, Some(id), None).await;
        let calle_envio = format!("{PREFIJO}calle de envío");
        let mut conexion = pool.acquire().await.expect("conexión");
        let (envio_id, envio) =
            interfaz::crear_direccion(&mut conexion, &direccion(&calle_envio), ACTOR)
                .await
                .expect("dirección de envío");
        sqlx::query(
            "INSERT INTO terceros_cliente_direccion (cliente_id, direccion_id, tipo, predeterminada) \
             VALUES (?, ?, 'envio', TRUE)",
        )
        .bind(id)
        .bind(envio_id)
        .execute(&mut *conexion)
        .await
        .expect("asocia el envío");

        let email_nuevo = correo("cliente-modificado");
        let calle_nueva = format!("{PREFIJO}nueva facturación");
        servicio
            .modificar_cliente(
                &actor,
                id,
                &CambiosCliente {
                    email: Some(&email_nuevo),
                    telefono: Some("600 310 011"),
                    direccion: Some(direccion(&calle_nueva)),
                    ..CambiosCliente::default()
                },
            )
            .await
            .expect("cambio");
        servicio
            .dar_de_baja_cliente(&actor, id, Some("Cese ficticio"))
            .await
            .expect("baja");
        let ficha = servicio
            .consultar_cliente(&actor, id)
            .await
            .expect("ficha de baja");
        assert_eq!(ficha.estado, "baja");
        assert!(ficha.fecha_baja.is_some());
        assert_eq!(ficha.motivo_baja.as_deref(), Some("Cese ficticio"));
        servicio
            .reactivar_cliente(&actor, id)
            .await
            .expect("reactivación");
        let ficha = servicio
            .consultar_cliente(&actor, id)
            .await
            .expect("ficha reactivada");
        assert_eq!((ficha.id, ficha.codigo), (id, codigo));
        assert_eq!(ficha.estado, "alta");
        assert!(ficha.fecha_baja.is_none() && ficha.motivo_baja.is_none());
        assert_eq!(ficha.email, email_nuevo);
        assert_eq!(ficha.telefono, "600310011");
        assert_eq!(ficha.direccion.expect("facturación").linea1, calle_nueva);
        assert_eq!(
            interfaz::direccion_de_envio_preferida(&mut conexion, id)
                .await
                .expect("envío"),
            Some(envio_id)
        );
        assert_eq!(
            interfaz::direccion(&mut conexion, envio_id)
                .await
                .expect("dirección"),
            Some(envio)
        );
        let email_contacto: Option<String> = sqlx::query_scalar(
            "SELECT email FROM terceros_contacto WHERE id = ? AND cliente_id = ?",
        )
        .bind(contacto)
        .bind(id)
        .fetch_one(&mut *conexion)
        .await
        .expect("contacto conservado");
        assert_eq!(email_contacto, Some(correo("contacto")));
    })
    .await;
}

// T-TERC-B02.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf112_proveedor_con_direccion_y_contactos_conserva_su_ficha() {
    probar(|pool| async move {
        let servicio = ServicioTerceros::new(pool.clone());
        let actor = sujeto(ACTOR);
        let documento = dni(73_220_002);
        let email = correo("proveedor");
        let calle = format!("{PREFIJO}domicilio inicial");
        let alta = NuevoProveedor {
            razon_social: "Suministros Ficticios",
            documento_fiscal: &documento,
            email: &email,
            telefono: "910 310 010",
            direccion: direccion(&calle),
            condiciones: None,
        };
        let (id, codigo) = servicio.crear_proveedor(&actor, &alta).await.expect("alta");
        let ficha = servicio
            .consultar_proveedor(&actor, id)
            .await
            .expect("ficha");
        assert_eq!(ficha.estado, "alta");
        assert_eq!(ficha.email, email);
        assert_eq!(ficha.telefono, "910310010");
        assert_eq!(ficha.direccion.expect("domicilio").linea1, calle);
        let contacto = preparar_contacto(&pool, None, Some(id)).await;

        let email_nuevo = correo("proveedor-modificado");
        let calle_nueva = format!("{PREFIJO}nuevo domicilio");
        servicio
            .modificar_proveedor(
                &actor,
                id,
                &CambiosProveedor {
                    email: Some(&email_nuevo),
                    telefono: Some("910 310 011"),
                    direccion: Some(direccion(&calle_nueva)),
                    ..CambiosProveedor::default()
                },
            )
            .await
            .expect("cambio");
        servicio
            .dar_de_baja_proveedor(&actor, id, Some("Cese ficticio"))
            .await
            .expect("baja");
        let ficha = servicio
            .consultar_proveedor(&actor, id)
            .await
            .expect("ficha de baja");
        assert_eq!(ficha.estado, "baja");
        assert!(ficha.fecha_baja.is_some());
        assert_eq!(ficha.motivo_baja.as_deref(), Some("Cese ficticio"));
        servicio
            .reactivar_proveedor(&actor, id)
            .await
            .expect("reactivación");
        let ficha = servicio
            .consultar_proveedor(&actor, id)
            .await
            .expect("ficha reactivada");
        assert_eq!((ficha.id, ficha.codigo), (id, codigo));
        assert_eq!(ficha.estado, "alta");
        assert!(ficha.fecha_baja.is_none() && ficha.motivo_baja.is_none());
        assert_eq!(ficha.email, email_nuevo);
        assert_eq!(ficha.telefono, "910310011");
        assert_eq!(ficha.direccion.expect("domicilio").linea1, calle_nueva);
        let email_contacto: Option<String> = sqlx::query_scalar(
            "SELECT email FROM terceros_contacto WHERE id = ? AND proveedor_id = ?",
        )
        .bind(contacto)
        .bind(id)
        .fetch_one(&pool)
        .await
        .expect("contacto conservado");
        assert_eq!(email_contacto, Some(correo("contacto")));
    })
    .await;
}

// T-TERC-B03.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "QA-10: el listado de clientes no admite filtrar por poblacion"]
async fn rf114_combina_filtros_de_clientes_y_pagina_sin_perder_filas() {
    probar(|pool| async move {
        let servicio = ServicioTerceros::new(pool);
        let actor = sujeto(ACTOR);
        let poblacion = "Villa Ficticia";
        let texto = format!("{PREFIJO}listado-");
        let mut esperados = Vec::new();
        for (i, sufijo, tipo, localidad, baja) in [
            (0, "listado-0", TipoCliente::Particular, poblacion, false),
            (
                7,
                "listado-poblacion",
                TipoCliente::Particular,
                "Otra Villa",
                false,
            ),
            (1, "listado-1", TipoCliente::Particular, poblacion, false),
            (2, "listado-2", TipoCliente::Particular, poblacion, false),
            (3, "listado-3", TipoCliente::Particular, poblacion, false),
            (
                4,
                "listado-estado",
                TipoCliente::Particular,
                poblacion,
                true,
            ),
            (5, "listado-tipo", TipoCliente::Empresa, poblacion, false),
            (6, "sin-texto", TipoCliente::Particular, poblacion, false),
        ] {
            let email = correo(sufijo);
            let documento = dni(73_220_010 + i);
            let mut alta = particular(&documento, &email);
            alta.tipo = tipo;
            if tipo == TipoCliente::Empresa {
                alta.apellidos = None;
            }
            alta.direccion.localidad = localidad;
            let (id, _) = servicio.crear_cliente(&actor, &alta).await.expect("alta");
            if baja {
                servicio
                    .dar_de_baja_cliente(&actor, id, None)
                    .await
                    .expect("baja");
            }
            if tipo == TipoCliente::Particular
                && localidad == poblacion
                && !baja
                && email.contains(texto.as_str())
            {
                esperados.push(id);
            }
        }

        let mut ids = Vec::new();
        let mut totales = Vec::new();
        for pagina in 1..=2 {
            // Falta pasar también el filtro de población a FiltroListado cuando se implemente.
            let resultado = servicio
                .listar_clientes(
                    &actor,
                    &FiltroListado {
                        estado: Some(EstadoFicha::Alta),
                        tipo: Some(TipoCliente::Particular),
                        buscar: Some(&texto),
                        pagina,
                        tam: 2,
                    },
                )
                .await
                .expect("página de clientes");
            assert_eq!(resultado.datos.len(), 2);
            totales.push(resultado.total);
            ids.extend(resultado.datos.into_iter().map(|fila| fila.id));
        }
        assert_eq!(totales, [4, 4], "solo clientes de {poblacion}");
        assert_eq!(ids, esperados);
    })
    .await;
}

// T-TERC-B04.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pi97_el_nif_duplicado_con_otro_correo_es_un_conflicto() {
    probar(|pool| async move {
        let servicio = ServicioTerceros::new(pool);
        let actor = sujeto(ACTOR);
        let documento = dni(73_220_020);
        servicio
            .crear_cliente(&actor, &particular(&documento, &correo("nif-primero")))
            .await
            .expect("primera alta");
        let repetido = servicio
            .crear_cliente(&actor, &particular(&documento, &correo("nif-segundo")))
            .await;
        assert!(
            matches!(repetido, Err(ErrorNucleo::Conflicto(_))),
            "{repetido:?}"
        );
    })
    .await;
}

async fn usuario_de_prueba(pool: &MySqlPool, sufijo: &str, tipo: &str) -> u64 {
    sqlx::query("INSERT INTO ident_usuario (login, tipo, nombre_visible) VALUES (?, ?, ?)")
        .bind(correo(sufijo))
        .bind(tipo)
        .bind("Usuario ficticio de terceros")
        .execute(pool)
        .await
        .expect("usuario de prueba")
        .last_insert_id()
}

// T-TERC-C01.
// [PROVISIONAL · PI-42] El criterio de aprobación queda a juicio del revisor.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf17_aprobar_solicitud_de_comercio_devuelve_la_direccion_del_punto() {
    probar(|pool| async move {
        let servicio = ServicioTerceros::new(pool.clone());
        let email = correo("comercio");
        let id = servicio
            .recibir_correo_de_no_registrado(&CorreoDeNoRegistrado {
                nombre: "Comercio Ficticio",
                email: &email,
                telefono: Some("910310020"),
                destinatario_usuario_id: None,
                destinatario_email: &correo("buzon"),
                asunto: "Solicitud de punto de recogida",
                texto: "Solicitamos ser punto de recogida.",
            })
            .await
            .expect("solicitud");
        let revisor = usuario_de_prueba(&pool, "revisor", "interno").await;
        let calle = format!("{PREFIJO}local del punto");
        let direccion = dominio::direccion(&calle, None, "28001", "Villa Ficticia", "Madrid", None)
            .expect("dirección válida");
        let documento = dominio::documento_fiscal("B00003103").expect("CIF válido");
        let motivo = "Comercio ficticio revisado";

        let mut tx = pool.begin().await.expect("transacción del punto");
        let pendiente = interfaz::solicitud_bloqueando(&mut tx, id)
            .await
            .expect("consulta")
            .expect("solicitud pendiente");
        assert_eq!(pendiente.estado, "pendiente");
        assert_eq!(pendiente.nombre, "Comercio Ficticio");
        assert_eq!(pendiente.email, email);
        assert_eq!(pendiente.telefono.as_deref(), Some("910310020"));
        let direccion_id = interfaz::aprobar_solicitud_como_punto(
            &mut tx,
            id,
            &direccion,
            &documento,
            Some(motivo),
            revisor,
        )
        .await
        .expect("aprobar como punto");
        assert_eq!(
            interfaz::direccion(&mut tx, direccion_id)
                .await
                .expect("consulta de dirección"),
            Some(direccion)
        );
        let (direccion_anotada, documento_anotado): (u64, String) = sqlx::query_as(
            "SELECT direccion_id, documento_fiscal FROM terceros_solicitud WHERE id = ?",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .expect("datos para el punto");
        assert_eq!(direccion_anotada, direccion_id);
        assert_eq!(documento_anotado, documento);
        tx.commit().await.expect("confirma la aprobación");

        let solicitud = servicio
            .consultar_solicitud(&sujeto(revisor), id)
            .await
            .expect("solicitud");
        assert_eq!(solicitud.estado, "aprobada");
        assert_eq!(solicitud.tipo.as_deref(), Some("punto_recogida"));
        assert_eq!(solicitud.motivo_resolucion.as_deref(), Some(motivo));
        assert_eq!(solicitud.revisada_por, Some(revisor));
        assert!(
            solicitud
                .mensajes
                .iter()
                .any(|m| m.texto == MENSAJE_ACEPTADA_PUNTO)
        );
    })
    .await;
}

// T-TERC-C02.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf98_correo_de_remitente_no_registrado_abre_solicitud_y_conversacion() {
    probar(|pool| async move {
        let servicio = ServicioTerceros::new(pool);
        let email = correo("remitente");
        let destinatario = correo("buzon");
        let correo = CorreoDeNoRegistrado {
            nombre: "Remitente Ficticio",
            email: &email,
            telefono: None,
            destinatario_usuario_id: None,
            destinatario_email: &destinatario,
            asunto: "Solicitud de colaboración",
            texto: "Queremos presentar nuestro comercio ficticio.",
        };
        let id = servicio
            .recibir_correo_de_no_registrado(&correo)
            .await
            .expect("solicitud");
        let solicitud = servicio
            .consultar_solicitud(&sujeto(ACTOR), id)
            .await
            .expect("conversación");
        assert_eq!(solicitud.estado, "pendiente");
        assert_eq!(solicitud.origen, "correo");
        assert_eq!(solicitud.email, email);
        assert_eq!(
            solicitud.destinatario_email.as_deref(),
            Some(destinatario.as_str())
        );
        assert_eq!(solicitud.asunto.as_deref(), Some(correo.asunto));
        assert_eq!(solicitud.texto.as_deref(), Some(correo.texto));
        // El primer correo queda en la propia solicitud; los siguientes del mismo
        // remitente se añaden a su conversación.
        assert!(solicitud.mensajes.is_empty());

        let segundo = CorreoDeNoRegistrado {
            asunto: "Más datos",
            texto: "Adjuntamos la dirección del comercio ficticio.",
            ..correo
        };
        let mismo = servicio
            .recibir_correo_de_no_registrado(&segundo)
            .await
            .expect("segundo correo");
        assert_eq!(mismo, id);
        let solicitud = servicio
            .consultar_solicitud(&sujeto(ACTOR), id)
            .await
            .expect("conversación");
        assert_eq!(solicitud.mensajes.len(), 1);
        let mensaje = &solicitud.mensajes[0];
        assert_eq!(mensaje.autor, "solicitante");
        assert_eq!(mensaje.autor_usuario_id, None);
        assert_eq!(
            mensaje.texto,
            format!("{}\n\n{}", segundo.asunto, segundo.texto)
        );
    })
    .await;
}

// T-TERC-C03.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf03_interfaz_devuelve_clientes_breves_y_omite_ids_inexistentes() {
    probar(|pool| async move {
        let servicio = ServicioTerceros::new(pool.clone());
        let actor = sujeto(ACTOR);
        let usuario = usuario_de_prueba(&pool, "cliente-portal", "cliente").await;
        let mut esperados = Vec::new();
        for (numero, sufijo, comercial) in [
            (73_220_022, "breve-comercial", true),
            (73_220_023, "breve-logistico", false),
        ] {
            let documento = dni(numero);
            let email = correo(sufijo);
            let mut alta = particular(&documento, &email);
            alta.es_comercial = Some(comercial);
            alta.es_logistico = Some(!comercial);
            let (id, codigo) = servicio.crear_cliente(&actor, &alta).await.expect("alta");
            let usuario_id = comercial.then_some(usuario);
            if let Some(usuario_id) = usuario_id {
                sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
                    .bind(usuario_id)
                    .bind(id)
                    .execute(&pool)
                    .await
                    .expect("vincula la cuenta del portal para la consulta");
            }
            esperados.push(ClienteBreve {
                id,
                codigo,
                nombre: "Alicia De Prueba".into(),
                estado: "alta".into(),
                es_comercial: comercial,
                usuario_id,
            });
        }
        let mut conexion = pool.acquire().await.expect("conexión");
        let vinculado = interfaz::cliente_de_usuario(&mut conexion, usuario)
            .await
            .expect("consulta por cuenta");
        assert_eq!(vinculado.as_ref(), esperados.first());
        for esperado in &esperados {
            let breve = interfaz::cliente(&mut conexion, esperado.id)
                .await
                .expect("consulta");
            assert_eq!(breve.as_ref(), Some(esperado));
        }
        assert_eq!(
            interfaz::cliente(&mut conexion, u64::MAX)
                .await
                .expect("ausente"),
            None
        );
        let ids = [esperados[1].id, u64::MAX, esperados[0].id];
        let mut breves = interfaz::clientes(&mut conexion, &ids)
            .await
            .expect("consulta en lote");
        breves.sort_unstable_by_key(|cliente| cliente.id);
        assert_eq!(breves, esperados);
        assert!(
            interfaz::clientes(&mut conexion, &[u64::MAX])
                .await
                .expect("ausentes")
                .is_empty()
        );
        let condiciones = interfaz::condiciones_cobro(&mut conexion, ids[0], false)
            .await
            .expect("consulta de condiciones")
            .expect("condiciones del cliente");
        assert_eq!(condiciones.cliente_id, ids[0]);
        assert!(
            interfaz::condiciones_cobro(&mut conexion, u64::MAX, false)
                .await
                .expect("condiciones de cliente inexistente")
                .is_none()
        );
    })
    .await;
}
