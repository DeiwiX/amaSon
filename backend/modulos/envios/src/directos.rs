//! Envíos directos: los contrata un cliente (particular o empresa) en el portal de Logística, sin
//! pasar por el Marketplace (RF-145 [PROPUESTA · RL2], RF-19, RF-23, RF-24, RF-28; PI-124).
//! Rescatado de la PR 100 y adaptado al modelo de órdenes de `main`.
//!
//! - **Cotizar** es público, sin sesión (RL2 §3: «acceso libre para cotizar»): el precio sale del
//!   tramo de tarifa a domicilio vigente para el tipo de paquete y el peso (RF-24, PI-15) y la
//!   fecha estimada, de la distancia aproximada por código postal (**[PROVISIONAL] PI-31**).
//! - **Contratar** exige la cuenta de cliente (permiso `envios.mis_envios_contratar`; para enviar
//!   paquetería hay que estar dado de alta, decisión del 17 dic 2026). Crea una orden de tipo
//!   «directo» sin pedido (RF-18, RN-22) que se recoge en la dirección del cliente (o la que
//!   indique) y se entrega donde diga, con su envío (etiqueta «particular», PI-14), su paquete y
//!   su precio. Sigue el recorrido de la mercancía de un vendedor, así que el reparto automático
//!   y el simulador la tratan solos (ADR-0023). Su número `ENV-…` es el código de seguimiento.
//! - **Pagar** es simulado (**[PROVISIONAL] PI-112, RNF-18**: sin pasarela externa en la red
//!   local): no se recoge hasta que el cliente lo paga.
//! - **Cancelar:** el cliente la cancela mientras no se haya recogido (permiso
//!   `envios.mis_envios_cancelar_devolver`, RN-10).
//! - **Avisos:** cada cambio de estado avisa al cliente en la aplicación y, en los momentos
//!   clave, por correo (RF-88, PI-122). Logística los ve y gestiona en su bandeja de órdenes.

use chrono::{Datelike, Days, NaiveDate, Utc, Weekday};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{
    self, DatosRecogida, DireccionDestino, EstadoOrden, Origen, OrigenCambio, Recorrido, TipoOrden,
};
use crate::ordenes::{FichaOrden, Orden, ficha, no_encontrada};
use crate::repositorio::{
    self as repo, DatosEnvioDirecto, DatosOrden, FilaEnvioDirecto, FilaOrden,
};
use crate::servicio::{
    DEPARTAMENTO_ENVIOS, ENTIDAD_ORDEN, Pagina, ServicioEnvios, denegar, prohibido,
    validar_paginacion,
};
use crate::{CODIGO, permiso, tarifas, transiciones};

/// Modalidad de tarifa de los envíos directos: recogida y entrega a domicilio (RL2 §3).
pub const MODALIDAD_DOMICILIO: &str = "domicilio";

/// Evento de los avisos al cliente cuando cambia su envío directo.
pub const EVENTO_ENVIO_DIRECTO: &str = "envios.envio_directo_cambiado";

/// Lo que se pide para cotizar.
#[derive(Debug, Clone)]
pub struct PeticionCotizacion<'a> {
    pub tipo_paquete: &'a str,
    pub peso_g: u32,
    /// Largo, ancho y alto en milímetros (RF-23): los tres o ninguno.
    pub medidas_mm: [Option<u32>; 3],
    pub codigo_postal_origen: &'a str,
    pub codigo_postal_destino: &'a str,
    /// ISO de dos letras; España si no se indica.
    pub pais_destino: Option<&'a str>,
    /// Códigos de los extras que se quieren (RF-24, PI-15); vacío si ninguno.
    pub extras: &'a [String],
}

/// Extra incluido en una cotización, con su precio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraCotizado {
    pub codigo: String,
    pub nombre: String,
    pub precio_cent: i64,
}

/// Precio y fecha estimada de un envío.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cotizacion {
    pub tipo_paquete: String,
    pub peso_g: u32,
    /// Sin impuestos: el del tramo más los extras.
    pub precio_cent: i64,
    pub moneda: String,
    /// Extras incluidos en el precio.
    pub extras: Vec<ExtraCotizado>,
    pub dias_laborables: u32,
    pub fecha_estimada: NaiveDate,
}

/// Envío directo que contrata un cliente.
#[derive(Debug, Clone)]
pub struct NuevoEnvioDirecto<'a> {
    pub tipo_paquete: &'a str,
    pub peso_g: u32,
    /// Largo, ancho y alto en milímetros (RF-23): los tres o ninguno.
    pub medidas_mm: [Option<u32>; 3],
    /// Dónde recoger el paquete, con quién lo entrega en `destinatario`. Sin ella, la dirección
    /// de envío preferida del cliente, a su nombre.
    pub recogida: Option<DireccionDestino<'a>>,
    pub recogida_telefono: Option<&'a str>,
    /// Dónde entregarlo, con quién lo recibe en `destinatario`.
    pub destino: DireccionDestino<'a>,
    pub destinatario_telefono: Option<&'a str>,
    pub destinatario_email: Option<&'a str>,
    /// Códigos de los extras contratados (RF-24, PI-15); vacío si ninguno.
    pub extras: &'a [String],
}

/// Envío directo tal y como lo ven su cliente y Logística.
#[derive(Debug, Clone)]
pub struct EnvioDirecto {
    pub orden: Orden,
    pub tipo_paquete: Option<String>,
    pub peso_g: Option<u32>,
    /// Largo, ancho y alto en milímetros, si el cliente las dio.
    pub medidas_mm: [Option<u32>; 3],
    pub precio_cent: Option<i64>,
    pub moneda: String,
    pub pagado: bool,
}

/// Ficha de un envío directo con su recogida y su historial.
#[derive(Debug, Clone)]
pub struct FichaEnvioDirecto {
    pub envio: EnvioDirecto,
    pub ficha: FichaOrden,
}

/// Parámetros de los días de transporte (RF-28). Se cambian en «Configuración».
pub const PARAMETRO_DIAS_MISMA_PROVINCIA: &str = "envios.dias_misma_provincia";
pub const PARAMETRO_DIAS_OTRA_PROVINCIA: &str = "envios.dias_otra_provincia";
pub const PARAMETRO_DIAS_EXTRANJERO: &str = "envios.dias_extranjero";

/// Días laborables de transporte según el destino (RF-28). **[PROVISIONAL] PI-31**: la fórmula
/// (provincia por las dos primeras cifras del código postal, sin geocodificar) y el calendario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlazosTransporte {
    pub misma_provincia: u32,
    pub otra_provincia: u32,
    pub extranjero: u32,
}

impl Default for PlazosTransporte {
    /// Valores si falta un parámetro o no es válido: 2, 3 y 5 días.
    fn default() -> Self {
        Self {
            misma_provincia: 2,
            otra_provincia: 3,
            extranjero: 5,
        }
    }
}

/// Lee los plazos de sus parámetros; el que falte o no sea un entero de 1 a 60 toma su valor por
/// defecto.
pub(crate) async fn plazos_transporte(
    conexion: &mut MySqlConnection,
) -> Resultado<PlazosTransporte> {
    let defecto = PlazosTransporte::default();
    let mut leer = async |clave: &str, si_falta: u32| -> Resultado<u32> {
        Ok(nucleo::parametros::por_clave(&mut *conexion, clave)
            .await?
            .and_then(|p| p.valor.trim().parse::<u32>().ok())
            .filter(|d| (1..=60).contains(d))
            .unwrap_or(si_falta))
    };
    Ok(PlazosTransporte {
        misma_provincia: leer(PARAMETRO_DIAS_MISMA_PROVINCIA, defecto.misma_provincia).await?,
        otra_provincia: leer(PARAMETRO_DIAS_OTRA_PROVINCIA, defecto.otra_provincia).await?,
        extranjero: leer(PARAMETRO_DIAS_EXTRANJERO, defecto.extranjero).await?,
    })
}

/// Días laborables entre la contratación y la entrega estimada: los de la misma provincia (dos
/// primeras cifras del código postal), los de otra o los de fuera de España, según `plazos`.
pub fn dias_de_transporte(
    cp_origen: &str,
    cp_destino: &str,
    pais_destino: &str,
    plazos: &PlazosTransporte,
) -> u32 {
    if !pais_destino.eq_ignore_ascii_case("ES") {
        return plazos.extranjero;
    }
    if cp_origen.get(..2).is_some() && cp_origen.get(..2) == cp_destino.get(..2) {
        plazos.misma_provincia
    } else {
        plazos.otra_provincia
    }
}

/// `dias` laborables (de lunes a viernes) después de `desde`; sin festivos (PI-31).
pub fn fecha_estimada(desde: NaiveDate, dias: u32) -> NaiveDate {
    let mut fecha = desde;
    let mut quedan = dias;
    while quedan > 0 {
        fecha = fecha.checked_add_days(Days::new(1)).unwrap_or(fecha);
        if !matches!(fecha.weekday(), Weekday::Sat | Weekday::Sun) {
            quedan -= 1;
        }
    }
    fecha
}

/// Comprueba el peso frente al máximo del tipo.
pub fn validar_peso(peso_g: u32, maximo_del_tipo: Option<u32>) -> Resultado<u32> {
    if peso_g == 0 {
        return Err(ErrorNucleo::validacion("peso_g", "debe ser mayor que 0"));
    }
    if let Some(maximo) = maximo_del_tipo
        && peso_g > maximo
    {
        return Err(ErrorNucleo::validacion(
            "peso_g",
            format!("este tipo admite hasta {maximo} g"),
        ));
    }
    Ok(peso_g)
}

/// Comprueba el largo, el ancho y el alto frente a los máximos del tipo (RF-23). El paquete se
/// puede girar: se compara el lado mayor con el máximo mayor, y así los tres.
pub fn validar_medidas(
    medidas_mm: [Option<u32>; 3],
    maximos_del_tipo: [Option<u32>; 3],
) -> Resultado<Option<[u32; 3]>> {
    let medidas = match medidas_mm {
        [None, None, None] => return Ok(None),
        [Some(largo), Some(ancho), Some(alto)] if largo > 0 && ancho > 0 && alto > 0 => {
            [largo, ancho, alto]
        }
        _ => {
            return Err(ErrorNucleo::validacion(
                "medidas",
                "indica el largo, el ancho y el alto, los tres mayores que 0",
            ));
        }
    };
    let mut lados = medidas;
    let mut maximos = maximos_del_tipo.map(|m| m.unwrap_or(u32::MAX));
    lados.sort_unstable();
    maximos.sort_unstable();
    if lados.iter().zip(&maximos).any(|(lado, max)| lado > max) {
        let cm = maximos_del_tipo.map(|m| {
            m.map_or("sin límite".to_string(), |m| {
                (f64::from(m) / 10.0).to_string().replace('.', ",")
            })
        });
        return Err(ErrorNucleo::validacion(
            "medidas",
            format!(
                "este tipo admite hasta {} cm: elige un tipo de paquete mayor",
                cm.join(" × ")
            ),
        ));
    }
    Ok(Some(medidas))
}

fn validar_codigo_postal(campo: &str, cp: &str, pais: &str) -> Resultado<String> {
    let cp = cp.trim();
    let valido = if pais.eq_ignore_ascii_case("ES") {
        cp.len() == 5 && cp.bytes().all(|b| b.is_ascii_digit())
    } else {
        !cp.is_empty() && cp.len() <= 10
    };
    if valido {
        Ok(cp.to_string())
    } else {
        Err(ErrorNucleo::validacion(
            campo,
            "no es un código postal válido (en España son cinco dígitos)",
        ))
    }
}

fn texto_opcional(campo: &str, valor: Option<&str>, maximo: usize) -> Resultado<Option<String>> {
    match valor.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.chars().count() > maximo => Err(ErrorNucleo::validacion(
            campo,
            format!("admite hasta {maximo} caracteres"),
        )),
        Some(t) => Ok(Some(t.to_string())),
    }
}

fn validar_email(email: Option<&str>) -> Resultado<Option<String>> {
    let email = texto_opcional("destinatario_email", email, 254)?;
    if let Some(e) = &email {
        let partes: Vec<&str> = e.split('@').collect();
        if partes.len() != 2
            || partes[0].is_empty()
            || !partes[1].contains('.')
            || e.chars().any(char::is_whitespace)
        {
            return Err(ErrorNucleo::validacion(
                "destinatario_email",
                "no es un correo válido",
            ));
        }
    }
    Ok(email)
}

/// Tipo, tramo y cotización de una petición (sin tocar nada).
async fn calcular(
    conexion: &mut MySqlConnection,
    p: &PeticionCotizacion<'_>,
    hoy: NaiveDate,
) -> Resultado<(u64, tarifas::TramoTarifa, Vec<tarifas::Extra>, Cotizacion)> {
    let tipo = repo::tipo_paquete_por_codigo(conexion, &p.tipo_paquete.trim().to_uppercase())
        .await?
        .filter(|t| t.estado == "alta")
        .ok_or_else(|| {
            ErrorNucleo::validacion("tipo_paquete", "no es un tipo de paquete disponible")
        })?;
    let peso = validar_peso(p.peso_g, tipo.peso_max_g)?;
    validar_medidas(
        p.medidas_mm,
        [tipo.largo_max_mm, tipo.ancho_max_mm, tipo.alto_max_mm],
    )?;
    let pais = p
        .pais_destino
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or("ES")
        .to_ascii_uppercase();
    let cp_origen = validar_codigo_postal("codigo_postal_origen", p.codigo_postal_origen, "ES")?;
    let cp_destino =
        validar_codigo_postal("codigo_postal_destino", p.codigo_postal_destino, &pais)?;
    let tramo = tarifas::tramo_aplicable(conexion, tipo.id, MODALIDAD_DOMICILIO, peso, hoy)
        .await?
        .ok_or_else(|| {
            ErrorNucleo::validacion(
                "peso_g",
                "no hay tarifa para ese tipo y ese peso: elige otro tipo de paquete",
            )
        })?;
    let extras = tarifas::extras_pedidos(conexion, p.extras, &tramo.moneda).await?;
    let plazos = plazos_transporte(conexion).await?;
    let dias = dias_de_transporte(&cp_origen, &cp_destino, &pais, &plazos);
    let cotizacion = Cotizacion {
        tipo_paquete: tipo.codigo,
        peso_g: peso,
        precio_cent: tramo.precio_cent + extras.iter().map(|x| x.precio_cent).sum::<i64>(),
        moneda: tramo.moneda.clone(),
        extras: extras
            .iter()
            .map(|x| ExtraCotizado {
                codigo: x.codigo.clone(),
                nombre: x.nombre.clone(),
                precio_cent: x.precio_cent,
            })
            .collect(),
        dias_laborables: dias,
        fecha_estimada: fecha_estimada(hoy, dias),
    };
    Ok((tipo.id, tramo, extras, cotizacion))
}

fn envio_de(orden: Orden, e: FilaEnvioDirecto) -> EnvioDirecto {
    EnvioDirecto {
        orden,
        tipo_paquete: e.tipo_paquete,
        peso_g: e.peso_g,
        medidas_mm: [e.largo_mm, e.ancho_mm, e.alto_mm],
        precio_cent: e.precio_cent,
        moneda: e.moneda,
        pagado: e.pagado,
    }
}

async fn ficha_directa(
    conexion: &mut MySqlConnection,
    fila: FilaOrden,
) -> Resultado<FichaEnvioDirecto> {
    let envio = repo::envio_directo_de_orden(conexion, fila.id)
        .await?
        .ok_or_else(no_encontrada)?;
    let ficha = ficha(conexion, fila).await?;
    Ok(FichaEnvioDirecto {
        envio: envio_de(ficha.orden.clone(), envio),
        ficha,
    })
}

/// Orden directa del cliente (bloqueada si `bloquear`); 404 si no existe o no es suya.
async fn orden_del_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    id: u64,
    bloquear: bool,
) -> Resultado<(FilaOrden, FilaEnvioDirecto)> {
    let fila = repo::orden_por_id(conexion, id, bloquear)
        .await?
        .filter(|f| f.tipo == TipoOrden::Directo.como_texto())
        .ok_or_else(no_encontrada)?;
    let envio = repo::envio_directo_de_orden(conexion, id)
        .await?
        .filter(|e| e.cliente_id == Some(cliente_id))
        .ok_or_else(no_encontrada)?;
    Ok((fila, envio))
}

async fn cliente_del_actor(
    conexion: &mut MySqlConnection,
    actor: &Sujeto,
) -> Resultado<Option<terceros::interfaz::ClienteBreve>> {
    terceros::interfaz::cliente_de_usuario(conexion, actor.usuario_id).await
}

/// Avisa al cliente de un envío directo de que ha cambiado de estado (RF-88); en los momentos
/// clave (sale a reparto, se entrega, incidencia o cancelación), también por correo. Lo llama
/// [`transiciones::aplicar_cambio`] dentro de la misma transacción. Devuelve a quién avisó.
pub(crate) async fn avisar_cambio(
    conexion: &mut MySqlConnection,
    fila: &FilaOrden,
    estado: EstadoOrden,
) -> Resultado<Option<u64>> {
    let Some(usuario) = fila.cliente_usuario_id else {
        return Ok(None);
    };
    if !interfaz::usuario_activo(conexion, usuario).await? {
        return Ok(None);
    }
    let titulo = format!(
        "Tu envío {}: {}",
        fila.codigo,
        estado.nombre().to_lowercase()
    );
    let cuerpo = format!(
        "El envío {} a {} ha pasado a «{}».",
        fila.codigo,
        fila.localidad,
        estado.nombre()
    );
    let mut aviso = notif::interfaz::NuevoAviso::new(EVENTO_ENVIO_DIRECTO, &titulo)
        .con_cuerpo(&cuerpo)
        .sobre(ENTIDAD_ORDEN, fila.id);
    if matches!(
        estado,
        EstadoOrden::EnReparto
            | EstadoOrden::Entregada
            | EstadoOrden::Incidencia
            | EstadoOrden::Cancelada
    ) {
        aviso = aviso.tambien_por_correo();
    }
    notif::interfaz::avisar(
        conexion,
        &notif::interfaz::Destino::Usuario(usuario),
        &aviso,
    )
    .await?;
    Ok(Some(usuario))
}

impl ServicioEnvios {
    /// Cotiza un envío directo sin contratarlo (público; RL2 §3, RF-24, RF-28).
    pub async fn cotizar_envio(&self, p: &PeticionCotizacion<'_>) -> Resultado<Cotizacion> {
        let mut conexion = self.pool.acquire().await?;
        let (_, _, _, cotizacion) = calcular(&mut conexion, p, Utc::now().date_naive()).await?;
        Ok(cotizacion)
    }

    /// Contrata un envío directo con la cuenta del cliente (permiso
    /// `envios.mis_envios_contratar`; RF-145). Queda pendiente de pago (simulado).
    pub async fn contratar_envio_directo(
        &self,
        actor: &Sujeto,
        datos: &NuevoEnvioDirecto<'_>,
    ) -> Resultado<FichaEnvioDirecto> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_CONTRATAR, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                None,
                json!({ "tipo": "directo" }),
                permiso::MIS_ENVIOS_CONTRATAR,
            )
            .await);
        }
        let cliente = cliente_del_actor(&mut tx, actor)
            .await?
            .filter(|c| c.estado == "alta")
            .ok_or_else(|| {
                ErrorNucleo::Conflicto(
                    "tu cuenta no tiene ficha de cliente de alta: pide a amaSón que la complete"
                        .into(),
                )
            })?;

        // Dónde se recoge: la dirección que da o su dirección de envío preferida.
        let preferida = match datos.recogida {
            Some(_) => None,
            None => {
                let id = terceros::interfaz::direccion_de_envio_preferida(&mut tx, cliente.id)
                    .await?
                    .ok_or_else(|| {
                        ErrorNucleo::validacion(
                            "recogida",
                            "indica dónde recoger el paquete: no tienes ninguna dirección guardada",
                        )
                    })?;
                terceros::interfaz::direccion(&mut tx, id).await?
            }
        };
        let recogida = match (&datos.recogida, &preferida) {
            (Some(r), _) => *r,
            (None, Some(d)) => DireccionDestino {
                destinatario: &cliente.nombre,
                linea1: &d.linea1,
                linea2: d.linea2.as_deref(),
                codigo_postal: &d.codigo_postal,
                localidad: &d.localidad,
                provincia: &d.provincia,
                pais: &d.pais,
            },
            (None, None) => {
                return Err(ErrorNucleo::validacion(
                    "recogida",
                    "indica dónde recoger el paquete",
                ));
            }
        };
        if !recogida.pais.trim().eq_ignore_ascii_case("ES") {
            return Err(ErrorNucleo::validacion(
                "recogida.pais",
                "de momento solo se recoge en España",
            ));
        }
        let destino = dominio::validar_destino(&datos.destino)?;
        let recogidas = dominio::validar_recogidas(
            Origen::Cliente,
            &[DatosRecogida {
                proveedor_id: None,
                direccion: recogida,
                telefono: datos.recogida_telefono,
                unidades: 1,
            }],
        )?;
        let telefono = texto_opcional("destinatario_telefono", datos.destinatario_telefono, 20)?;
        let email = validar_email(datos.destinatario_email)?;
        let hoy = Utc::now().date_naive();
        let (tipo_paquete_id, tramo, extras, cotizacion) = calcular(
            &mut tx,
            &PeticionCotizacion {
                tipo_paquete: datos.tipo_paquete,
                peso_g: datos.peso_g,
                medidas_mm: datos.medidas_mm,
                codigo_postal_origen: &recogidas[0].direccion.codigo_postal,
                codigo_postal_destino: &destino.codigo_postal,
                pais_destino: Some(&destino.pais),
                extras: datos.extras,
            },
            hoy,
        )
        .await?;

        let estado = EstadoOrden::Recibida;
        let (id, codigo) = repo::crear_orden(
            &mut tx,
            &DatosOrden {
                tipo: TipoOrden::Directo.como_texto(),
                orden_origen_id: None,
                motivo: None,
                pago_vuelta: "pendiente",
                pedido_id: None,
                // Se sustituye por su propio número al crearla (repo::crear_orden).
                pedido_codigo: "-",
                cliente_usuario_id: Some(actor.usuario_id),
                origen: Origen::Cliente.como_texto(),
                almacen_id: None,
                unidades: 1,
                destino: &destino,
                direccion_destino_id: None,
                punto_destino_id: None,
                plazo_entrega: cotizacion.fecha_estimada,
                estado: estado.como_texto(),
            },
            actor.usuario_id,
        )
        .await?;
        repo::crear_recogidas(&mut tx, id, &recogidas).await?;
        repo::apuntar_evento(
            &mut tx,
            id,
            estado.como_texto(),
            Some(actor.usuario_id),
            OrigenCambio::Cliente.como_texto(),
            Some("Contratado por el cliente; pendiente de pago"),
        )
        .await?;
        let envio_id = transiciones::crear_envio_de_orden(
            &mut tx,
            &transiciones::EnvioDeOrden {
                orden_id: id,
                orden_codigo: &codigo,
                tipo: TipoOrden::Directo,
                pedido_id: None,
                remitente: Some(&recogidas[0].direccion.destinatario),
                destinatario: &destino.destinatario,
                direccion_destino_id: None,
                punto_destino_id: None,
                plazo_entrega: cotizacion.fecha_estimada,
                almacen_id: None,
                peso_g: Some(cotizacion.peso_g),
                tipo_paquete_id: Some(tipo_paquete_id),
                unidades: 1,
                creado_por: actor.usuario_id,
            },
        )
        .await?;
        repo::completar_envio_directo(
            &mut tx,
            envio_id,
            &DatosEnvioDirecto {
                cliente_id: cliente.id,
                tarifa_id: tramo.id,
                precio_cent: cotizacion.precio_cent,
                moneda: &tramo.moneda,
                destinatario_telefono: telefono.as_deref(),
                destinatario_email: email.as_deref(),
                medidas_mm: datos.medidas_mm,
            },
        )
        .await?;
        repo::apuntar_extras_de_envio(&mut tx, envio_id, &extras).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_ORDEN)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "codigo": codigo,
                    "tipo": TipoOrden::Directo.como_texto(),
                    "cliente_id": cliente.id,
                    "tipo_paquete": cotizacion.tipo_paquete,
                    "peso_g": cotizacion.peso_g,
                    "medidas_mm": datos.medidas_mm,
                    "precio_cent": cotizacion.precio_cent,
                    "tarifa_id": tramo.id,
                    "extras": extras.iter().map(|x| &x.codigo).collect::<Vec<_>>(),
                    "recogida": {
                        "codigo_postal": recogidas[0].direccion.codigo_postal,
                        "localidad": recogidas[0].direccion.localidad,
                    },
                    "destino": {
                        "codigo_postal": destino.codigo_postal,
                        "localidad": destino.localidad,
                        "pais": destino.pais,
                    },
                    "plazo_entrega": cotizacion.fecha_estimada.to_string(),
                })),
        )
        .await?;
        let fila = repo::orden_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let ficha = ficha_directa(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(ficha)
    }

    /// Envíos directos del cliente que ha iniciado sesión, del más reciente al más antiguo
    /// (permiso `envios.mis_envios_ver`; RF-26, RF-70).
    pub async fn mis_envios_directos(
        &self,
        actor: &Sujeto,
        pagina: u32,
        tam: u32,
        orden: Option<&str>,
    ) -> Resultado<Pagina<EnvioDirecto>> {
        let orden = orden::Orden::analizar(orden, repo::ORDEN_DIRECTOS)?;
        validar_paginacion(pagina, tam)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_VER, None) {
            return Err(prohibido(permiso::MIS_ENVIOS_VER));
        }
        let Some(cliente) = cliente_del_actor(&mut conexion, actor).await? else {
            return Ok(Pagina {
                datos: Vec::new(),
                pagina,
                tam,
                total: 0,
            });
        };
        let (filas, total) = repo::ordenes_directas_de_cliente(
            &mut conexion,
            cliente.id,
            tam,
            u64::from(pagina - 1) * u64::from(tam),
            &orden,
        )
        .await?;
        let mut datos = Vec::with_capacity(filas.len());
        for f in filas {
            let envio = repo::envio_directo_de_orden(&mut conexion, f.id)
                .await?
                .ok_or_else(no_encontrada)?;
            datos.push(envio_de(Orden::try_from(f)?, envio));
        }
        Ok(Pagina {
            datos,
            pagina,
            tam,
            total,
        })
    }

    /// Ficha de un envío directo propio (permiso `envios.mis_envios_ver`). 404 si no es suyo.
    pub async fn mi_envio_directo(&self, actor: &Sujeto, id: u64) -> Resultado<FichaEnvioDirecto> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_VER, None) {
            return Err(prohibido(permiso::MIS_ENVIOS_VER));
        }
        let cliente = cliente_del_actor(&mut conexion, actor)
            .await?
            .ok_or_else(no_encontrada)?;
        let (fila, _) = orden_del_cliente(&mut conexion, cliente.id, id, false).await?;
        ficha_directa(&mut conexion, fila).await
    }

    /// Paga un envío directo propio con el pago simulado (permiso `envios.mis_envios_contratar`).
    ///
    /// **[PROVISIONAL] PI-112, RNF-18:** no hay pasarela (la aplicación solo funciona en la red
    /// local y sin servicios externos), así que el pago se da por bueno y queda en la auditoría.
    pub async fn pagar_envio_directo(
        &self,
        actor: &Sujeto,
        id: u64,
    ) -> Resultado<FichaEnvioDirecto> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_CONTRATAR, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                Some(id),
                json!({ "pago": "simulado" }),
                permiso::MIS_ENVIOS_CONTRATAR,
            )
            .await);
        }
        let cliente = cliente_del_actor(&mut tx, actor)
            .await?
            .ok_or_else(no_encontrada)?;
        let (fila, envio) = orden_del_cliente(&mut tx, cliente.id, id, true).await?;
        if envio.pagado || fila.pago_vuelta != "pendiente" {
            return Err(ErrorNucleo::Conflicto("este envío ya está pagado".into()));
        }
        if fila.estado == EstadoOrden::Cancelada.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "un envío cancelado no se paga".into(),
            ));
        }
        repo::marcar_directo_pagado(&mut tx, id, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_ORDEN)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(json!({ "pagado": false }))
                .con_despues(json!({
                    "pagado": true,
                    "pago": "simulado",
                    "precio_cent": envio.precio_cent,
                })),
        )
        .await?;
        let fila = repo::orden_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let ficha = ficha_directa(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(ficha)
    }

    /// Cancela un envío directo propio mientras no se haya recogido (permiso
    /// `envios.mis_envios_cancelar_devolver`; RN-10). El pago simulado no se devuelve porque no
    /// hubo cobro (**[PROVISIONAL] PI-112**).
    pub async fn cancelar_envio_directo(
        &self,
        actor: &Sujeto,
        id: u64,
        motivo: Option<&str>,
    ) -> Resultado<FichaEnvioDirecto> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_CANCELAR_DEVOLVER, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                Some(id),
                json!({ "estado": "cancelada" }),
                permiso::MIS_ENVIOS_CANCELAR_DEVOLVER,
            )
            .await);
        }
        let cliente = cliente_del_actor(&mut tx, actor)
            .await?
            .ok_or_else(no_encontrada)?;
        let (fila, _) = orden_del_cliente(&mut tx, cliente.id, id, true).await?;
        let estado = crate::interfaz::estado_de_texto(&fila.estado)?;
        if !matches!(
            estado,
            EstadoOrden::Recibida | EstadoOrden::RecogidaPendiente
        ) {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede cancelar antes de que lo recojamos".into(),
            ));
        }
        let nota = motivo
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .unwrap_or("Cancelado por el cliente");
        transiciones::aplicar_cambio(
            &mut tx,
            &fila,
            EstadoOrden::Cancelada,
            Some(nota),
            Some(actor.usuario_id),
            OrigenCambio::Cliente,
        )
        .await?;
        let fila = repo::orden_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let ficha = ficha_directa(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(ficha)
    }
}

/// Recorrido de un envío directo a domicilio.
pub fn recorrido() -> Recorrido {
    Recorrido::de_tipo(TipoOrden::Directo, Origen::Cliente, false)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_plazo_depende_de_la_distancia_y_salta_los_fines_de_semana() {
        assert_eq!(
            dias_de_transporte("29001", "29600", "ES", &PlazosTransporte::default()),
            2
        );
        assert_eq!(
            dias_de_transporte("29001", "28001", "ES", &PlazosTransporte::default()),
            3
        );
        assert_eq!(
            dias_de_transporte("29001", "75001", "FR", &PlazosTransporte::default()),
            5
        );
        // Viernes 18 dic 2026 + 2 laborables = martes 22.
        let viernes = NaiveDate::from_ymd_opt(2026, 12, 18).expect("fecha");
        assert_eq!(
            fecha_estimada(viernes, 2),
            NaiveDate::from_ymd_opt(2026, 12, 22).expect("fecha")
        );
    }

    #[test]
    fn valida_peso_codigo_postal_y_correo() {
        let peq = [Some(400), Some(300), Some(150)];
        let m = |l, a, h| [Some(l), Some(a), Some(h)];
        assert_eq!(validar_medidas([None; 3], peq).ok(), Some(None));
        assert_eq!(
            validar_medidas(m(150, 400, 300), peq).ok(),
            Some(Some([150, 400, 300])),
            "girado cabe"
        );
        assert!(validar_medidas(m(400, 300, 151), peq).is_err());
        assert!(validar_medidas(m(400, 0, 100), peq).is_err());
        assert!(validar_medidas([Some(100), None, Some(100)], peq).is_err());
        assert!(validar_medidas(m(9_000, 300, 150), [None, Some(300), Some(150)]).is_ok());
        assert!(validar_peso(0, None).is_err());
        assert!(validar_peso(2001, Some(2000)).is_err());
        assert_eq!(validar_peso(2000, Some(2000)).ok(), Some(2000));
        assert!(validar_codigo_postal("cp", "2900", "ES").is_err());
        assert!(validar_codigo_postal("cp", "75001", "FR").is_ok());
        assert!(validar_email(Some("ana@example.com")).is_ok());
        assert!(validar_email(Some("ana@example")).is_err());
        assert_eq!(validar_email(Some("  ")).ok(), Some(None));
    }

    #[test]
    fn un_envio_directo_se_recoge_y_se_entrega() {
        use EstadoOrden::*;
        let r = recorrido();
        assert_eq!(
            r.pasos(),
            &[
                Recibida,
                RecogidaPendiente,
                Recogida,
                EnTransito,
                EnReparto,
                Entregada
            ]
        );
        assert!(r.permite(Recibida, Cancelada));
    }
}

/// Casos del plan de pruebas, bloque de Kenneth (T-ENV-A04, A05).
#[cfg(test)]
mod casos_qa {
    use super::*;

    // T-ENV-A04 · RF-28 · [PROVISIONAL · PI-31] fórmula y calendario
    #[test]
    fn pi31_el_plazo_estimado_salta_el_fin_de_semana() {
        assert_eq!(
            dias_de_transporte("29001", "29590", "ES", &PlazosTransporte::default()),
            2,
            "misma provincia"
        );
        assert_eq!(
            dias_de_transporte("28001", "29005", "ES", &PlazosTransporte::default()),
            3,
            "otra provincia"
        );
        assert_eq!(
            dias_de_transporte("28001", "75001", "FR", &PlazosTransporte::default()),
            5,
            "fuera de España"
        );
        assert_eq!(
            dias_de_transporte("28001", "28001", "es", &PlazosTransporte::default()),
            2,
            "país sin distinguir mayúsculas"
        );
        // Jueves 17 dic 2026 + 2 laborables: lunes 21; viernes + 1: lunes.
        let jueves = NaiveDate::from_ymd_opt(2026, 12, 17).expect("fecha");
        assert_eq!(
            fecha_estimada(jueves, 2),
            NaiveDate::from_ymd_opt(2026, 12, 21).expect("fecha")
        );
        let viernes = NaiveDate::from_ymd_opt(2026, 12, 18).expect("fecha");
        assert_eq!(
            fecha_estimada(viernes, 1),
            NaiveDate::from_ymd_opt(2026, 12, 21).expect("fecha")
        );
        let sabado = NaiveDate::from_ymd_opt(2026, 12, 19).expect("fecha");
        assert_eq!(
            fecha_estimada(sabado, 1),
            NaiveDate::from_ymd_opt(2026, 12, 21).expect("fecha")
        );
        assert_eq!(fecha_estimada(jueves, 0), jueves);
    }

    // T-ENV-A05 · RF-23, RF-24, PI-15
    #[test]
    fn rf24_valida_el_peso_frente_al_tipo() {
        assert!(validar_peso(0, None).is_err());
        assert_eq!(
            validar_peso(2_000, Some(2_000)).expect("en el límite"),
            2_000
        );
        assert!(validar_peso(2_001, Some(2_000)).is_err());
        assert_eq!(validar_peso(50_000, None).expect("sin máximo"), 50_000);
    }
}
