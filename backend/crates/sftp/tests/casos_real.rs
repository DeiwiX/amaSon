//! SFTP de docs contra MariaDB (AMASON_BD_URL_PRUEBAS), con cliente SSH real en loopback.
//! Los registros y la clave de host son ficticios y los ficheros van al directorio temporal.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use chrono::Utc;
use docs::almacen::Almacen;
use docs::asignaciones::NuevoDestinatario;
use docs::carpetas::NuevaCarpeta;
use docs::documentos::{FiltroListado, NuevoDocumento};
use docs::privilegios::Nivel;
use docs::servicio::ServicioDocs;
use ident::permisos::{RolAsignado, Sujeto};
use ident::repositorio::{self, AltaUsuario, TipoSesion, TipoUsuario};
use ident::servicio::{NuevoUsuario, Origen, ServicioIdent};
use nucleo::ErrorNucleo;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::registro::RegistroModulos;
use russh::client;
use russh::keys::PublicKeyOrCertificate;
use russh_sftp::client::SftpSession;
use sqlx::MySqlPool;

const PREFIJO: &str = "prueba-docs-sftp-";
const AUTOR: &str = "prueba-docs-sftp-autor@amason.example";
const VENTAS: &str = "prueba-docs-sftp-ventas@amason.example";
const COMPRAS: &str = "prueba-docs-sftp-compras@amason.example";
const CARPETA: &str = "prueba-docs-sftp-carpeta";
const ADMIN: &str = "prueba-docs-sftp-admin@amason.example";
const OTRO: &str = "prueba-docs-sftp-otro@amason.example";
/// Carpeta de primer nivel sin departamento, como «Clientes y empresas» (RF-150).
const COMUN: &str = "prueba-docs-sftp-clientes";
const CLAVE_INICIAL: &str = "clave-inicial-de-prueba";
const CLAVE_NUEVA: &str = "otra-clave-bastante-larga";
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Entorno {
    pool: MySqlPool,
    docs: ServicioDocs,
    root: Sujeto,
    direccion: SocketAddr,
}

async fn limpiar(pool: &MySqlPool, ruta: &Path) {
    let patron = format!("{PREFIJO}%");
    for sql in [
        "DELETE FROM docs_documento WHERE nombre LIKE ?",
        // Primero las subcarpetas, que la clave foránea del padre no deja borrar antes.
        "DELETE FROM docs_carpeta WHERE carpeta_padre_id IN \
         (SELECT id FROM (SELECT id FROM docs_carpeta WHERE nombre LIKE ?) x)",
        "DELETE FROM docs_carpeta WHERE nombre LIKE ?",
        "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login LIKE ?",
        // Se borran también las asignaciones concedidas por el autor ficticio.
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE ?",
        "DELETE FROM ident_usuario WHERE login LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&patron)
            .execute(pool)
            .await
            .expect("limpieza");
    }
    match std::fs::remove_dir_all(ruta) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => panic!("limpieza del almacén: {e}"),
    }
}

fn origen() -> Origen<'static> {
    Origen {
        tipo: TipoSesion::Aplicacion,
        ip: Some("127.0.0.1"),
        agente: Some("prueba-docs-sftp"),
    }
}

async fn sesion_aplicacion(ident: &ServicioIdent, login: &str) -> Sujeto {
    let ahora = Utc::now();
    let sesion = ident
        .iniciar_sesion(login, CLAVE_INICIAL, origen(), ahora)
        .await
        .expect("sesión");
    let valida = ident
        .validar_sesion(&sesion.token, ahora)
        .await
        .expect("sesión válida");
    ident
        .cambiar_clave(&valida, CLAVE_INICIAL, CLAVE_NUEVA, ahora)
        .await
        .expect("cambio de contraseña");
    ident
        .cerrar_sesion(&sesion.token, ahora)
        .await
        .expect("cierre de sesión");
    valida.sujeto
}

struct Cliente;

impl client::Handler for Cliente {
    type Error = russh::Error;

    async fn check_server_key(&mut self, _: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        // El puerto de loopback y el servidor con clave efímera son propios de la prueba.
        Ok(true)
    }
}

async fn conectar(
    direccion: SocketAddr,
    login: &str,
    clave: &str,
) -> Option<(client::Handle<Cliente>, SftpSession)> {
    let mut sesion = client::connect(Arc::new(client::Config::default()), direccion, Cliente)
        .await
        .expect("conexión SSH");
    let auth = sesion
        .authenticate_password(login, clave)
        .await
        .expect("autenticación");
    if !auth.success() {
        return None;
    }
    let canal = sesion.channel_open_session().await.expect("canal");
    canal
        .request_subsystem(true, "sftp")
        .await
        .expect("subsistema");
    let sftp = SftpSession::new(canal.into_stream()).await.expect("SFTP");
    Some((sesion, sftp))
}

async fn nombres(sftp: &SftpSession, ruta: &str) -> Vec<String> {
    sftp.read_dir(ruta)
        .await
        .expect("listado SFTP")
        .map(|e| e.file_name().to_string())
        .collect()
}

async fn probar<F, Fut>(caso: F)
where
    F: FnOnce(Arc<Entorno>) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let _turno = TURNO.lock().await;
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 4,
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

    let temporal = std::env::temp_dir().join(format!("{PREFIJO}{}", std::process::id()));
    limpiar(&pool, &temporal).await;
    std::fs::create_dir_all(&temporal).expect("directorio temporal");
    let clave = sftp::clave_del_servidor(&temporal.join("host")).expect("clave efímera");
    let almacen = Almacen::new(temporal.join("docs"));
    let oyente = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let direccion = oyente.local_addr().expect("dirección");
    let servidor = sftp::ServidorSftp::new(pool.clone(), almacen.clone());
    let tarea = tokio::spawn(servidor.servir(oyente, sftp::configuracion(clave)));

    let pool_caso = pool.clone();
    let resultado = tokio::spawn(async move {
        let usuario_id = repositorio::crear_usuario(
            &mut pool_caso.acquire().await.expect("conexión"),
            &AltaUsuario {
                login: AUTOR,
                tipo: TipoUsuario::Interno,
                nombre_visible: "Autor ficticio de SFTP",
                clave_hash: "cuenta-de-prueba-sin-acceso",
                creado_por: None,
            },
        )
        .await
        .expect("autor");
        let e = Arc::new(Entorno {
            root: Sujeto {
                usuario_id,
                activo: true,
                roles: vec![RolAsignado::new("ADMIN", Some("ADM"))],
            },
            docs: ServicioDocs::new(pool_caso.clone(), almacen),
            pool: pool_caso,
            direccion,
        });
        caso(e).await;
    })
    .await;
    tarea.abort();
    let _ = tarea.await;
    limpiar(&pool, &temporal).await;
    if let Err(fallo) = resultado {
        std::panic::resume_unwind(fallo.into_panic());
    }
}

impl Entorno {
    async fn usuario(&self, login: &str, rol: &str, departamento: &str) -> Sujeto {
        let ident = ServicioIdent::new(self.pool.clone());
        ident
            .crear_usuario(
                &self.root,
                &NuevoUsuario {
                    login,
                    nombre_visible: "Usuario SFTP ficticio",
                    tipo: TipoUsuario::Interno,
                    rol,
                    departamento: Some(departamento),
                    clave_inicial: CLAVE_INICIAL,
                },
            )
            .await
            .expect("alta");
        sesion_aplicacion(&ident, login).await
    }

    async fn carpeta(&self, vendedor: &Sujeto) -> u64 {
        let carpeta = self
            .docs
            .crear_carpeta(
                &self.root,
                &NuevaCarpeta {
                    nombre: CARPETA,
                    carpeta_padre_id: None,
                    departamento: Some("VENT"),
                },
            )
            .await
            .expect("carpeta de ventas");
        self.docs
            .asignar_privilegio(
                &self.root,
                carpeta,
                NuevoDestinatario::Usuario(vendedor.usuario_id),
                Nivel::Gestionar,
            )
            .await
            .expect("privilegio personal de ventas");
        carpeta
    }

    async fn entrar(&self, login: &str) -> (client::Handle<Cliente>, SftpSession) {
        conectar(self.direccion, login, CLAVE_NUEVA)
            .await
            .expect("acceso SFTP")
    }
}

#[tokio::test]
async fn rf141_sftp_rechaza_la_contrasena_incorrecta() {
    // T-DOCS-G01
    // \`documentos_por_sftp\` también cubre la cuenta corporativa y el cambio inicial.
    probar(|e| async move {
        e.usuario(VENTAS, "VENTAS", "VENT").await;
        assert!(
            conectar(e.direccion, VENTAS, "clave-ficticia-incorrecta")
                .await
                .is_none()
        );
        let (_ssh, sftp) = e.entrar(VENTAS).await;
        assert_eq!(sftp.canonicalize(".").await.expect("sesión operativa"), "/");
    })
    .await;
}

#[tokio::test]
async fn rf141_sftp_y_la_aplicacion_comparten_ficheros_y_versiones() {
    // T-DOCS-G02
    probar(|e| async move {
        let vendedor = e.usuario(VENTAS, "VENTAS", "VENT").await;
        let c = e.carpeta(&vendedor).await;
        let (_ssh, sftp) = e.entrar(VENTAS).await;
        let nombre = format!("{PREFIJO}albaran.pdf");
        let ruta = format!("/VENT/{CARPETA}/{nombre}");
        let primera = b"%PDF-1.4 primera copia \x00\xFF";
        let segunda = b"%PDF-1.4 segunda copia \x00\x80";

        // ServicioDocs es el mismo punto de entrada que usan los handlers HTTP.
        let doc = e
            .docs
            .subir_documento(
                &vendedor,
                &NuevoDocumento {
                    nombre: &nombre,
                    carpeta_id: c,
                    tipo_mime: Some("application/pdf"),
                    sensible: false,
                    propiedades: None,
                    comentario: None,
                },
                primera.to_vec(),
            )
            .await
            .expect("subida desde la aplicación");
        assert_eq!(
            sftp.read(ruta.as_str()).await.expect("descarga SFTP"),
            primera
        );
        sftp.write(ruta.as_str(), segunda)
            .await
            .expect("escritura SFTP");
        let descarga = e
            .docs
            .descargar_documento(&vendedor, doc, None)
            .await
            .expect("descarga de docs");
        assert_eq!(descarga.contenido, segunda);
        assert_eq!(descarga.numero, 2);
        let anterior = e
            .docs
            .descargar_documento(&vendedor, doc, Some(1))
            .await
            .expect("primera versión");
        assert_eq!(anterior.contenido, primera);
    })
    .await;
}

#[tokio::test]
async fn rf141_sftp_respeta_los_privilegios_de_la_gestion_documental() {
    // T-DOCS-G03
    probar(|e| async move {
        let vendedor = e.usuario(VENTAS, "VENTAS", "VENT").await;
        let comprador = e.usuario(COMPRAS, "COMPRAS", "COMP").await;
        let c = e.carpeta(&vendedor).await;
        let (_ssh_v, v) = e.entrar(VENTAS).await;
        let (_ssh_c, sftp) = e.entrar(COMPRAS).await;
        let ruta = format!("/VENT/{CARPETA}");
        let nombre = format!("{PREFIJO}denegado.txt");
        assert!(nombres(&v, "/VENT").await.iter().any(|n| n == CARPETA));
        assert!(nombres(&sftp, "/").await.iter().all(|n| n != "VENT"));
        assert!(sftp.read_dir(ruta.as_str()).await.is_err());
        assert!(
            sftp.write(format!("{ruta}/{nombre}"), b"no autorizado")
                .await
                .is_err()
        );
        assert!(matches!(
            e.docs.consultar_carpeta(&comprador, c).await,
            Err(ErrorNucleo::NoEncontrado(_))
        ));
        assert!(
            e.docs
                .listar_carpetas(&comprador, None)
                .await
                .expect("lista de docs")
                .iter()
                .all(|carpeta| carpeta.id != c)
        );
        e.docs
            .asignar_privilegio(
                &e.root,
                c,
                NuevoDestinatario::Usuario(comprador.usuario_id),
                Nivel::Leer,
            )
            .await
            .expect("concede solo lectura");
        assert!(nombres(&sftp, "/VENT").await.iter().any(|n| n == CARPETA));
        assert!(nombres(&sftp, &ruta).await.is_empty());
        assert!(
            sftp.write(format!("{ruta}/{nombre}"), b"solo lectura")
                .await
                .is_err()
        );
        let escritura = e
            .docs
            .subir_documento(
                &comprador,
                &NuevoDocumento {
                    nombre: &nombre,
                    carpeta_id: c,
                    tipo_mime: Some("text/plain"),
                    sensible: false,
                    propiedades: None,
                    comentario: None,
                },
                b"solo lectura".to_vec(),
            )
            .await;
        assert!(matches!(escritura, Err(ErrorNucleo::Prohibido { .. })));
        let listado = e
            .docs
            .listar_documentos(
                &vendedor,
                &FiltroListado {
                    carpeta_id: Some(c),
                    ..Default::default()
                },
            )
            .await
            .expect("lista del vendedor");
        assert_eq!(listado.total, 0);
    })
    .await;
}

#[tokio::test]
async fn rf106_sftp_deja_apuntes_en_la_auditoria_de_docs() {
    // T-DOCS-G04
    probar(|e| async move {
        let vendedor = e.usuario(VENTAS, "VENTAS", "VENT").await;
        let c = e.carpeta(&vendedor).await;
        let (_ssh, sftp) = e.entrar(VENTAS).await;
        let nombre = format!("{PREFIJO}auditoria.txt");
        let ruta = format!("/VENT/{CARPETA}/{nombre}");
        let renombrado = format!("{PREFIJO}auditado.txt");
        let destino = format!("/VENT/{CARPETA}/{renombrado}");
        sftp.write(ruta.as_str(), b"ejemplo").await.expect("alta");
        assert_eq!(
            sftp.read(ruta.as_str()).await.expect("descarga"),
            b"ejemplo"
        );
        sftp.rename(ruta.as_str(), destino.as_str())
            .await
            .expect("modificación");
        let doc = e
            .docs
            .documento_por_nombre(&vendedor, c, &renombrado)
            .await
            .expect("resuelve documento")
            .expect("documento renombrado");
        sftp.remove_file(destino.as_str()).await.expect("baja");

        let apuntes: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT CAST(a.accion AS CHAR), p.codigo, CAST(a.resultado AS CHAR) \
             FROM nucleo_auditoria a JOIN ident_departamento p ON p.id = a.departamento_id \
             WHERE a.modulo = 'docs' AND a.entidad = 'docs_documento' \
             AND a.entidad_id = ? AND a.usuario_id = ? ORDER BY a.id",
        )
        .bind(doc.id.to_string())
        .bind(vendedor.usuario_id)
        .fetch_all(&e.pool)
        .await
        .expect("auditoría compartida");
        let acciones: Vec<_> = apuntes
            .iter()
            .map(|(a, d, r)| (a.as_str(), d.as_str(), r.as_str()))
            .collect();
        assert_eq!(
            acciones,
            [
                ("alta", "VENT", "ok"),
                ("descarga", "VENT", "ok"),
                ("modificacion", "VENT", "ok"),
                ("baja", "VENT", "ok"),
            ]
        );
    })
    .await;
}

#[tokio::test]
async fn rf141_sftp_confina_las_rutas_a_su_raiz_virtual() {
    // T-DOCS-G05
    probar(|e| async move {
        let vendedor = e.usuario(VENTAS, "VENTAS", "VENT").await;
        e.carpeta(&vendedor).await;
        let (_ssh, sftp) = e.entrar(VENTAS).await;
        let padre = format!("/VENT/{CARPETA}");
        let nombre = format!("{PREFIJO}normal.txt");
        let normal = format!("{padre}/{nombre}");
        let enlace = format!("{padre}/{PREFIJO}enlace.txt");
        sftp.write(normal.as_str(), b"fichero interno")
            .await
            .expect("subida de control");

        assert_eq!(
            sftp.canonicalize("/../../..").await.expect("raíz virtual"),
            "/"
        );
        let desde_arriba = format!("/../../VENT/{CARPETA}/{nombre}");
        assert_eq!(
            sftp.read(desde_arriba).await.expect("lectura confinada"),
            b"fichero interno"
        );

        let exterior = format!("/../../{PREFIJO}fuera.txt");
        assert!(sftp.read(exterior.as_str()).await.is_err());
        assert!(
            sftp.write(exterior.as_str(), b"intento fuera de la raiz")
                .await
                .is_err()
        );
        assert!(
            sftp.symlink(enlace.as_str(), exterior.as_str())
                .await
                .is_err()
        );
        assert!(sftp.read_link(enlace.as_str()).await.is_err());
        assert_eq!(nombres(&sftp, &padre).await, [nombre]);
    })
    .await;
}

#[tokio::test]
async fn rf150_sftp_ensena_las_carpetas_raiz_sin_departamento() {
    // T-DOCS-G06
    probar(|e| async move {
        let admin = e.usuario(ADMIN, "ADMIN", "ADM").await;
        let vendedor = e.usuario(VENTAS, "VENTAS", "VENT").await;
        e.usuario(COMPRAS, "COMPRAS", "COMP").await;
        e.carpeta(&vendedor).await;
        // La raíz de las zonas de clientes no tiene departamento: se crea como la crea
        // `docs::zonas`, porque la API no deja crear carpetas raíz sin departamento.
        let comun =
            sqlx::query("INSERT INTO docs_carpeta (nombre, departamento_id) VALUES (?, NULL)")
                .bind(COMUN)
                .execute(&e.pool)
                .await
                .expect("carpeta sin departamento")
                .last_insert_id();
        e.docs
            .asignar_privilegio(
                &admin,
                comun,
                NuevoDestinatario::Usuario(vendedor.usuario_id),
                Nivel::Escribir,
            )
            .await
            .expect("privilegio de ventas en la carpeta común");

        // La administración la ve en la raíz, junto a los departamentos.
        let (_ssh_a, a) = e.entrar(ADMIN).await;
        let raiz = nombres(&a, "/").await;
        assert!(raiz.contains(&"VENT".to_string()), "{raiz:?}");
        assert!(raiz.contains(&COMUN.to_string()), "{raiz:?}");

        // Ventas, con privilegio, la ve, crea dentro una subcarpeta y sube un documento.
        let (_ssh_v, v) = e.entrar(VENTAS).await;
        let mut raiz = nombres(&v, "/").await;
        raiz.sort();
        assert_eq!(raiz, ["VENT", COMUN]);
        let sub = format!("/{COMUN}/{PREFIJO}cliente");
        v.create_dir(sub.as_str()).await.expect("subcarpeta");
        let fichero = format!("{sub}/{PREFIJO}factura.txt");
        v.write(fichero.as_str(), b"factura escaneada")
            .await
            .expect("subida");
        assert_eq!(
            v.read(fichero.as_str()).await.expect("descarga"),
            b"factura escaneada"
        );
        assert_eq!(
            nombres(&v, &format!("/{COMUN}")).await,
            [format!("{PREFIJO}cliente")]
        );
        // La aplicación ve lo mismo que el SFTP.
        let hijas = e
            .docs
            .listar_carpetas(&vendedor, Some(comun))
            .await
            .expect("subcarpetas desde la aplicación");
        assert_eq!(hijas.len(), 1);
        assert_eq!(hijas[0].nombre, format!("{PREFIJO}cliente"));

        // Compras, sin privilegio, ni la ve ni puede entrar.
        let (_ssh_c, c) = e.entrar(COMPRAS).await;
        assert!(!nombres(&c, "/").await.contains(&COMUN.to_string()));
        assert!(c.read_dir(format!("/{COMUN}")).await.is_err());
        assert!(c.read(fichero.as_str()).await.is_err());
    })
    .await;
}

#[tokio::test]
async fn hoja_sftp_solo_el_propietario_renombra_y_borra_lo_suyo() {
    // T-DOCS-G07 (hoja del cliente, bloque 3)
    probar(|e| async move {
        let vendedor = e.usuario(VENTAS, "VENTAS", "VENT").await;
        let comprador = e.usuario(COMPRAS, "COMPRAS", "COMP").await;
        let otro = e.usuario(OTRO, "COMPRAS", "COMP").await;
        e.usuario(ADMIN, "ADMIN", "ADM").await;
        let c = e.carpeta(&vendedor).await;
        for quien in [&comprador, &otro] {
            e.docs
                .asignar_privilegio(
                    &e.root,
                    c,
                    NuevoDestinatario::Usuario(quien.usuario_id),
                    Nivel::Escribir,
                )
                .await
                .expect("escritura en la carpeta");
        }
        let ruta = format!("/VENT/{CARPETA}");
        let propio = format!("{ruta}/{PREFIJO}propio.txt");

        // El comprador sube un fichero: es suyo y el SFTP lo enseña como dueño.
        let (_ssh_c, cs) = e.entrar(COMPRAS).await;
        cs.write(propio.as_str(), b"del comprador")
            .await
            .expect("subida del propietario");
        let atributos = cs.metadata(propio.as_str()).await.expect("atributos");
        assert_eq!(
            atributos.uid,
            u32::try_from(comprador.usuario_id).ok(),
            "el uid es el del propietario"
        );

        // Otro con escritura crea carpeta y sube lo suyo, pero no renombra ni borra lo ajeno.
        let (_ssh_o, os) = e.entrar(OTRO).await;
        os.create_dir(format!("{ruta}/{PREFIJO}sub"))
            .await
            .expect("crear carpeta con escritura");
        os.write(format!("{ruta}/{PREFIJO}de-otro.txt"), b"del otro")
            .await
            .expect("subir con escritura");
        assert!(
            os.rename(propio.as_str(), format!("{ruta}/{PREFIJO}robado.txt"))
                .await
                .is_err(),
            "no renombra lo ajeno"
        );
        assert!(
            os.rename(
                propio.as_str(),
                format!("{ruta}/{PREFIJO}sub/{PREFIJO}propio.txt")
            )
            .await
            .is_err(),
            "no mueve lo ajeno"
        );
        assert!(
            os.remove_file(propio.as_str()).await.is_err(),
            "no borra lo ajeno"
        );
        assert_eq!(
            cs.read(propio.as_str()).await.expect("sigue ahí"),
            b"del comprador"
        );
        let denegaciones: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM nucleo_auditoria \
             WHERE usuario_id = ? AND entidad = 'docs_documento' AND resultado = 'denegado'",
        )
        .bind(otro.usuario_id)
        .fetch_one(&e.pool)
        .await
        .expect("auditoría");
        assert!(denegaciones >= 3, "las denegaciones quedan en la auditoría");

        // El propietario sí renombra lo suyo.
        let renombrado = format!("{ruta}/{PREFIJO}renombrado.txt");
        cs.rename(propio.as_str(), renombrado.as_str())
            .await
            .expect("el propietario renombra");
        // La administración (y quien gestiona la carpeta) también borra lo ajeno.
        let (_ssh_a, a) = e.entrar(ADMIN).await;
        a.remove_file(renombrado.as_str())
            .await
            .expect("la administración borra");
        let (_ssh_v, v) = e.entrar(VENTAS).await;
        v.remove_file(format!("{ruta}/{PREFIJO}de-otro.txt"))
            .await
            .expect("quien gestiona la carpeta borra");
        let mut quedan = nombres(&cs, &ruta).await;
        quedan.sort();
        assert_eq!(quedan, [format!("{PREFIJO}sub")]);
    })
    .await;
}

#[tokio::test]
async fn hoja_sftp_apunta_entradas_salidas_y_operaciones_en_la_auditoria() {
    // T-DOCS-G08 (hoja del cliente, bloque 4)
    probar(|e| async move {
        let vendedor = e.usuario(VENTAS, "VENTAS", "VENT").await;
        let comprador = e.usuario(COMPRAS, "COMPRAS", "COMP").await;
        let c = e.carpeta(&vendedor).await;
        e.docs
            .asignar_privilegio(
                &e.root,
                c,
                NuevoDestinatario::Usuario(comprador.usuario_id),
                Nivel::Escribir,
            )
            .await
            .expect("escritura");
        let ruta = format!("/VENT/{CARPETA}");
        let ajeno = format!("{ruta}/{PREFIJO}de-ventas.txt");
        {
            let (_ssh_v, v) = e.entrar(VENTAS).await;
            v.write(ajeno.as_str(), b"de ventas").await.expect("subida");
        }
        assert!(
            conectar(e.direccion, COMPRAS, "clave-ficticia-incorrecta")
                .await
                .is_none()
        );
        {
            let (ssh, s) = e.entrar(COMPRAS).await;
            let propio = format!("{ruta}/{PREFIJO}de-compras.txt");
            s.write(propio.as_str(), b"de compras")
                .await
                .expect("subida");
            s.read(ajeno.as_str()).await.expect("descarga");
            s.create_dir(format!("{ruta}/{PREFIJO}nueva"))
                .await
                .expect("carpeta");
            assert!(s.remove_file(ajeno.as_str()).await.is_err());
            s.close().await.expect("cierra el SFTP");
            ssh.disconnect(russh::Disconnect::ByApplication, "", "es")
                .await
                .expect("desconexión");
        }
        // Lo que ha hecho por SFTP queda en el módulo `sftp`, con su resultado.
        let operaciones: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT JSON_VALUE(valores_despues, '$.operacion'), accion, resultado \
             FROM nucleo_auditoria WHERE modulo = 'sftp' AND usuario_id = ? ORDER BY id",
        )
        .bind(comprador.usuario_id)
        .fetch_all(&e.pool)
        .await
        .expect("apuntes de SFTP");
        let tiene = |op: &str, accion: &str, resultado: &str| {
            operaciones
                .iter()
                .any(|(o, a, r)| o == op && a == accion && r == resultado)
        };
        assert!(tiene("subir", "alta", "ok"), "{operaciones:?}");
        assert!(tiene("descargar", "descarga", "ok"), "{operaciones:?}");
        assert!(tiene("crear_carpeta", "alta", "ok"), "{operaciones:?}");
        assert!(tiene("borrar", "baja", "denegado"), "{operaciones:?}");
        // La entrada, el intento fallido y la salida los apunta `ident` con el canal «sftp».
        let mut sesiones: Vec<String> = Vec::new();
        for _ in 0..40 {
            sesiones = sqlx::query_scalar(
                "SELECT accion FROM nucleo_auditoria WHERE usuario_id = ? \
                 AND JSON_VALUE(valores_despues, '$.canal') = 'sftp' ORDER BY id",
            )
            .bind(comprador.usuario_id)
            .fetch_all(&e.pool)
            .await
            .expect("sesiones");
            if sesiones.iter().any(|a| a == "cierre_sesion") {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        for accion in ["fallo_sesion", "inicio_sesion", "cierre_sesion"] {
            assert!(
                sesiones.iter().any(|a| a == accion),
                "falta {accion}: {sesiones:?}"
            );
        }
    })
    .await;
}
