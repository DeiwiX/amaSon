//! Rutas del día y sus acciones (RF-44, RF-49, RN-15; PI-49, PI-50, PI-107; D-15 de ADR-0023).
//!
//! Las acciones son las mismas para la aplicación del repartidor y para el panel (y, más
//! adelante, para el simulador, que las llama por [`crate::interfaz`]):
//! - **Iniciar:** la ruta pasa a «en curso» y las entregas, a «en reparto».
//! - **Registrar un intento** en una parada: entregado → orden entregada; recogida hecha → orden
//!   recogida (una devolución sigue «en tránsito» hacia el centro). Si falla una entrega con el
//!   destinatario ausente y le quedan intentos, se vuelve a intentar al final de la ruta (D-15).
//! - **Cerrar:** lo que no se entregó vuelve al centro y su orden pasa a incidencia; lo cancelado
//!   en reparto y lo recogido entra en el almacén (RN-08, RN-10).
//!
//! Cada cambio sube la versión de la ruta y recalcula la hora estimada de lo pendiente (PI-31).
//! Las altas de rutas las hace la planificación ([`crate::planificacion`]).

use chrono::{DateTime, Duration, NaiveDate, Utc};
use docs::almacen::Almacen;
use envios::interfaz::{self as envios_if, Estado, OrigenCambio};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, Enrutador, Punto, ResultadoIntento, TrasFallo};
use crate::permiso;
use crate::planificacion::centro_logistico;
use crate::repositorio::{self as repo, FilaParada, FilaRuta, NuevaParada};
use crate::servicio::{
    self, Contexto, ENTIDAD_PARADA, ENTIDAD_RUTA, ServicioReparto, avisar_repartidor, denegar,
    sin_permiso,
};

/// Parada vista desde fuera, con el destino de su orden.
#[derive(Debug, Clone, PartialEq)]
pub struct Parada {
    pub id: u64,
    pub orden: u16,
    /// `entrega`, `recogida`, `recogida_devolucion`…
    pub tipo: String,
    pub orden_id: Option<u64>,
    pub orden_codigo: Option<String>,
    pub destinatario: Option<String>,
    pub direccion: Option<String>,
    pub codigo_postal: Option<String>,
    pub latitud: Option<f64>,
    pub longitud: Option<f64>,
    pub hora_estimada: Option<DateTime<Utc>>,
    pub hora_real: Option<DateTime<Utc>>,
    /// `pendiente`, `completada`, `fallida` o `anulada`.
    pub estado: String,
    /// Tiene foto del justificante de una entrega fallida; la abre solo quien tiene
    /// `reparto.pruebas_entrega_ver` ([`ServicioReparto::justificante_de_parada`]).
    pub con_justificante: bool,
}

/// Foto del justificante de una entrega fallida, para enseñarla a quien puede verla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FotoJustificante {
    pub nombre: String,
    pub tipo_mime: String,
    pub contenido: Vec<u8>,
}

/// Ruta con sus paradas.
#[derive(Debug, Clone, PartialEq)]
pub struct Ruta {
    pub id: u64,
    pub fecha: NaiveDate,
    pub vehiculo_id: u64,
    pub repartidor_id: u64,
    pub zona_id: Option<u64>,
    /// Número del servicio por base y tipo de vehículo (`MLG-F-000001`).
    pub codigo_servicio: Option<String>,
    /// `planificada`, `en_curso`, `finalizada` o `cancelada`.
    pub estado: String,
    pub distancia_estimada_m: Option<u32>,
    pub duracion_estimada_s: Option<u32>,
    pub inicio_real: Option<DateTime<Utc>>,
    pub fin_real: Option<DateTime<Utc>>,
    pub version: u32,
    pub paradas: Vec<Parada>,
}

/// Seguimiento de un envío para su comprador con sesión (D-05, RN-26): sin posición.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeguimientoCliente {
    pub orden_codigo: String,
    pub estado: Estado,
    /// Paradas que el repartidor hará antes de la suya, si su envío va en una ruta.
    pub paradas_antes: Option<u32>,
    pub hora_estimada: Option<DateTime<Utc>>,
    pub plazo_entrega: NaiveDate,
}

fn ruta_no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("ruta".into())
}

fn parada_no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("parada".into())
}

/// Monta la vista de una ruta con el destino de cada parada.
pub(crate) async fn vista_ruta(conexion: &mut MySqlConnection, f: FilaRuta) -> Resultado<Ruta> {
    let mut paradas = Vec::new();
    for p in repo::paradas_de_ruta(conexion, f.id).await? {
        let destino = match p.orden_id {
            Some(id) => envios_if::destino_de_orden(conexion, id).await?,
            None => None,
        };
        let sitio = destino.as_ref().map(|d| {
            if p.tipo.starts_with("recogida") {
                d.recogidas
                    .first()
                    .cloned()
                    .unwrap_or_else(|| d.destino.clone())
            } else {
                d.destino.clone()
            }
        });
        paradas.push(Parada {
            id: p.id,
            orden: p.orden,
            orden_codigo: destino.as_ref().map(|d| d.codigo.clone()),
            destinatario: sitio.as_ref().map(|s| s.destinatario.clone()),
            direccion: sitio.as_ref().map(|s| match &s.linea2 {
                Some(l2) => format!("{}, {l2}", s.linea1),
                None => s.linea1.clone(),
            }),
            codigo_postal: sitio.map(|s| s.codigo_postal),
            tipo: p.tipo,
            orden_id: p.orden_id,
            latitud: p.latitud,
            longitud: p.longitud,
            hora_estimada: p.hora_estimada,
            hora_real: p.hora_real,
            estado: p.estado,
            con_justificante: p.con_justificante,
        });
    }
    Ok(Ruta {
        id: f.id,
        fecha: f.fecha,
        vehiculo_id: f.vehiculo_id,
        repartidor_id: f.repartidor_id,
        zona_id: f.zona_id,
        codigo_servicio: f.codigo_servicio,
        estado: f.estado,
        distancia_estimada_m: f.distancia_estimada_m,
        duracion_estimada_s: f.duracion_estimada_s,
        inicio_real: f.inicio_real,
        fin_real: f.fin_real,
        version: f.version,
        paradas,
    })
}

/// Punto de una parada (si tiene coordenadas).
fn punto(p: &FilaParada) -> Option<Punto> {
    Some(Punto::new(p.latitud?, p.longitud?))
}

/// Recalcula la hora estimada de las paradas pendientes de una ruta desde la última parada hecha
/// (o el centro) y sube su versión (RF-132, PI-31). Devuelve la versión nueva.
pub(crate) async fn recalcular(
    conexion: &mut MySqlConnection,
    ruta: &FilaRuta,
    usuario_id: Option<u64>,
) -> Resultado<u32> {
    let enrutador = servicio::enrutador(conexion).await?;
    let servicio_parada = servicio::tiempo_servicio(conexion).await?;
    let (_, centro) = centro_logistico(conexion).await?;
    let paradas = repo::paradas_de_ruta(conexion, ruta.id).await?;
    let hechas = paradas
        .iter()
        .filter(|p| p.estado == "completada" || p.estado == "fallida")
        .max_by_key(|p| (p.hora_real, p.orden));
    let desde = hechas.and_then(punto).unwrap_or(centro);
    let pendientes: Vec<&FilaParada> = paradas.iter().filter(|p| p.estado == "pendiente").collect();
    let salida = match ruta.estado.as_str() {
        "en_curso" => Utc::now().max(hechas.and_then(|p| p.hora_real).unwrap_or_default()),
        _ => pendientes
            .iter()
            .filter_map(|p| p.hora_estimada)
            .min()
            .unwrap_or_else(Utc::now),
    };
    let puntos: Vec<Punto> = pendientes
        .iter()
        .map(|p| punto(p).unwrap_or(desde))
        .collect();
    let horas = dominio::horas_estimadas(desde, salida, &puntos, servicio_parada, &enrutador);
    for (p, hora) in pendientes.iter().zip(&horas) {
        repo::reordenar_parada(conexion, p.id, p.orden, Some(*hora)).await?;
    }
    let mut distancia = 0.0;
    let mut anterior = desde;
    for p in &puntos {
        distancia += enrutador.distancia_m(anterior, *p);
        anterior = *p;
    }
    distancia += enrutador.distancia_m(anterior, centro);
    let fin = horas.last().copied().unwrap_or(salida)
        + servicio_parada
        + Duration::seconds(enrutador.tiempo_s(anterior, centro).round() as i64);
    let inicio = ruta.inicio_real.unwrap_or(salida);
    repo::nueva_version_ruta(
        conexion,
        ruta.id,
        distancia.round() as u32,
        (fin - inicio).num_seconds().max(0) as u32,
        usuario_id,
    )
    .await
}

/// Inicia una ruta planificada: pasa a «en curso» y sus entregas a «en reparto».
pub(crate) async fn iniciar_en(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    usuario_id: Option<u64>,
    origen: OrigenCambio,
) -> Resultado<()> {
    let ruta = repo::ruta_por_id(conexion, ruta_id, true)
        .await?
        .ok_or_else(ruta_no_encontrada)?;
    if ruta.estado != "planificada" {
        return Err(ErrorNucleo::Conflicto(
            "solo se inicia una ruta planificada".into(),
        ));
    }
    repo::cambiar_estado_ruta(conexion, ruta_id, "en_curso", usuario_id).await?;
    repo::marcar_iniciada_desde(conexion, ruta_id, origen.como_texto()).await?;
    let mut puntos_de_la_ruta = Vec::new();
    for p in repo::paradas_de_ruta(conexion, ruta_id).await? {
        if p.tipo != "entrega" || p.estado != "pendiente" {
            continue;
        }
        let Some(orden_id) = p.orden_id else {
            continue;
        };
        let actual = envios_if::destino_de_orden(conexion, orden_id).await?;
        if let Some(punto) = actual.as_ref().and_then(|d| d.punto_destino_id)
            && !puntos_de_la_ruta.contains(&punto)
        {
            puntos_de_la_ruta.push(punto);
        }
        if actual.is_some_and(|d| d.estado == Estado::EnTransito) {
            envios_if::avanzar(
                conexion,
                orden_id,
                Estado::EnReparto,
                origen,
                usuario_id,
                None,
            )
            .await?;
        }
    }
    crate::servicios::registrar_servicios_de_ruta(conexion, &ruta, &puntos_de_la_ruta, usuario_id)
        .await?;
    let ruta = repo::ruta_por_id(conexion, ruta_id, false)
        .await?
        .ok_or_else(ruta_no_encontrada)?;
    recalcular(conexion, &ruta, usuario_id).await?;
    Ok(())
}

/// Prueba de una entrega tal como llega: quién recibe, su documento y su firma (RN-02, PI-48,
/// PI-51, PI-52). **[PROVISIONAL · PI-112]** pendiente de validación legal.
#[derive(Debug, Clone)]
pub struct DatosPrueba<'a> {
    pub receptor_nombre: &'a str,
    pub es_destinatario: bool,
    /// Obligatoria si recibe otra persona: cómo consta la autorización del destinatario (PI-51).
    pub autorizacion: Option<&'a str>,
    /// `dni`, `nie` o `pasaporte`.
    pub documento_tipo: &'a str,
    pub documento_numero: &'a str,
    /// Firma en PNG: `data:image/png;base64,...`.
    pub firma: &'a str,
}

/// Prueba ya comprobada.
#[derive(Debug, Clone)]
pub(crate) struct PruebaValida {
    pub(crate) nombre: String,
    pub(crate) es_destinatario: bool,
    pub(crate) autorizacion: Option<String>,
    pub(crate) tipo: &'static str,
    /// Documento enmascarado (`****678Z`): lo único que se guarda (PI-112).
    pub(crate) enmascarado: String,
    pub(crate) firma: Vec<u8>,
}

pub(crate) fn validar_prueba(p: &DatosPrueba<'_>) -> Resultado<PruebaValida> {
    let nombre = p.receptor_nombre.trim();
    if nombre.chars().count() < 2 || nombre.chars().count() > 150 {
        return Err(ErrorNucleo::validacion(
            "receptor_nombre",
            "escribe el nombre de quien recibe (de 2 a 150 caracteres)",
        ));
    }
    let autorizacion = p.autorizacion.map(str::trim).filter(|a| !a.is_empty());
    if !p.es_destinatario && autorizacion.is_none() {
        return Err(ErrorNucleo::validacion(
            "autorizacion",
            "otra persona solo con autorización del destinatario (PI-51)",
        ));
    }
    if autorizacion.is_some_and(|a| a.chars().count() > 255) {
        return Err(ErrorNucleo::validacion(
            "autorizacion",
            "como mucho 255 caracteres",
        ));
    }
    let tipo = dominio::tipo_documento(p.documento_tipo)?;
    let numero = dominio::numero_documento(p.documento_numero)?;
    Ok(PruebaValida {
        nombre: nombre.to_string(),
        es_destinatario: p.es_destinatario,
        autorizacion: if p.es_destinatario {
            None
        } else {
            autorizacion.map(str::to_string)
        },
        tipo,
        enmascarado: dominio::enmascarar_documento(&numero),
        firma: dominio::firma_png(p.firma)?,
    })
}

/// Guarda la firma como documento (ADR-0020) y la prueba de cada intento de la entrega.
pub(crate) async fn guardar_prueba(
    conexion: &mut MySqlConnection,
    almacen: &Almacen,
    prueba: &PruebaValida,
    intentos: &[u64],
    usuario_id: u64,
    departamento_id: Option<u64>,
) -> Resultado<()> {
    if intentos.is_empty() {
        return Ok(());
    }
    let firma_id = docs::interfaz::guardar_documento(
        conexion,
        almacen,
        &docs::interfaz::FicheroAjeno {
            modulo: crate::CODIGO,
            nombre: &format!("firma-intento-{}.png", intentos[0]),
            tipo_mime: Some("image/png"),
            contenido: &prueba.firma,
            subido_por: Some(usuario_id),
            departamento_id,
        },
    )
    .await?;
    for intento_id in intentos {
        repo::guardar_prueba_entrega(conexion, *intento_id, prueba, firma_id).await?;
    }
    Ok(())
}

/// Correo interno que hay que dejar a Flota por una entrega fallida (hoja del cliente, 21 dic
/// 2026). Lo entrega la capa `api` con el módulo de correo, si está activo; el aviso de la
/// campana ya se ha dejado dentro de la transacción del intento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvisoFlota {
    /// Personas de Logística con permiso sobre la flota.
    pub usuarios: Vec<u64>,
    pub asunto: String,
    pub texto: String,
    /// Identificador fijo del correo, para no repetirlo.
    pub message_id: String,
}

/// Permiso de quien recibe el aviso de una entrega fallida: quien gestiona la flota.
pub const PERMISO_AVISO_FLOTA: &str = "flota.vehiculos_modificar";

fn motivo_fallida(resultado: ResultadoIntento) -> &'static str {
    match resultado.como_texto() {
        "ausente" => "destinatario ausente",
        "rechazado" => "el destinatario rechaza el paquete",
        "sin_firma" => "el destinatario no firma",
        "direccion_erronea" => "dirección errónea",
        "dejado_en_lugar_acordado" => "dejado en el lugar acordado",
        _ => "otro motivo",
    }
}

/// Avisa por la campana a quien gestiona la flota y prepara el correo interno.
#[allow(clippy::too_many_arguments)]
async fn aviso_entrega_fallida(
    conexion: &mut MySqlConnection,
    ruta: &FilaRuta,
    parada: &FilaParada,
    resultado: ResultadoIntento,
    observaciones: Option<&str>,
    justificante_id: Option<u64>,
    intento_id: u64,
) -> Resultado<AvisoFlota> {
    let orden = match parada.orden_id {
        Some(id) => envios::interfaz::destino_de_orden(conexion, id).await?,
        None => None,
    };
    let vehiculo = flota::interfaz::vehiculo(conexion, ruta.vehiculo_id).await?;
    let repartidor = rrhh::interfaz::empleado(conexion, ruta.repartidor_id).await?;
    let envio = orden.as_ref().map_or("sin orden", |o| o.codigo.as_str());
    let asunto = format!("Entrega fallida: envío {envio}");
    let mut texto = format!(
        "Se ha registrado una entrega fallida.\n\n\
         Envío: {envio}\n\
         Servicio: {}\n\
         Parada: {}\n\
         Vehículo: {}\n\
         Repartidor: {}\n\
         Motivo: {}\n",
        ruta.codigo_servicio.as_deref().unwrap_or("sin número"),
        parada.orden,
        vehiculo
            .as_ref()
            .map_or("desconocido", |v| v.matricula.as_str()),
        repartidor
            .as_ref()
            .map_or("desconocido", |e| e.nombre_completo.as_str()),
        motivo_fallida(resultado),
    );
    if let Some(o) = &orden {
        texto.push_str(&format!(
            "Destino: {}, {} {}\n",
            o.destino.destinatario, o.destino.codigo_postal, o.destino.localidad
        ));
    }
    if let Some(obs) = observaciones.map(str::trim).filter(|o| !o.is_empty()) {
        texto.push_str(&format!("Observaciones: {obs}\n"));
    }
    // La foto no viaja en el correo: la abre en la aplicación solo quien tiene permiso (hoja
    // del cliente, bloque 6).
    match justificante_id {
        Some(_) => texto.push_str(&format!(
            "Foto del justificante: guardada. Ábrela en «Rutas», ruta {} del {}, parada {} \
             (solo la ven las personas autorizadas).\n",
            ruta.codigo_servicio.as_deref().unwrap_or("sin número"),
            ruta.fecha.format("%d/%m/%Y"),
            parada.orden
        )),
        None => texto.push_str("Sin foto del justificante.\n"),
    }
    crate::servicio::avisar_a_logistica(
        conexion,
        PERMISO_AVISO_FLOTA,
        "reparto.entrega_fallida",
        &asunto,
        &texto,
        (crate::servicio::ENTIDAD_PARADA, parada.id),
    )
    .await?;
    // Los mismos destinatarios que el aviso, para el correo interno.
    let usuarios = ident::interfaz::usuarios_con_permiso(
        conexion,
        PERMISO_AVISO_FLOTA,
        Some(crate::servicio::DEPARTAMENTO_LOGISTICA),
    )
    .await?;
    Ok(AvisoFlota {
        usuarios,
        asunto,
        texto,
        message_id: format!("<entrega-fallida-{}-{intento_id}@amason>", parada.id),
    })
}

/// Registra el intento en una parada pendiente de una ruta en curso (PI-49, PI-50, D-15).
pub(crate) async fn registrar_intento_en(
    conexion: &mut MySqlConnection,
    parada_id: u64,
    resultado: ResultadoIntento,
    observaciones: Option<&str>,
    usuario_id: Option<u64>,
    origen: OrigenCambio,
) -> Resultado<Vec<u64>> {
    let parada = repo::parada_por_id(conexion, parada_id, true)
        .await?
        .ok_or_else(parada_no_encontrada)?;
    let ruta = repo::ruta_por_id(conexion, parada.ruta_id, true)
        .await?
        .ok_or_else(ruta_no_encontrada)?;
    if ruta.estado != "en_curso" {
        return Err(ErrorNucleo::Conflicto(
            "la ruta no está en curso: iníciala antes".into(),
        ));
    }
    if parada.estado != "pendiente" {
        return Err(ErrorNucleo::Conflicto(
            "esa parada ya no está pendiente".into(),
        ));
    }
    let observaciones = observaciones.map(str::trim).filter(|o| !o.is_empty());
    if observaciones.is_some_and(|o| o.chars().count() > 255) {
        return Err(ErrorNucleo::validacion(
            "observaciones",
            "como mucho 255 caracteres",
        ));
    }
    let paquetes = repo::paquetes_de_parada(conexion, parada_id).await?;
    let mut numero = 1;
    let mut intentos = Vec::with_capacity(paquetes.len());
    for paquete_id in &paquetes {
        let n = repo::intentos_de_paquete(conexion, *paquete_id).await? + 1;
        if n > 2 {
            return Err(ErrorNucleo::Conflicto(
                "ese paquete ya ha agotado sus intentos".into(),
            ));
        }
        numero = numero.max(n);
        intentos.push(
            repo::registrar_intento(
                conexion,
                *paquete_id,
                parada_id,
                n,
                resultado.como_texto(),
                observaciones,
            )
            .await?,
        );
    }
    let nuevo_estado = if resultado.bien() {
        "completada"
    } else {
        "fallida"
    };
    repo::cambiar_estado_parada(conexion, parada_id, nuevo_estado, usuario_id).await?;

    if let Some(orden_id) = parada.orden_id {
        match (parada.tipo.as_str(), resultado.bien()) {
            ("entrega", true) => {
                envios_if::avanzar(
                    conexion,
                    orden_id,
                    Estado::Entregada,
                    origen,
                    usuario_id,
                    observaciones,
                )
                .await?;
            }
            ("entrega", false) => {
                let maximo = servicio::intentos_max(conexion).await?;
                if dominio::tras_fallo(resultado, numero, maximo) == TrasFallo::OtroIntento {
                    // Segundo intento al final de la ruta (D-15).
                    let siguiente = repo::paradas_de_ruta(conexion, ruta.id)
                        .await?
                        .iter()
                        .map(|p| p.orden)
                        .max()
                        .unwrap_or(0)
                        + 1;
                    let nueva = repo::crear_parada(
                        conexion,
                        &NuevaParada {
                            ruta_id: ruta.id,
                            orden: siguiente,
                            tipo: "entrega",
                            orden_id: Some(orden_id),
                            direccion_id: None,
                            latitud: parada.latitud.unwrap_or_default(),
                            longitud: parada.longitud.unwrap_or_default(),
                            hora_estimada: None,
                            anadida_por: None,
                            fuera_de_ruta: false,
                        },
                        usuario_id,
                    )
                    .await?;
                    for paquete_id in &paquetes {
                        repo::anadir_paquete_a_parada(conexion, nueva, *paquete_id, "entregar")
                            .await?;
                    }
                }
            }
            ("recogida" | "recogida_devolucion", true) => {
                envios_if::avanzar(
                    conexion,
                    orden_id,
                    Estado::Recogida,
                    origen,
                    usuario_id,
                    None,
                )
                .await?;
                if parada.tipo == "recogida_devolucion" {
                    // La devolución vuelve con la furgoneta al centro (plan §2.3).
                    envios_if::avanzar(
                        conexion,
                        orden_id,
                        Estado::EnTransito,
                        OrigenCambio::Sistema,
                        usuario_id,
                        None,
                    )
                    .await?;
                }
            }
            // Una recogida fallida se vuelve a planificar otro día.
            _ => {}
        }
    }
    let ruta = repo::ruta_por_id(conexion, ruta.id, false)
        .await?
        .ok_or_else(ruta_no_encontrada)?;
    recalcular(conexion, &ruta, usuario_id).await?;
    Ok(intentos)
}

/// Cierra una ruta en curso: anula lo pendiente, devuelve al centro lo no entregado (su orden pasa
/// a incidencia) y mete en el almacén lo recogido y lo cancelado en reparto (RN-08, RN-10).
pub(crate) async fn cerrar_en(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    usuario_id: Option<u64>,
    origen: OrigenCambio,
) -> Resultado<()> {
    let ruta = repo::ruta_por_id(conexion, ruta_id, true)
        .await?
        .ok_or_else(ruta_no_encontrada)?;
    if ruta.estado != "en_curso" {
        return Err(ErrorNucleo::Conflicto(
            "solo se cierra una ruta en curso".into(),
        ));
    }
    let (almacen_id, _) = centro_logistico(conexion).await?;
    let paradas = repo::paradas_de_ruta(conexion, ruta_id).await?;
    for p in paradas.iter().filter(|p| p.estado == "pendiente") {
        repo::cambiar_estado_parada(conexion, p.id, "anulada", usuario_id).await?;
    }
    let mut vistas: Vec<u64> = Vec::new();
    for p in &paradas {
        let Some(orden_id) = p.orden_id else {
            continue;
        };
        if vistas.contains(&orden_id) {
            continue;
        }
        vistas.push(orden_id);
        let Some(destino) = envios_if::destino_de_orden(conexion, orden_id).await? else {
            continue;
        };
        match (p.tipo.as_str(), destino.estado) {
            ("entrega", Estado::EnReparto | Estado::EnTransito) => {
                envios_if::registrar_entrada_centro(
                    conexion,
                    orden_id,
                    Some(almacen_id),
                    usuario_id,
                )
                .await?;
                envios_if::avanzar(
                    conexion,
                    orden_id,
                    Estado::Incidencia,
                    origen,
                    usuario_id,
                    Some("No se pudo entregar: vuelve al centro logístico"),
                )
                .await?;
            }
            ("entrega", Estado::Cancelada)
            | ("recogida", Estado::Recogida)
            | ("recogida_devolucion", Estado::EnTransito) => {
                envios_if::registrar_entrada_centro(
                    conexion,
                    orden_id,
                    Some(almacen_id),
                    usuario_id,
                )
                .await?;
            }
            _ => {}
        }
    }
    repo::cambiar_estado_ruta(conexion, ruta_id, "finalizada", usuario_id).await?;
    Ok(())
}

impl ServicioReparto {
    /// Comprueba que el actor puede actuar sobre la ruta: con `reparto.rutas_modificar` cualquiera,
    /// con `reparto.mis_entregas_registrar` solo las suyas. Devuelve el origen del cambio.
    async fn quien_actua(
        &self,
        conexion: &mut MySqlConnection,
        ctx: &Contexto,
        actor: &Sujeto,
        ruta: &FilaRuta,
    ) -> Resultado<Option<OrigenCambio>> {
        if ctx.puede(actor, permiso::RUTAS_MODIFICAR) {
            return Ok(Some(OrigenCambio::Panel));
        }
        if ctx.puede_lo_suyo(actor, permiso::MIS_ENTREGAS_REGISTRAR) {
            let empleado = rrhh::interfaz::empleado_de_usuario(conexion, actor.usuario_id).await?;
            if empleado.is_some_and(|e| e.id == ruta.repartidor_id) {
                return Ok(Some(OrigenCambio::AppRepartidor));
            }
        }
        Ok(None)
    }

    /// Rutas de un día con sus paradas (permiso `reparto.rutas_ver`).
    pub async fn rutas_del_dia(&self, actor: &Sujeto, fecha: NaiveDate) -> Resultado<Vec<Ruta>> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::RUTAS_VER)? {
            return Ok(Vec::new());
        }
        let mut rutas = Vec::new();
        for f in repo::rutas_del_dia(&mut conexion, fecha).await? {
            rutas.push(vista_ruta(&mut conexion, f).await?);
        }
        Ok(rutas)
    }

    /// Cambia el repartidor de una ruta **planificada** (RF-37, RF-38; permiso
    /// `reparto.rutas_modificar`). La ruta pasa a la furgoneta que ese repartidor tiene asignada
    /// en Flota a la hora de salida, o se queda con la suya si no tiene ninguna. 409 si la ruta ya
    /// ha empezado, si el repartidor está ausente ese día o si ya tiene otra ruta ese día; 422 si
    /// el empleado no es repartidor. Avisa al repartidor nuevo y al anterior (PI-107).
    pub async fn cambiar_repartidor(
        &self,
        actor: &Sujeto,
        id: u64,
        repartidor_id: u64,
    ) -> Resultado<Ruta> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RUTAS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_RUTA,
                Some(id),
                json!({ "repartidor_id": repartidor_id }),
                permiso::RUTAS_MODIFICAR,
            )
            .await);
        }
        let ruta = repo::ruta_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(ruta_no_encontrada)?;
        if ruta.estado != "planificada" {
            return Err(ErrorNucleo::Conflicto(
                "solo se cambia el repartidor de una ruta que aún no ha empezado".into(),
            ));
        }
        if ruta.repartidor_id == repartidor_id {
            return vista_ruta(&mut tx, ruta).await;
        }
        let empleado = rrhh::interfaz::empleado(&mut tx, repartidor_id)
            .await?
            .filter(|e| e.es_repartidor)
            .ok_or_else(|| {
                ErrorNucleo::validacion("repartidor_id", "no es un repartidor de alta")
            })?;
        if rrhh::interfaz::esta_ausente(&mut tx, empleado.id, ruta.fecha).await? {
            return Err(ErrorNucleo::Conflicto(
                "ese repartidor está ausente ese día".into(),
            ));
        }
        if repo::rutas_de_repartidor(&mut tx, empleado.id, ruta.fecha)
            .await?
            .iter()
            .any(|r| r.fecha == ruta.fecha && r.id != ruta.id)
        {
            return Err(ErrorNucleo::Conflicto(
                "ese repartidor ya tiene otra ruta ese día".into(),
            ));
        }
        let instante = ruta.fecha.and_hms_opt(12, 0, 0).unwrap_or_default();
        let vehiculo_id = flota::interfaz::vehiculo_de_empleado(&mut tx, empleado.id, instante)
            .await?
            .map_or(ruta.vehiculo_id, |v| v.id);
        let anterior = ruta.clone();
        avisar_repartidor(
            &mut tx,
            &anterior,
            crate::insercion::EVENTO_CAMBIO_RUTA,
            "Ya no llevas una ruta",
            &format!("La ruta del {} pasa a otro repartidor.", ruta.fecha),
        )
        .await?;
        repo::cambiar_repartidor_ruta(&mut tx, id, empleado.id, vehiculo_id, actor.usuario_id)
            .await?;
        let nueva = repo::ruta_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(ruta_no_encontrada)?;
        avisar_repartidor(
            &mut tx,
            &nueva,
            crate::insercion::EVENTO_CAMBIO_RUTA,
            "Tienes una ruta nueva",
            &format!("Te han asignado la ruta del {}.", ruta.fecha),
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(Some(actor.usuario_id), Accion::Modificacion, ENTIDAD_RUTA, id)
                .con_antes(json!({ "repartidor_id": anterior.repartidor_id, "vehiculo_id": anterior.vehiculo_id }))
                .con_despues(json!({ "repartidor_id": empleado.id, "vehiculo_id": vehiculo_id })),
        )
        .await?;
        let vista = vista_ruta(&mut tx, nueva).await?;
        tx.commit().await?;
        Ok(vista)
    }

    /// Órdenes con paquetes listos en el centro que no tienen parada pendiente en ninguna ruta:
    /// las que se pueden añadir a mano a una ruta (RF-132). Permiso `reparto.rutas_ver`.
    pub async fn ordenes_sin_ruta(&self, actor: &Sujeto) -> Resultado<Vec<OrdenSinRuta>> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::RUTAS_VER) {
            return Err(sin_permiso(permiso::RUTAS_VER));
        }
        // Sin centro logístico no hay nada listo para salir: lista vacía, no un error.
        let almacen_id = match centro_logistico(&mut conexion).await {
            Ok((id, _)) => id,
            Err(ErrorNucleo::Conflicto(_)) => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut paquetes: std::collections::BTreeMap<u64, u32> = std::collections::BTreeMap::new();
        for p in envios_if::paquetes_listos(&mut conexion, almacen_id).await? {
            *paquetes.entry(p.orden_id).or_default() += 1;
        }
        let mut salida = Vec::new();
        for (orden_id, n) in paquetes {
            if !repo::paradas_pendientes_de_orden(&mut conexion, orden_id)
                .await?
                .is_empty()
            {
                continue;
            }
            let Some(d) = envios_if::destino_de_orden(&mut conexion, orden_id).await? else {
                continue;
            };
            salida.push(OrdenSinRuta {
                orden_id,
                codigo: d.codigo,
                destinatario: d.destino.destinatario,
                codigo_postal: d.destino.codigo_postal,
                localidad: d.destino.localidad,
                paquetes: n,
            });
        }
        Ok(salida)
    }

    /// Una ruta con sus paradas: con `reparto.rutas_ver` cualquiera; con
    /// `reparto.mis_rutas_ver`, solo las del propio repartidor (404 las demás).
    pub async fn ruta(&self, actor: &Sujeto, id: u64) -> Resultado<Ruta> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        let ve_todas = ctx.puede(actor, permiso::RUTAS_VER);
        if !ve_todas && !ctx.puede_lo_suyo(actor, permiso::MIS_RUTAS_VER) {
            return Err(sin_permiso(permiso::RUTAS_VER));
        }
        let ruta = repo::ruta_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(ruta_no_encontrada)?;
        if !ve_todas {
            let empleado =
                rrhh::interfaz::empleado_de_usuario(&mut conexion, actor.usuario_id).await?;
            if !empleado.is_some_and(|e| e.id == ruta.repartidor_id) {
                return Err(ruta_no_encontrada());
            }
        }
        vista_ruta(&mut conexion, ruta).await
    }

    /// Foto del justificante de una entrega fallida de la parada (la más reciente). Solo la abre
    /// quien tiene `reparto.pruebas_entrega_ver` sobre Logística (hoja del cliente, 21 dic 2026,
    /// bloque 6): a los demás, también al repartidor que la hizo, se les deniega y queda en la
    /// auditoría. Cada apertura queda apuntada como descarga (RF-106).
    /// **[PROVISIONAL · PI-112]** Es un dato que puede ser personal: validación legal pendiente.
    pub async fn justificante_de_parada(
        &self,
        actor: &Sujeto,
        almacen: &Almacen,
        parada_id: u64,
    ) -> Resultado<FotoJustificante> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::PRUEBAS_ENTREGA_VER) {
            return Err(denegar(
                tx,
                actor,
                Accion::Descarga,
                ENTIDAD_PARADA,
                Some(parada_id),
                json!({ "justificante": true }),
                permiso::PRUEBAS_ENTREGA_VER,
            )
            .await);
        }
        repo::parada_por_id(&mut tx, parada_id, false)
            .await?
            .ok_or_else(parada_no_encontrada)?;
        let (documento_id, intento_id) = repo::justificante_de_parada(&mut tx, parada_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("foto del justificante".into()))?;
        let (ficha, contenido) =
            docs::interfaz::contenido_documento(&mut tx, almacen, documento_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Descarga,
                ENTIDAD_PARADA,
                parada_id,
            )
            .con_despues(json!({
                "justificante_documento_id": documento_id,
                "intento_id": intento_id,
            })),
        )
        .await?;
        tx.commit().await?;
        Ok(FotoJustificante {
            nombre: ficha.nombre,
            tipo_mime: ficha.tipo_mime,
            contenido,
        })
    }

    /// Rutas del repartidor enlazado a la cuenta desde hace una semana (permiso
    /// `reparto.mis_rutas_ver`, «Lo suyo»).
    pub async fn mis_rutas(&self, actor: &Sujeto) -> Resultado<Vec<Ruta>> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede_lo_suyo(actor, permiso::MIS_RUTAS_VER) {
            return Err(sin_permiso(permiso::MIS_RUTAS_VER));
        }
        let empleado = rrhh::interfaz::empleado_de_usuario(&mut conexion, actor.usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::NoEncontrado("ficha de empleado enlazada a tu cuenta".into())
            })?;
        let desde = Utc::now().date_naive() - Duration::days(7);
        let mut rutas = Vec::new();
        for f in repo::rutas_de_repartidor(&mut conexion, empleado.id, desde).await? {
            rutas.push(vista_ruta(&mut conexion, f).await?);
        }
        Ok(rutas)
    }

    /// Inicia una ruta planificada (permiso `reparto.rutas_modificar`, o el repartidor de la ruta
    /// con `reparto.mis_entregas_registrar`). 409 si no está planificada.
    pub async fn iniciar_ruta(&self, actor: &Sujeto, id: u64) -> Resultado<Ruta> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        // Sin ninguno de los dos permisos, 403 antes de buscar la ruta: no se revela si existe
        // (QA-63).
        let origen = if ctx.puede(actor, permiso::RUTAS_MODIFICAR)
            || ctx.puede_lo_suyo(actor, permiso::MIS_ENTREGAS_REGISTRAR)
        {
            let ruta = repo::ruta_por_id(&mut tx, id, true)
                .await?
                .ok_or_else(ruta_no_encontrada)?;
            self.quien_actua(&mut tx, &ctx, actor, &ruta).await?
        } else {
            None
        };
        let Some(origen) = origen else {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_RUTA,
                Some(id),
                json!({ "iniciar": true }),
                permiso::RUTAS_MODIFICAR,
            )
            .await);
        };
        iniciar_en(&mut tx, id, Some(actor.usuario_id), origen).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Modificacion,
                ENTIDAD_RUTA,
                id,
            )
            .con_antes(json!({ "estado": "planificada" }))
            .con_despues(json!({ "estado": "en_curso" })),
        )
        .await?;
        let fila = repo::ruta_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(ruta_no_encontrada)?;
        let vista = vista_ruta(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(vista)
    }

    /// Registra el intento en una parada (permiso `reparto.rutas_modificar`, o el repartidor de
    /// la ruta con `reparto.mis_entregas_registrar`). 422 si el resultado no es válido o falta la
    /// prueba de una entrega; 409 si la ruta no está en curso o la parada ya no está pendiente.
    ///
    /// Una entrega hecha (`entregado` en una parada de entrega) necesita la prueba: quién recibe,
    /// su documento y su firma (RN-02, PI-53) **[PROVISIONAL · PI-112]**. La firma se guarda en la
    /// gestión documental (`almacen`) y el documento, solo enmascarado.
    ///
    /// Si la entrega falla, `justificante` puede traer la foto (RF-136, hoja del cliente del
    /// 21 dic 2026) y se devuelve el aviso que hay que dejar a Flota.
    #[allow(clippy::too_many_arguments)]
    pub async fn registrar_intento(
        &self,
        actor: &Sujeto,
        parada_id: u64,
        resultado: &str,
        observaciones: Option<&str>,
        prueba: Option<&DatosPrueba<'_>>,
        justificante: Option<&str>,
        almacen: &Almacen,
    ) -> Resultado<(Ruta, Option<AvisoFlota>)> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let (ruta_id, aviso) = match self
            .intento_del_actor(
                &mut tx,
                &ctx,
                actor,
                parada_id,
                resultado,
                observaciones,
                prueba,
                justificante,
                almacen,
            )
            .await?
        {
            Ok(hecho) => hecho,
            Err(denegado) => {
                return Err(denegar(
                    tx,
                    actor,
                    Accion::Modificacion,
                    ENTIDAD_PARADA,
                    Some(parada_id),
                    denegado,
                    permiso::MIS_ENTREGAS_REGISTRAR,
                )
                .await);
            }
        };
        let fila = repo::ruta_por_id(&mut tx, ruta_id, false)
            .await?
            .ok_or_else(ruta_no_encontrada)?;
        let vista = vista_ruta(&mut tx, fila).await?;
        tx.commit().await?;
        Ok((vista, aviso))
    }

    /// Intento de `actor` en una parada, dentro de la transacción del llamante: permiso, prueba
    /// de entrega, intento y auditoría. `Ok(Err(detalle))` si no tiene permiso (el llamante lo
    /// deniega y audita); si no, el id de la ruta.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn intento_del_actor(
        &self,
        tx: &mut MySqlConnection,
        ctx: &Contexto,
        actor: &Sujeto,
        parada_id: u64,
        resultado: &str,
        observaciones: Option<&str>,
        prueba: Option<&DatosPrueba<'_>>,
        justificante: Option<&str>,
        almacen: &Almacen,
    ) -> Resultado<Result<(u64, Option<AvisoFlota>), serde_json::Value>> {
        let parada = repo::parada_por_id(tx, parada_id, false)
            .await?
            .ok_or_else(parada_no_encontrada)?;
        let ruta = repo::ruta_por_id(tx, parada.ruta_id, false)
            .await?
            .ok_or_else(ruta_no_encontrada)?;
        let Some(origen) = self.quien_actua(tx, ctx, actor, &ruta).await? else {
            return Ok(Err(json!({ "resultado": resultado })));
        };
        let resultado = ResultadoIntento::desde_texto(resultado.trim()).ok_or_else(|| {
            ErrorNucleo::validacion(
                "resultado",
                "entregado, ausente, rechazado, sin_firma, direccion_erronea u otro",
            )
        })?;
        // Los mismos conflictos que registrar_intento_en, antes de pedir la prueba.
        if ruta.estado != "en_curso" {
            return Err(ErrorNucleo::Conflicto(
                "la ruta no está en curso: iníciala antes".into(),
            ));
        }
        if parada.estado != "pendiente" {
            return Err(ErrorNucleo::Conflicto(
                "esa parada ya no está pendiente".into(),
            ));
        }
        let sin_observaciones = observaciones.is_none_or(|o| o.trim().is_empty());
        if resultado == ResultadoIntento::SinFirma && sin_observaciones {
            return Err(ErrorNucleo::validacion(
                "observaciones",
                "explica por qué no firma (PI-53)",
            ));
        }
        let con_prueba = resultado == ResultadoIntento::Entregado && parada.tipo == "entrega";
        let prueba = match (con_prueba, prueba) {
            (true, Some(p)) => Some(validar_prueba(p)?),
            (true, None) => {
                return Err(ErrorNucleo::validacion(
                    "prueba",
                    "una entrega necesita quién recibe, su documento y su firma (RN-02)",
                ));
            }
            (false, Some(_)) => {
                return Err(ErrorNucleo::validacion(
                    "prueba",
                    "la prueba solo acompaña a una entrega hecha",
                ));
            }
            (false, None) => None,
        };
        // Entrega fallida: foto del justificante opcional y aviso a Flota (hoja del cliente,
        // 21 dic 2026; RF-136).
        let fallida = resultado != ResultadoIntento::Entregado && parada.tipo == "entrega";
        let foto = match justificante.map(str::trim).filter(|j| !j.is_empty()) {
            Some(j) if fallida => Some(crate::dominio::foto_justificante(j)?),
            Some(_) => {
                return Err(ErrorNucleo::validacion(
                    "justificante",
                    "la foto del justificante solo acompaña a una entrega fallida",
                ));
            }
            None => None,
        };
        let intentos = registrar_intento_en(
            tx,
            parada_id,
            resultado,
            observaciones,
            Some(actor.usuario_id),
            origen,
        )
        .await?;
        if let Some(p) = &prueba {
            guardar_prueba(tx, almacen, p, &intentos, actor.usuario_id, ctx.logistica).await?;
        }
        let mut justificante_id = None;
        if let (Some((mime, ext, bytes)), Some(primero)) = (&foto, intentos.first()) {
            let id = docs::interfaz::guardar_documento(
                tx,
                almacen,
                &docs::interfaz::FicheroAjeno {
                    modulo: crate::CODIGO,
                    nombre: &format!("justificante-intento-{primero}.{ext}"),
                    tipo_mime: Some(mime),
                    contenido: bytes,
                    subido_por: Some(actor.usuario_id),
                    departamento_id: ctx.logistica,
                },
            )
            .await?;
            repo::guardar_justificante(tx, &intentos, id).await?;
            justificante_id = Some(id);
        }
        let aviso = if fallida {
            Some(
                aviso_entrega_fallida(
                    tx,
                    &ruta,
                    &parada,
                    resultado,
                    observaciones,
                    justificante_id,
                    intentos.first().copied().unwrap_or(0),
                )
                .await?,
            )
        } else {
            None
        };
        auditoria::registrar(
            tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Modificacion,
                ENTIDAD_PARADA,
                parada_id,
            )
            .con_despues(json!({
                "resultado": resultado.como_texto(),
                "observaciones": observaciones,
                // Nunca el número completo ni la firma (PI-112).
                "prueba": prueba.as_ref().map(|p| json!({
                    "receptor": p.nombre,
                    "es_destinatario": p.es_destinatario,
                    "documento": format!("{} {}", p.tipo, p.enmascarado),
                })),
                "justificante_documento_id": justificante_id,
            })),
        )
        .await?;
        Ok(Ok((ruta.id, aviso)))
    }

    /// Cierra una ruta en curso (permiso `reparto.rutas_modificar`, o su repartidor con
    /// `reparto.mis_entregas_registrar`). 409 si no está en curso.
    pub async fn cerrar_ruta(&self, actor: &Sujeto, id: u64) -> Resultado<Ruta> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let ruta = repo::ruta_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(ruta_no_encontrada)?;
        let Some(origen) = self.quien_actua(&mut tx, &ctx, actor, &ruta).await? else {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_RUTA,
                Some(id),
                json!({ "cerrar": true }),
                permiso::RUTAS_MODIFICAR,
            )
            .await);
        };
        cerrar_en(&mut tx, id, Some(actor.usuario_id), origen).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Modificacion,
                ENTIDAD_RUTA,
                id,
            )
            .con_antes(json!({ "estado": "en_curso" }))
            .con_despues(json!({ "estado": "finalizada" })),
        )
        .await?;
        let fila = repo::ruta_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(ruta_no_encontrada)?;
        let vista = vista_ruta(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(vista)
    }

    /// Seguimiento del envío de un pedido para su comprador con sesión (permiso
    /// `reparto.mi_seguimiento_ver`, D-05): estado, paradas que quedan antes de la suya y hora
    /// estimada, sin posición. 404 si el pedido no existe o no es suyo.
    pub async fn seguimiento_cliente(
        &self,
        actor: &Sujeto,
        numero_pedido: &str,
    ) -> Resultado<SeguimientoCliente> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede_lo_suyo(actor, permiso::MI_SEGUIMIENTO_VER) {
            return Err(sin_permiso(permiso::MI_SEGUIMIENTO_VER));
        }
        let entrega = envios_if::entrega_por_numero_pedido(&mut conexion, numero_pedido)
            .await?
            .filter(|e| e.cliente_usuario_id == Some(actor.usuario_id))
            .ok_or_else(|| ErrorNucleo::NoEncontrado("pedido".into()))?;
        let mut seguimiento = SeguimientoCliente {
            orden_codigo: entrega.orden_codigo,
            estado: entrega.estado,
            paradas_antes: None,
            hora_estimada: None,
            plazo_entrega: entrega.plazo_entrega,
        };
        if let Some(suya) = repo::paradas_pendientes_de_orden(&mut conexion, entrega.orden_id)
            .await?
            .into_iter()
            .find(|p| p.tipo == "entrega")
        {
            let antes = repo::paradas_de_ruta(&mut conexion, suya.ruta_id)
                .await?
                .iter()
                .filter(|p| p.estado == "pendiente" && p.orden < suya.orden)
                .count();
            seguimiento.paradas_antes = Some(u32::try_from(antes).unwrap_or(u32::MAX));
            seguimiento.hora_estimada = suya.hora_estimada;
        }
        Ok(seguimiento)
    }
}

/// Orden lista en el centro y sin ruta ([`ServicioReparto::ordenes_sin_ruta`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrdenSinRuta {
    pub orden_id: u64,
    pub codigo: String,
    pub destinatario: String,
    pub codigo_postal: String,
    pub localidad: String,
    pub paquetes: u32,
}
