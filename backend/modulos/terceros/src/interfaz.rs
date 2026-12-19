//! Interfaz pública de «Clientes, proveedores y solicitudes» para otros módulos (ADR-0004).
//!
//! Los módulos que dependen de `terceros` (puntos, catálogo, pedidos, almacén…) no leen sus
//! tablas: piden aquí lo que necesitan. `puntos` da de alta un comercio colaborador como punto de
//! recogida a partir de una solicitud de colaboración (RN-13, RF-17, RF-61). Estas funciones no
//! comprueban permisos: las llama el caso de uso del otro módulo, que ya ha comprobado los suyos,
//! y se ejecutan dentro de su transacción, que es la que reciben.

use chrono::{DateTime, Utc};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::CODIGO;
use crate::clientes::DatosDireccion;
use crate::repositorio as repo;
use crate::solicitudes::{EstadoSolicitud, TipoSolicitud};

pub use crate::dominio::Direccion;

/// Departamento que figura en la auditoría de las solicitudes.
const DEPARTAMENTO_SOLICITUDES: &str = "ADM";

/// Datos de una solicitud de colaboración que necesita quien la resuelve desde otro módulo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitudDeColaboracion {
    pub id: u64,
    /// Nombre o razón social con el que escribió.
    pub nombre: String,
    pub email: String,
    pub telefono: Option<String>,
    /// Asunto del correo con el que escribió, si llegó por correo.
    pub asunto: Option<String>,
    /// `pendiente`, `aprobada` o `rechazada`.
    pub estado: String,
    pub recibida_en: DateTime<Utc>,
}

/// Una solicitud de colaboración, bloqueada hasta el final de la transacción del llamante.
pub async fn solicitud_bloqueando(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<SolicitudDeColaboracion>> {
    Ok(repo::solicitud_por_id(conexion, id, true)
        .await?
        .map(|f| SolicitudDeColaboracion {
            id: f.id,
            nombre: f.nombre,
            email: f.email,
            telefono: f.telefono,
            asunto: f.asunto,
            estado: f.estado,
            recibida_en: f.creado_en,
        }))
}

/// Acepta una solicitud pendiente como punto de recogida (RN-13): guarda la dirección del
/// comercio, la anota en la solicitud, escribe el resultado en la conversación y lo deja en la
/// auditoría. Devuelve el identificador de la dirección, que el punto usará como suya.
///
/// No comprueba permisos: lo hace el módulo `puntos` antes de llamarla.
pub async fn aprobar_solicitud_como_punto(
    conexion: &mut MySqlConnection,
    solicitud_id: u64,
    direccion: &Direccion,
    documento_fiscal: &str,
    motivo: Option<&str>,
    revisor: u64,
) -> Resultado<u64> {
    let fila = repo::solicitud_por_id(conexion, solicitud_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("solicitud".into()))?;
    if fila.estado != EstadoSolicitud::Pendiente.como_texto() {
        return Err(ErrorNucleo::Conflicto(
            "la solicitud ya está resuelta".into(),
        ));
    }
    let direccion_id = repo::crear_direccion(conexion, direccion, revisor).await?;
    repo::anotar_datos_de_punto(conexion, solicitud_id, direccion_id, documento_fiscal).await?;
    repo::resolver_solicitud(
        conexion,
        solicitud_id,
        EstadoSolicitud::Aprobada.como_texto(),
        Some(TipoSolicitud::PuntoRecogida.como_texto()),
        motivo,
        revisor,
    )
    .await?;
    repo::crear_mensaje_de_solicitud(
        conexion,
        solicitud_id,
        Some(revisor),
        crate::solicitudes::MENSAJE_ACEPTADA_PUNTO,
    )
    .await?;
    let departamento =
        ident::interfaz::id_de_departamento(conexion, DEPARTAMENTO_SOLICITUDES).await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Modificacion, "terceros_solicitud")
            .con_usuario(revisor)
            .con_entidad_id(solicitud_id)
            .con_departamento(departamento)
            .con_antes(json!({ "estado": "pendiente" }))
            .con_despues(json!({
                "estado": "aprobada",
                "tipo": TipoSolicitud::PuntoRecogida.como_texto(),
                "motivo": motivo,
            })),
    )
    .await?;
    Ok(direccion_id)
}

/// Varias direcciones postales por sus identificadores, para los listados. Las que no existen
/// no aparecen.
pub async fn direcciones(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<(u64, Direccion)>> {
    Ok(repo::direcciones_por_ids(conexion, ids)
        .await?
        .into_iter()
        .map(|d| {
            (
                d.id,
                Direccion {
                    linea1: d.linea1,
                    linea2: d.linea2,
                    codigo_postal: d.codigo_postal,
                    localidad: d.localidad,
                    provincia: d.provincia,
                    pais: d.pais,
                },
            )
        })
        .collect())
}

/// Cambia una dirección postal ya comprobada con [`crate::dominio::direccion`].
pub async fn modificar_direccion_comprobada(
    conexion: &mut MySqlConnection,
    id: u64,
    direccion: &Direccion,
    actualizado_por: u64,
) -> Resultado<()> {
    repo::modificar_direccion(conexion, id, direccion, actualizado_por).await
}

/// Estado de una ficha dada de alta (la otra es `baja`, PI-98).
pub const ESTADO_ALTA: &str = "alta";

/// Datos mínimos de un proveedor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProveedorBreve {
    pub id: u64,
    /// `PRV-000045`.
    pub codigo: String,
    pub razon_social: String,
    /// Teléfono de contacto (lo usa Logística para la recogida en el vendedor, PI-120).
    pub telefono: String,
    /// Domicilio ([`direccion`]): de ahí se recoge la mercancía que custodia el proveedor.
    pub direccion_id: u64,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<repo::FilaProveedorBreve> for ProveedorBreve {
    fn from(f: repo::FilaProveedorBreve) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            razon_social: f.razon_social,
            telefono: f.telefono,
            direccion_id: f.direccion_id,
            estado: f.estado,
        }
    }
}

/// Un proveedor por su identificador.
pub async fn proveedor(
    conexion: &mut MySqlConnection,
    proveedor_id: u64,
) -> Resultado<Option<ProveedorBreve>> {
    Ok(repo::proveedores_breves(conexion, &[proveedor_id])
        .await?
        .into_iter()
        .next()
        .map(Into::into))
}

/// Varios proveedores por sus identificadores; los que no existen no aparecen.
pub async fn proveedores(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<ProveedorBreve>> {
    Ok(repo::proveedores_breves(conexion, ids)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Datos mínimos de un cliente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClienteBreve {
    pub id: u64,
    /// `CLI-000123`.
    pub codigo: String,
    /// Nombre y apellidos, o razón social.
    pub nombre: String,
    /// `alta` o `baja`.
    pub estado: String,
    /// `particular` o `empresa`.
    pub tipo: String,
    /// Compra en la distribución.
    pub es_comercial: bool,
    /// Cuenta del portal, si está registrado.
    pub usuario_id: Option<u64>,
}

impl From<repo::FilaClienteBreve> for ClienteBreve {
    fn from(f: repo::FilaClienteBreve) -> Self {
        let nombre = match f.apellidos {
            Some(a) if !a.is_empty() => format!("{} {a}", f.nombre),
            _ => f.nombre,
        };
        Self {
            id: f.id,
            codigo: f.codigo,
            nombre,
            estado: f.estado,
            tipo: f.tipo,
            es_comercial: f.es_comercial,
            usuario_id: f.usuario_id,
        }
    }
}

/// Un cliente por su identificador.
pub async fn cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Option<ClienteBreve>> {
    Ok(repo::clientes_breves(conexion, &[cliente_id])
        .await?
        .into_iter()
        .next()
        .map(Into::into))
}

/// Un cliente por su identificador, con su fila bloqueada hasta el final de la transacción: para
/// operaciones que cuentan algo suyo y luego lo amplían (por ejemplo, sus claves de la API).
pub async fn cliente_bloqueado(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Option<ClienteBreve>> {
    repo::bloquear_cliente(&mut *conexion, cliente_id).await?;
    cliente(conexion, cliente_id).await
}

/// Varios clientes por sus identificadores; los que no existen no aparecen.
pub async fn clientes(conexion: &mut MySqlConnection, ids: &[u64]) -> Resultado<Vec<ClienteBreve>> {
    Ok(repo::clientes_breves(conexion, ids)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Cliente vinculado a la cuenta de un usuario del portal (RF-26, RF-70), si lo hay.
pub async fn cliente_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<ClienteBreve>> {
    Ok(repo::cliente_breve_de_usuario(conexion, usuario_id)
        .await?
        .map(Into::into))
}

/// Indica si una dirección es una de las del cliente.
pub async fn direccion_es_del_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    direccion_id: u64,
) -> Resultado<bool> {
    repo::direccion_es_del_cliente(conexion, cliente_id, direccion_id).await
}

/// Dirección de entrega por defecto de un cliente: la predeterminada para envíos; si no la tiene,
/// la primera de envío; y si tampoco, la primera que tenga. `None` si no tiene ninguna. La usa el
/// Marketplace cuando el comprador no elige dirección (RF-142).
pub async fn direccion_de_envio_preferida(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Option<u64>> {
    repo::direccion_de_envio_preferida(conexion, cliente_id).await
}

/// Una dirección postal por su identificador.
pub async fn direccion(
    conexion: &mut MySqlConnection,
    direccion_id: u64,
) -> Resultado<Option<Direccion>> {
    Ok(repo::direccion_por_id(conexion, direccion_id)
        .await?
        .map(|d| Direccion {
            linea1: d.linea1,
            linea2: d.linea2,
            codigo_postal: d.codigo_postal,
            localidad: d.localidad,
            provincia: d.provincia,
            pais: d.pais,
        }))
}

/// Comprueba una dirección (PI-97) y la guarda suelta, por ejemplo la de un almacén. Devuelve su
/// identificador y la dirección tal como ha quedado.
pub async fn crear_direccion(
    conexion: &mut MySqlConnection,
    datos: &DatosDireccion<'_>,
    creado_por: u64,
) -> Resultado<(u64, Direccion)> {
    let direccion = datos.comprobar()?;
    let id = repo::crear_direccion(conexion, &direccion, creado_por).await?;
    Ok((id, direccion))
}

/// Dirección de un cliente con su uso (`facturacion`, `envio` o `recogida`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DireccionDeCliente {
    pub id: u64,
    pub tipo: String,
    pub predeterminada: bool,
    pub direccion: Direccion,
}

/// Direcciones guardadas de un cliente, primero las de envío y la predeterminada. Las usa el
/// Marketplace para que el comprador elija dónde recibir su compra (RF-142).
pub async fn direcciones_de_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Vec<DireccionDeCliente>> {
    let vinculos = repo::direcciones_de_cliente(conexion, cliente_id).await?;
    let mut ids: Vec<u64> = vinculos.iter().map(|v| v.0).collect();
    ids.dedup();
    let datos = direcciones(conexion, &ids).await?;
    let mut vistas: Vec<u64> = Vec::new();
    let mut lista = Vec::new();
    for (id, tipo, predeterminada) in vinculos {
        // Una misma dirección puede estar para varios usos: se muestra una vez, con el primero.
        if vistas.contains(&id) {
            continue;
        }
        if let Some((_, d)) = datos.iter().find(|(i, _)| *i == id) {
            vistas.push(id);
            lista.push(DireccionDeCliente {
                id,
                tipo,
                predeterminada,
                direccion: d.clone(),
            });
        }
    }
    Ok(lista)
}

/// Comprueba una dirección nueva (PI-97), la guarda y la añade a las de envío del cliente. Con
/// `predeterminada`, pasa a ser la de envío por defecto. Devuelve su identificador. La usa el
/// Marketplace cuando el comprador escribe una dirección nueva al comprar (RF-142). No comprueba
/// permisos ni apunta en la auditoría: lo hace el caso de uso que la llama.
pub async fn anadir_direccion_de_envio(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    datos: &DatosDireccion<'_>,
    predeterminada: bool,
    creado_por: u64,
) -> Resultado<u64> {
    let direccion = datos.comprobar()?;
    let id = repo::crear_direccion(conexion, &direccion, creado_por).await?;
    repo::vincular_direccion_de_envio(conexion, cliente_id, id, predeterminada).await?;
    Ok(id)
}

/// Comprueba una dirección (PI-97) y sustituye con ella a la guardada. Devuelve cómo ha quedado.
pub async fn modificar_direccion(
    conexion: &mut MySqlConnection,
    direccion_id: u64,
    datos: &DatosDireccion<'_>,
    actualizado_por: u64,
) -> Resultado<Direccion> {
    let direccion = datos.comprobar()?;
    repo::modificar_direccion(conexion, direccion_id, &direccion, actualizado_por).await?;
    Ok(direccion)
}

/// Condiciones de cobro y de facturación de un cliente (RF-124, RN-12, RN-23; PI-63, PI-103).
/// Las usa `facturacion` para saber cuándo y cómo facturar (PI-66).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CondicionesCobro {
    pub cliente_id: u64,
    /// `efectivo`, `tarjeta`, `plazos` o `acumulado`.
    pub modalidad_pago: String,
    /// `por_envio`, `mensual`, `bimestral` o `trimestral` (máximo tres meses, RN-23).
    pub periodo_facturacion: String,
    /// Días desde la fecha de la factura hasta su vencimiento (PI-103).
    pub vencimiento_dias: u16,
    /// Día del mes en que se cobra lo acumulado (RN-12).
    pub dia_cobro: Option<u8>,
    /// Quién autorizó el cobro acumulado (PI-63, PI-64).
    pub acumulado_autorizado_por: Option<u64>,
}

impl From<repo::FilaCondicionesCobro> for CondicionesCobro {
    fn from(f: repo::FilaCondicionesCobro) -> Self {
        Self {
            cliente_id: f.cliente_id,
            modalidad_pago: f.modalidad_pago,
            periodo_facturacion: f.periodo_facturacion,
            vencimiento_dias: f.vencimiento_dias,
            dia_cobro: f.dia_cobro,
            acumulado_autorizado_por: f.acumulado_autorizado_por,
        }
    }
}

/// Condiciones de cobro de un cliente; con `bloquear`, su ficha queda bloqueada hasta el final
/// de la transacción.
pub async fn condiciones_cobro(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    bloquear: bool,
) -> Resultado<Option<CondicionesCobro>> {
    Ok(repo::condiciones_cobro(conexion, cliente_id, bloquear)
        .await?
        .map(Into::into))
}

/// Clientes de alta que pagan de forma acumulada o a plazos, con sus condiciones: son los que se
/// facturan al cerrar su periodo (PI-66).
pub async fn clientes_con_cobro_periodico(
    conexion: &mut MySqlConnection,
) -> Resultado<Vec<CondicionesCobro>> {
    Ok(repo::clientes_con_cobro_periodico(conexion)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Guarda las condiciones de cobro de un cliente ya comprobadas por el módulo que las cambia
/// (`facturacion`, con su permiso de autorizar pagos aplazados, PI-64, P-17), y deja el apunte en
/// la auditoría de la ficha del cliente (RF-106).
pub async fn cambiar_condiciones_cobro(
    conexion: &mut MySqlConnection,
    condiciones: &CondicionesCobro,
    usuario_id: u64,
) -> Resultado<()> {
    let antes = repo::condiciones_cobro(conexion, condiciones.cliente_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("cliente".into()))?;
    let fila = repo::FilaCondicionesCobro {
        cliente_id: condiciones.cliente_id,
        modalidad_pago: condiciones.modalidad_pago.clone(),
        periodo_facturacion: condiciones.periodo_facturacion.clone(),
        vencimiento_dias: condiciones.vencimiento_dias,
        dia_cobro: condiciones.dia_cobro,
        acumulado_autorizado_por: condiciones.acumulado_autorizado_por,
    };
    repo::guardar_condiciones_cobro(conexion, &fila, usuario_id).await?;
    let a_json = |f: &repo::FilaCondicionesCobro| {
        json!({
            "modalidad_pago": f.modalidad_pago,
            "periodo_facturacion": f.periodo_facturacion,
            "vencimiento_dias": f.vencimiento_dias,
            "dia_cobro": f.dia_cobro,
            "acumulado_autorizado_por": f.acumulado_autorizado_por,
        })
    };
    let departamento = ident::interfaz::id_de_departamento(conexion, "VENT").await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Modificacion, "terceros_cliente")
            .con_usuario(usuario_id)
            .con_entidad_id(condiciones.cliente_id)
            .con_departamento(departamento)
            .con_antes(a_json(&antes))
            .con_despues(a_json(&fila)),
    )
    .await
}

/// Datos fiscales de un cliente para su factura: nombre o razón social, documento fiscal y
/// dirección de facturación (la de envío si no tiene otra).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatosFiscales {
    pub cliente_id: u64,
    /// `CLI-000123`.
    pub codigo: String,
    pub nombre: String,
    pub documento_fiscal: String,
    pub email: String,
    pub direccion: Option<Direccion>,
}

/// Datos fiscales de un cliente, si existe.
pub async fn datos_fiscales(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Option<DatosFiscales>> {
    let Some(c) = repo::cliente_por_id(conexion, cliente_id).await? else {
        return Ok(None);
    };
    let direccion = match repo::direccion_de_facturacion_preferida(conexion, cliente_id).await? {
        Some(id) => direccion(conexion, id).await?,
        None => None,
    };
    let nombre = match c.apellidos {
        Some(a) if !a.is_empty() => format!("{} {a}", c.nombre),
        _ => c.nombre,
    };
    Ok(Some(DatosFiscales {
        cliente_id: c.id,
        codigo: c.codigo,
        nombre,
        documento_fiscal: c.documento_fiscal,
        email: c.email,
        direccion,
    }))
}

/// Ficha de proveedor de un cliente que vende en el Marketplace (RF-146) **[PROVISIONAL ·
/// PI-119]**: el vendedor y el cliente son fichas separadas que se reconocen por el mismo
/// documento fiscal, como el punto de recogida (PR 100).
///
/// Si ya hay un proveedor con el documento fiscal del cliente, se devuelve ese (aunque esté de
/// baja: quien publica decide). Si no, se crea con los datos del cliente y una copia de su
/// dirección de facturación (o de envío), y se apunta el alta en la auditoría. Devuelve su
/// identificador y si se acaba de crear. No comprueba permisos: lo hace quien llama.
pub async fn proveedor_de_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    creado_por: u64,
) -> Resultado<(u64, bool)> {
    let cliente = repo::cliente_por_id(conexion, cliente_id)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("cliente".into()))?;
    let existente: Option<(u64,)> =
        sqlx::query_as("SELECT id FROM terceros_proveedor WHERE documento_fiscal = ?")
            .bind(&cliente.documento_fiscal)
            .fetch_optional(&mut *conexion)
            .await?;
    if let Some((id,)) = existente {
        return Ok((id, false));
    }
    if repo::duplicado_de_proveedor(conexion, &cliente.documento_fiscal, &cliente.email, None)
        .await?
        .is_some()
    {
        return Err(ErrorNucleo::Conflicto(
            "ya hay otro proveedor con el correo de este cliente: vincúlalo a mano en Compras"
                .into(),
        ));
    }
    let origen = match repo::direccion_de_facturacion_preferida(conexion, cliente_id).await? {
        Some(id) => Some(id),
        None => repo::direccion_de_envio_preferida(conexion, cliente_id).await?,
    };
    let fila = match origen {
        Some(id) => repo::direccion_por_id(conexion, id).await?,
        None => None,
    }
    .ok_or_else(|| {
        ErrorNucleo::Conflicto(
            "el cliente no tiene ninguna dirección: hace falta para recoger su mercancía".into(),
        )
    })?;
    let copia = Direccion {
        linea1: fila.linea1,
        linea2: fila.linea2,
        codigo_postal: fila.codigo_postal,
        localidad: fila.localidad,
        provincia: fila.provincia,
        pais: fila.pais,
    };
    let direccion_id = repo::crear_direccion(conexion, &copia, creado_por).await?;
    let razon_social = match cliente.apellidos.as_deref() {
        Some(a) if !a.is_empty() => format!("{} {a}", cliente.nombre),
        _ => cliente.nombre.clone(),
    };
    let datos = repo::DatosProveedor {
        razon_social: &razon_social,
        documento_fiscal: &cliente.documento_fiscal,
        email: &cliente.email,
        telefono: &cliente.telefono,
        condiciones: Some("Vendedor del Marketplace (cliente con productos publicados)."),
    };
    let (id, codigo) = repo::crear_proveedor(conexion, &datos, direccion_id, creado_por).await?;
    let departamento =
        ident::interfaz::id_de_departamento(conexion, crate::servicio::DEPARTAMENTO_PROVEEDORES)
            .await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Alta, "terceros_proveedor")
            .con_usuario(creado_por)
            .con_entidad_id(id)
            .con_departamento(departamento)
            .con_despues(json!({
                "codigo": codigo,
                "razon_social": razon_social,
                "documento_fiscal": cliente.documento_fiscal,
                "origen": "vendedor_marketplace",
                "cliente_id": cliente_id,
            })),
    )
    .await?;
    Ok((id, true))
}
