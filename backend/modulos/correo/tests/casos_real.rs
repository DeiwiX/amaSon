//! Repositorio e interfaces de correo contra MariaDB (AMASON_BD_URL_PRUEBAS).
//! El alta HTTP del punto (C02) y la consulta HTTP de docs (C03) están en correo_casos_real.rs.
//! QA-51: papelera pierde la carpeta anterior. QA-52: el correo de un cliente abre solicitud.

use std::future::Future;
use std::sync::Arc;

use chrono::Utc;
use correo::borradores::{Borrador, FicheroAdjunto};
use correo::dominio::Carpeta;
use correo::mensajes::{CorreoExterno, FiltroCarpeta, NuevoCorreo, Recepcion};
use correo::repositorio::{self as repo, DatosMensaje};
use correo::servicio::ServicioCorreo;
use docs::almacen::Almacen;
use ident::permisos::Sujeto;
use ident::repositorio::TipoUsuario;
use ident::servicio::{NuevoUsuario, ServicioIdent};
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use sqlx::MySqlPool;
use terceros::clientes::DatosDireccion;
use terceros::proveedores::NuevoProveedor;
use terceros::servicio::ServicioTerceros;
use terceros::solicitudes::FiltroListado;

static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const PATRON: &str = "prueba-correo-mod-%";
const CLAVE: &str = "clave-inicial-de-prueba";

struct Entorno {
    pool: MySqlPool,
    correo: ServicioCorreo,
    terceros: ServicioTerceros,
    ident: ServicioIdent,
    almacen: Almacen,
}

fn direccion(nombre: &str) -> String {
    format!("prueba-correo-mod-{nombre}@amason.example")
}

impl Entorno {
    async fn sujeto(&self, id: u64) -> Sujeto {
        let mut conexion = self.pool.acquire().await.expect("conexión");
        ident::interfaz::sujeto_de_usuario(&mut conexion, id)
            .await
            .expect("sujeto")
            .expect("usuario activo")
    }

    async fn raiz(&self) -> Sujeto {
        let id = self
            .ident
            .crear_primer_superadministrador(&direccion("raiz"), "Raíz de prueba", CLAVE)
            .await
            .expect("superadministrador");
        self.sujeto(id).await
    }

    async fn alta(
        &self,
        raiz: &Sujeto,
        email: &str,
        tipo: TipoUsuario,
        rol: &str,
        departamento: Option<&str>,
    ) -> Sujeto {
        let id = self
            .ident
            .crear_usuario(
                raiz,
                &NuevoUsuario {
                    login: email,
                    nombre_visible: "Cuenta de prueba",
                    tipo,
                    rol,
                    departamento,
                    clave_inicial: CLAVE,
                },
            )
            .await
            .expect("alta");
        self.sujeto(id).await
    }

    async fn trabajador(&self, raiz: &Sujeto, email: &str) -> Sujeto {
        self.alta(raiz, email, TipoUsuario::Interno, "VENTAS", Some("VENT"))
            .await
    }

    async fn limpiar(&self) {
        for sql in [
            // Las copias para responsables pueden acabar en buzones ajenos a la prueba.
            "DELETE m FROM correo_mensaje m JOIN correo_participante p ON p.mensaje_id = m.id \
             WHERE p.tipo = 'de' AND p.email LIKE ?",
            "DELETE m FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id WHERE b.direccion LIKE ?",
            "DELETE FROM correo_buzon WHERE direccion LIKE ?",
            "DELETE FROM docs_documento WHERE nombre LIKE ?",
            "DELETE h FROM puntos_horario h JOIN puntos_punto p ON p.id = h.punto_id WHERE p.email LIKE ?",
            "DELETE FROM puntos_punto WHERE email LIKE ?",
            "DELETE FROM terceros_solicitud WHERE email LIKE ?",
            "DELETE FROM terceros_proveedor WHERE email LIKE ?",
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            "DELETE r FROM ident_usuario_rol r JOIN ident_usuario u ON u.id = r.usuario_id WHERE u.login LIKE ?",
            "DELETE FROM ident_usuario WHERE login LIKE ?",
        ] {
            sqlx::query(sql)
                .bind(PATRON)
                .execute(&self.pool)
                .await
                .expect("limpieza");
        }
    }
}

async fn probar<F, Fut>(caso: F)
where
    F: FnOnce(Arc<Entorno>) -> Fut,
    Fut: Future<Output = ()> + Send + 'static,
{
    let _turno = TURNO.lock().await;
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
    registro.registrar(ident::ModuloIdent).expect("ident");
    registro.registrar(docs::ModuloDocs).expect("docs");
    registro
        .registrar(terceros::ModuloTerceros)
        .expect("terceros");
    registro.registrar(puntos::ModuloPuntos).expect("puntos");
    registro.registrar(correo::ModuloCorreo).expect("correo");
    let activos = registro
        .resolver(&["ident", "docs", "terceros", "puntos", correo::CODIGO].map(str::to_string))
        .expect("módulos");
    bd::migrar(&pool, &activos).await.expect("migra");

    let directorio = std::env::temp_dir().join(format!("prueba-correo-mod-{}", std::process::id()));
    let e = Arc::new(Entorno {
        correo: ServicioCorreo::new(pool.clone()),
        terceros: ServicioTerceros::new(pool.clone()),
        ident: ServicioIdent::new(pool.clone()),
        almacen: Almacen::new(&directorio),
        pool,
    });
    e.limpiar().await;
    let resultado = tokio::spawn(caso(Arc::clone(&e))).await;
    e.limpiar().await;
    if directorio.exists() {
        std::fs::remove_dir_all(&directorio).expect("limpiar el almacén temporal");
    }
    resultado.expect("caso de correo");
}

fn entrante<'a>(de: &'a str, para: &'a str, asunto: &'a str) -> CorreoExterno<'a> {
    CorreoExterno {
        nombre: "Remitente ficticio",
        email: de,
        telefono: None,
        para,
        asunto,
        cuerpo: "Buenos días. Confirmo la reunión del martes.",
    }
}

async fn entrada(e: &Entorno, actor: &Sujeto, asunto: &str) -> Vec<correo::mensajes::Mensaje> {
    e.correo
        .listar_carpeta(
            actor,
            &FiltroCarpeta {
                buzon: None,
                carpeta: Carpeta::Entrada,
                solo_no_leidos: false,
                buscar: Some(asunto),
                pagina: 1,
                tam: 20,
            },
        )
        .await
        .expect("bandeja de entrada")
        .datos
}

#[tokio::test]
async fn rf93_totales_y_no_leidos_por_carpeta() {
    // T-CORREO-B01
    probar(|e| async move {
        let actor = e.raiz().await;
        e.correo.mi_buzon(&actor).await.expect("buzón");
        let mut conexion = e.pool.acquire().await.expect("conexión");
        let buzon = repo::buzon_de_usuario(&mut conexion, actor.usuario_id)
            .await
            .expect("consulta")
            .expect("buzón");
        let esperados = [
            ("entrada", 2, 1),
            ("enviados", 1, 0),
            ("borradores", 1, 0),
            ("archivo", 2, 1),
            ("spam", 1, 1),
            ("papelera", 1, 0),
        ];
        for (carpeta, total, no_leidos) in esperados {
            for n in 0..total {
                let id = format!("<prueba-correo-mod-{carpeta}-{n}@amason.example>");
                repo::crear_mensaje(
                    &mut conexion,
                    &DatosMensaje {
                        buzon_id: buzon.id,
                        sentido: if matches!(carpeta, "enviados" | "borradores") {
                            "saliente"
                        } else {
                            "entrante"
                        },
                        message_id: &id,
                        hilo_id: &id,
                        asunto: "prueba-correo-mod-totales",
                        cuerpo: "Mensaje ficticio.",
                        momento: Utc::now(),
                        carpeta,
                        leido: n >= no_leidos,
                        puntuacion_spam: None,
                        creado_por: Some(actor.usuario_id),
                    },
                )
                .await
                .expect("crear copia");
            }
        }
        let totales = e.correo.totales(&actor, None).await.expect("totales");
        let contados: Vec<_> = totales
            .iter()
            .map(|t| (t.carpeta.como_texto(), t.total, t.no_leidos))
            .collect();
        assert_eq!(contados, esperados);
    })
    .await;
}

async fn enviar(
    e: &Entorno,
    actor: &Sujeto,
    para: &str,
    asunto: &str,
    responde_a: Option<u64>,
) -> u64 {
    e.correo
        .enviar(
            actor,
            &NuevoCorreo {
                para: &[para.to_owned()],
                cc: &[],
                asunto,
                cuerpo: "Mensaje ficticio.",
                responde_a,
                desde: None,
            },
        )
        .await
        .expect("enviar")
}

#[tokio::test]
async fn rf93_agrupa_respuestas_por_hilo_y_buzon() {
    // T-CORREO-B02
    probar(|e| async move {
        let raiz = e.raiz().await;
        let ana_email = direccion("ana");
        let luis_email = direccion("luis");
        let ana = e.trabajador(&raiz, &ana_email).await;
        let luis = e.trabajador(&raiz, &luis_email).await;
        let asunto = "prueba-correo-mod-reunion";
        let original = enviar(&e, &ana, &luis_email, asunto, None).await;
        let recibido = &entrada(&e, &luis, asunto).await[0];
        let respuesta = enviar(
            &e,
            &luis,
            &ana_email,
            "prueba-correo-mod-respuesta",
            Some(recibido.id),
        )
        .await;
        enviar(&e, &ana, &luis_email, asunto, None).await;

        let mut conexion = e.pool.acquire().await.expect("conexión");
        let buzon = repo::buzon_de_usuario(&mut conexion, luis.usuario_id)
            .await
            .expect("consulta")
            .expect("buzón");
        let filas = repo::mensajes_de_hilo(&mut conexion, buzon.id, &recibido.hilo)
            .await
            .expect("hilo");
        assert_eq!(
            filas.iter().map(|m| m.id).collect::<Vec<_>>(),
            [recibido.id, respuesta]
        );
        let hilo = e
            .correo
            .hilo(&ana, None, original)
            .await
            .expect("hilo en el otro buzón");
        assert_eq!(hilo.len(), 2);
        assert!(hilo.iter().all(|m| m.hilo == recibido.hilo));
    })
    .await;
}

#[tokio::test]
async fn rnf08_papelera_conserva_el_mensaje_y_su_carpeta() {
    // T-CORREO-B03
    probar(|e| async move {
        let raiz = e.raiz().await;
        let de = e.trabajador(&raiz, &direccion("ana")).await;
        let para_email = direccion("luis");
        let para = e.trabajador(&raiz, &para_email).await;
        let asunto = "prueba-correo-mod-papelera";
        enviar(&e, &de, &para_email, asunto, None).await;
        let id = entrada(&e, &para, asunto).await[0].id;
        e.correo
            .enviar_a_papelera(&para, None, id)
            .await
            .expect("papelera");
        assert_eq!(
            e.correo.leer(&para, None, id).await.expect("copia").carpeta,
            "papelera"
        );
        e.correo
            .restaurar(&para, None, id)
            .await
            .expect("restaurar");
        assert_eq!(
            e.correo.leer(&para, None, id).await.expect("copia").carpeta,
            "entrada"
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "QA-51: restaurar devuelve un mensaje archivado a entrada"]
async fn rnf08_restaura_un_correo_a_su_carpeta_original() {
    // T-CORREO-B03
    probar(|e| async move {
        let raiz = e.raiz().await;
        let de = e.trabajador(&raiz, &direccion("ana")).await;
        let para_email = direccion("luis");
        let para = e.trabajador(&raiz, &para_email).await;
        let asunto = "prueba-correo-mod-restaurar";
        enviar(&e, &de, &para_email, asunto, None).await;
        let id = entrada(&e, &para, asunto).await[0].id;
        e.correo
            .mover_a_carpeta(&para, None, id, Carpeta::Archivo)
            .await
            .expect("archivar");
        e.correo
            .enviar_a_papelera(&para, None, id)
            .await
            .expect("papelera");
        e.correo
            .restaurar(&para, None, id)
            .await
            .expect("restaurar");
        assert_eq!(
            e.correo.leer(&para, None, id).await.expect("copia").carpeta,
            "archivo"
        );
    })
    .await;
}

#[tokio::test]
async fn rf98_el_remitente_nuevo_abre_una_solicitud() {
    // T-CORREO-C01
    probar(|e| async move {
        let raiz = e.raiz().await;
        let email = "prueba-correo-mod-solicitante@externo.example";
        let para_email = direccion("luis");
        let para = e.trabajador(&raiz, &para_email).await;
        let asunto = "prueba-correo-mod-consulta";
        assert_eq!(
            e.correo
                .recibir_externo(&entrante(email, &para_email, asunto))
                .await
                .expect("recepción"),
            Recepcion::Solicitud
        );
        let filtro = FiltroListado {
            buscar: Some(email),
            ..FiltroListado::default()
        };
        let solicitudes = e
            .terceros
            .listar_solicitudes(&raiz, &filtro)
            .await
            .expect("solicitudes");
        assert_eq!(solicitudes.total, 1);
        assert_eq!(solicitudes.datos[0].email, email);
        assert_eq!(solicitudes.datos[0].origen, "correo");
        assert_eq!(
            solicitudes.datos[0].destinatario_email.as_deref(),
            Some(para_email.as_str())
        );
        assert!(entrada(&e, &para, asunto).await.is_empty());
        assert!(matches!(
            e.terceros.listar_solicitudes(&para, &filtro).await,
            Err(nucleo::ErrorNucleo::Prohibido { .. })
        ));
    })
    .await;
}

#[tokio::test]
async fn rf93_el_adjunto_es_un_documento_versionado_de_docs() {
    // T-CORREO-C03
    probar(|e| async move {
        let actor = e.raiz().await;
        let id = e
            .correo
            .crear_borrador(
                &actor,
                &Borrador {
                    para: &[],
                    cc: &[],
                    asunto: "prueba-correo-mod-documento",
                    cuerpo: "Mensaje ficticio.",
                    responde_a: None,
                    desde: None,
                },
            )
            .await
            .expect("borrador");
        let nombre = "prueba-correo-mod-ficha.txt";
        let datos = b"Documento ficticio.";
        let doc = e
            .correo
            .adjuntar(
                &actor,
                None,
                id,
                &e.almacen,
                &FicheroAdjunto {
                    nombre,
                    tipo_mime: Some("text/plain"),
                    contenido: datos,
                },
            )
            .await
            .expect("adjuntar");
        let mut conexion = e.pool.acquire().await.expect("conexión");
        let (ficha, contenido) =
            docs::interfaz::contenido_documento(&mut conexion, &e.almacen, doc)
                .await
                .expect("documento guardado en docs");
        assert_eq!(ficha.id, doc);
        assert_eq!(ficha.nombre, nombre);
        assert_eq!(ficha.tipo_mime, "text/plain");
        assert_eq!(ficha.version_actual, 1);
        assert_eq!(contenido.as_slice(), datos);
        let borrador = e.correo.leer(&actor, None, id).await.expect("borrador");
        assert_eq!(borrador.adjuntos[0].documento_id, doc);
    })
    .await;
}

#[tokio::test]
async fn rf96_un_colaborador_solo_entrega_al_trabajador_indicado() {
    // T-CORREO-C04
    probar(|e| async move {
        let raiz = e.raiz().await;
        let para_email = direccion("luis");
        let para = e.trabajador(&raiz, &para_email).await;
        let otra = e.trabajador(&raiz, &direccion("ana")).await;
        let email = "prueba-correo-mod-proveedor@externo.example";
        e.terceros
            .crear_proveedor(
                &raiz,
                &NuevoProveedor {
                    razon_social: "Proveedor ficticio",
                    documento_fiscal: "76543210S",
                    email,
                    telefono: "910000019",
                    direccion: DatosDireccion {
                        linea1: "prueba-correo-mod-calle 19",
                        linea2: None,
                        codigo_postal: "28001",
                        localidad: "Madrid",
                        provincia: "Madrid",
                        pais: None,
                    },
                    condiciones: None,
                },
            )
            .await
            .expect("proveedor");
        let asunto = "prueba-correo-mod-proveedor";
        assert_eq!(
            e.correo
                .recibir_externo(&entrante(email, &para_email, asunto))
                .await
                .expect("recepción"),
            Recepcion::Entregado
        );
        let recibidos = entrada(&e, &para, asunto).await;
        assert_eq!(recibidos.len(), 1);
        assert_eq!(recibidos[0].de.as_ref().expect("remitente").correo, email);
        assert!(entrada(&e, &otra, asunto).await.is_empty());
        assert!(entrada(&e, &raiz, asunto).await.is_empty());
    })
    .await;
}

#[tokio::test]
async fn rn21_un_cliente_del_portal_no_tiene_buzon() {
    // T-CORREO-C05
    probar(|e| async move {
        let raiz = e.raiz().await;
        let cliente = e
            .alta(
                &raiz,
                "prueba-correo-mod-cliente@externo.example",
                TipoUsuario::Cliente,
                "CLIENTE",
                None,
            )
            .await;
        assert!(matches!(
            e.correo.mi_buzon(&cliente).await,
            Err(nucleo::ErrorNucleo::Prohibido { .. })
        ));
        let mut conexion = e.pool.acquire().await.expect("conexión");
        assert!(
            repo::buzon_de_usuario(&mut conexion, cliente.usuario_id)
                .await
                .expect("consulta")
                .is_none()
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "QA-52: el correo externo de un cliente del portal abre solicitud"]
async fn rn21_el_correo_de_un_cliente_del_portal_no_abre_solicitud() {
    // T-CORREO-C05
    probar(|e| async move {
        let raiz = e.raiz().await;
        let email = "prueba-correo-mod-cliente@externo.example";
        e.alta(&raiz, email, TipoUsuario::Cliente, "CLIENTE", None)
            .await;
        e.correo
            .recibir_externo(&entrante(
                email,
                &direccion("raiz"),
                "prueba-correo-mod-portal",
            ))
            .await
            .expect("recepción");
        let filtro = FiltroListado {
            buscar: Some(email),
            ..FiltroListado::default()
        };
        let solicitudes = e
            .terceros
            .listar_solicitudes(&raiz, &filtro)
            .await
            .expect("solicitudes");
        assert_eq!(solicitudes.total, 0);
    })
    .await;
}

#[tokio::test]
async fn pi114_la_vista_solo_reconoce_puntos_de_recogida_de_alta() {
    // T-CORREO-C02
    probar(|e| async move {
        let raiz = e.raiz().await;
        let email = "prueba-correo-mod-punto@externo.example";
        let solicitud = e
            .terceros
            .recibir_correo_de_no_registrado(&terceros::solicitudes::CorreoDeNoRegistrado {
                nombre: "Comercio ficticio",
                email,
                telefono: None,
                destinatario_usuario_id: None,
                destinatario_email: &direccion("raiz"),
                asunto: "prueba-correo-mod-punto",
                texto: "Solicito el alta como punto de recogida.",
            })
            .await
            .expect("solicitud pendiente");
        let puntos = puntos::servicio::ServicioPuntos::new(e.pool.clone());
        let (punto, _) = puntos
            .crear_punto(
                &raiz,
                &puntos::puntos::NuevoPunto {
                    solicitud_id: solicitud,
                    nombre_comercio: None,
                    documento_fiscal: "76543213H",
                    persona_contacto: None,
                    telefono: None,
                    direccion: DatosDireccion {
                        linea1: "prueba-correo-mod-calle 21",
                        linea2: None,
                        codigo_postal: "28001",
                        localidad: "Madrid",
                        provincia: "Madrid",
                        pais: None,
                    },
                    capacidad_maxima: 5,
                    dias_custodia: None,
                    comision_centimos: None,
                    comision_moneda: None,
                    usuario_id: None,
                    horarios: vec![],
                    motivo: None,
                },
            )
            .await
            .expect("alta del punto");
        let mut conexion = e.pool.acquire().await.expect("conexión");
        assert_eq!(
            repo::clases_de_externo(&mut conexion, email)
                .await
                .expect("colaborador"),
            ["punto_recogida"]
        );
        drop(conexion);

        puntos
            .dar_de_baja_punto(&raiz, punto, None)
            .await
            .expect("baja del punto");
        let mut conexion = e.pool.acquire().await.expect("conexión");
        assert!(
            repo::clases_de_externo(&mut conexion, email)
                .await
                .expect("consulta")
                .is_empty()
        );
    })
    .await;
}
