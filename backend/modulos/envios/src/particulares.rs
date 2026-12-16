//! Envíos que contrata un particular en el portal de Logística, sin pasar por el Marketplace
//! (HU-87, HU-59, HU-60, HU-39; RF-19, RF-20, RF-23, RF-24, RF-25, RF-28; RL2 §3)
//! **[PROPUESTA · RL2]**.
//!
//! - **Tipos de paquete y cotización:** públicos, sin sesión (RL2 §3: «acceso libre para
//!   cotizar»). El precio sale de la tarifa a domicilio vigente del tipo y del tramo de peso
//!   (**[PROVISIONAL] PI-15**) y la fecha estimada, de la distancia aproximada por código postal
//!   (**[PROVISIONAL] PI-31**, RF-28).
//! - **Contratar:** con la cuenta de cliente (permiso `envios.mis_envios_contratar`). Crea un
//!   envío con etiqueta `particular` (PI-14), su paquete con QR y el primer paso de su
//!   trazabilidad, todo en la misma transacción (RNF-08). Recogida y entrega a domicilio. El pago
//!   es simulado (**[PROVISIONAL] PI-112, RNF-18**: sin pasarela externa): el envío queda
//!   pendiente de pago hasta que el cliente lo paga desde «Mis envíos».
//! - **Mis envíos:** los del cliente que ha iniciado sesión (`envios.mis_envios_ver`).
//! - **Bandeja de Logística:** listado, ficha y cambio de estado (`envios.envios_ver`,
//!   `envios.envios_modificar`). Cada cambio queda en la trazabilidad y en la auditoría y avisa
//!   al cliente (**[PROVISIONAL] PI-122**).
//! - **Seguimiento público** por código de seguimiento (RN-11): estado, localidad de destino,
//!   fecha estimada y pasos, sin datos personales.

use chrono::{DateTime, NaiveDate, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;
use terceros::clientes::DatosDireccion;
use terceros::interfaz as terceros_if;

use crate::CODIGO;
use crate::envio::{self, EstadoEnvio, Etiqueta};
use crate::permiso;
use crate::repositorio::{self as repo, DatosEnvio, FilaEnvio, FilaTipoPaquete, FiltroEnvios};
use crate::servicio::{
    DEPARTAMENTO_ENVIOS, Pagina, ServicioEnvios, patron_contiene, permitido, prohibido,
    texto_de_busqueda, validar_paginacion,
};

/// Entidad de la auditoría y de los avisos para los envíos.
pub const ENTIDAD_ENVIO: &str = "envios_envio";

/// Evento de los avisos al cliente cuando cambia el estado de su envío.
pub const EVENTO_ENVIO_CAMBIADO: &str = "envios.envio_cambiado";

/// Modalidad de las tarifas de esta fase: recogida y entrega a domicilio (RL2 §3).
pub const MODALIDAD_DOMICILIO: &str = "domicilio";

/// Tipo de paquete que se puede contratar (RF-23).
#[derive(Debug, Clone)]
pub struct TipoPaquete {
    pub codigo: String,
    pub nombre: String,
    pub peso_max_g: Option<u32>,
    pub largo_max_mm: Option<u32>,
    pub ancho_max_mm: Option<u32>,
    pub alto_max_mm: Option<u32>,
    /// Precio más bajo de sus tramos a domicilio, en céntimos; vacío si no tiene tarifa.
    pub precio_desde_cent: Option<i64>,
    pub moneda: Option<String>,
}

impl From<FilaTipoPaquete> for TipoPaquete {
    fn from(f: FilaTipoPaquete) -> Self {
        Self {
            codigo: f.codigo,
            nombre: f.nombre,
            peso_max_g: f.peso_max_g,
            largo_max_mm: f.largo_max_mm,
            ancho_max_mm: f.ancho_max_mm,
            alto_max_mm: f.alto_max_mm,
            precio_desde_cent: f.precio_desde_cent,
            moneda: f.moneda,
        }
    }
}

/// Lo que se pide para cotizar.
#[derive(Debug, Clone)]
pub struct PeticionCotizacion<'a> {
    pub tipo_paquete: &'a str,
    pub peso_g: u32,
    pub codigo_postal_origen: &'a str,
    pub codigo_postal_destino: &'a str,
    /// ISO de dos letras; España si no se indica.
    pub pais_destino: Option<&'a str>,
}

/// Precio y fecha estimada de un envío.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cotizacion {
    pub tipo_paquete: String,
    pub peso_g: u32,
    pub precio_cent: i64,
    pub moneda: String,
    pub dias_laborables: u32,
    pub fecha_estimada: NaiveDate,
}

/// Dirección escrita a mano en el formulario.
#[derive(Debug, Clone)]
pub struct DireccionNueva<'a> {
    pub linea1: &'a str,
    pub linea2: Option<&'a str>,
    pub codigo_postal: &'a str,
    pub localidad: &'a str,
    pub provincia: &'a str,
    pub pais: Option<&'a str>,
}

impl<'a> DireccionNueva<'a> {
    fn datos(&self) -> DatosDireccion<'a> {
        DatosDireccion {
            linea1: self.linea1,
            linea2: self.linea2,
            codigo_postal: self.codigo_postal,
            localidad: self.localidad,
            provincia: self.provincia,
            pais: self.pais,
        }
    }
}

/// Envío que contrata un particular.
#[derive(Debug, Clone)]
pub struct NuevoEnvioParticular<'a> {
    pub tipo_paquete: &'a str,
    pub peso_g: u32,
    /// Dirección de recogida de su libreta; si no se da, se usa `recogida_nueva` y, si tampoco,
    /// su dirección de envío preferida.
    pub direccion_recogida_id: Option<u64>,
    pub recogida_nueva: Option<DireccionNueva<'a>>,
    pub destinatario_nombre: &'a str,
    pub destinatario_telefono: Option<&'a str>,
    pub destinatario_email: Option<&'a str>,
    pub destino: DireccionNueva<'a>,
}

/// Dirección de un envío, para enseñarla.
#[derive(Debug, Clone)]
pub struct DireccionEnvio {
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    pub pais: String,
}

/// Envío tal y como lo ven su cliente y Logística.
#[derive(Debug, Clone)]
pub struct Envio {
    pub id: u64,
    pub codigo_seguimiento: String,
    pub etiqueta: Etiqueta,
    pub remitente_nombre: String,
    pub recogida: Option<DireccionEnvio>,
    pub destinatario_nombre: String,
    pub destinatario_telefono: Option<String>,
    pub destinatario_email: Option<String>,
    pub destino: Option<DireccionEnvio>,
    pub tipo_paquete: Option<String>,
    pub peso_g: Option<u32>,
    pub codigo_qr: Option<String>,
    pub precio_cent: Option<i64>,
    pub moneda: String,
    pub pagado: bool,
    pub estado: EstadoEnvio,
    pub fecha_estimada: Option<NaiveDate>,
    pub entregado_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
    pub actualizado_en: DateTime<Utc>,
}

/// Paso de la trazabilidad de un envío.
#[derive(Debug, Clone)]
pub struct PasoEnvio {
    pub estado: EstadoEnvio,
    pub momento: DateTime<Utc>,
    pub observaciones: Option<String>,
    pub usuario_nombre: Option<String>,
}

/// Ficha de un envío con su trazabilidad.
#[derive(Debug, Clone)]
pub struct FichaEnvio {
    pub envio: Envio,
    pub pasos: Vec<PasoEnvio>,
}

/// Resultado de una operación que avisa a alguien.
#[derive(Debug, Clone)]
pub struct EnvioCambiado {
    pub ficha: FichaEnvio,
    /// Usuarios avisados: quien llama los anuncia por el bus de eventos tras confirmar.
    pub avisados: Vec<u64>,
}

/// Lo que ve cualquiera con el código de seguimiento (RN-11).
#[derive(Debug, Clone)]
pub struct SeguimientoEnvio {
    pub codigo_seguimiento: String,
    pub estado: EstadoEnvio,
    pub codigo_postal: String,
    pub localidad: String,
    pub fecha_estimada: Option<NaiveDate>,
    pub pasos: Vec<(EstadoEnvio, DateTime<Utc>)>,
}

/// Filtros del listado de envíos de Logística.
#[derive(Debug, Clone)]
pub struct FiltroBandeja<'a> {
    pub etiqueta: Option<Etiqueta>,
    pub estado: Option<EstadoEnvio>,
    pub q: Option<&'a str>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroBandeja<'_> {
    fn default() -> Self {
        Self {
            etiqueta: None,
            estado: None,
            q: None,
            pagina: 1,
            tam: 50,
        }
    }
}

fn estado_de(texto: &str) -> Resultado<EstadoEnvio> {
    EstadoEnvio::desde_texto(texto)
        .ok_or_else(|| ErrorNucleo::Interno(format!("estado de envío desconocido: {texto}")))
}

pub(crate) fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("envío".into())
}

async fn direccion(
    conexion: &mut MySqlConnection,
    id: Option<u64>,
) -> Resultado<Option<DireccionEnvio>> {
    let Some(id) = id else { return Ok(None) };
    Ok(terceros_if::direccion(conexion, id)
        .await?
        .map(|d| DireccionEnvio {
            linea1: d.linea1,
            linea2: d.linea2,
            codigo_postal: d.codigo_postal,
            localidad: d.localidad,
            provincia: d.provincia,
            pais: d.pais,
        }))
}

pub(crate) async fn envio_de_fila(
    conexion: &mut MySqlConnection,
    f: FilaEnvio,
) -> Resultado<Envio> {
    let recogida = direccion(conexion, f.direccion_origen_id).await?;
    let destino = direccion(conexion, f.direccion_destino_id).await?;
    Ok(Envio {
        id: f.id,
        etiqueta: Etiqueta::desde_texto(&f.etiqueta)
            .ok_or_else(|| ErrorNucleo::Interno(format!("etiqueta desconocida: {}", f.etiqueta)))?,
        estado: estado_de(&f.estado_codigo)?,
        codigo_seguimiento: f.codigo_seguimiento,
        remitente_nombre: f.remitente_nombre,
        recogida,
        destinatario_nombre: f.destinatario_nombre,
        destinatario_telefono: f.destinatario_telefono,
        destinatario_email: f.destinatario_email,
        destino,
        tipo_paquete: f.tipo_paquete,
        peso_g: f.peso_g,
        codigo_qr: f.codigo_qr,
        precio_cent: f.precio_cent,
        moneda: f.moneda,
        pagado: f.pagado,
        fecha_estimada: f.fecha_estimada,
        entregado_en: f.entregado_en,
        creado_en: f.creado_en,
        actualizado_en: f.actualizado_en.unwrap_or(f.creado_en),
    })
}

pub(crate) async fn ficha_de_fila(
    conexion: &mut MySqlConnection,
    f: FilaEnvio,
) -> Resultado<FichaEnvio> {
    let filas = repo::eventos_de_envio(conexion, f.id).await?;
    let mut pasos = Vec::with_capacity(filas.len());
    for p in filas {
        let usuario_nombre = match p.usuario_id {
            Some(id) => interfaz::trabajador_por_id(conexion, id)
                .await?
                .map(|t| t.nombre),
            None => None,
        };
        pasos.push(PasoEnvio {
            estado: estado_de(&p.estado_codigo)?,
            momento: p.momento,
            observaciones: p.observaciones,
            usuario_nombre,
        });
    }
    Ok(FichaEnvio {
        envio: envio_de_fila(conexion, f).await?,
        pasos,
    })
}

/// Precio y plazo de un envío, sin tocar nada (lo usan la cotización y la contratación).
async fn calcular(
    conexion: &mut MySqlConnection,
    p: &PeticionCotizacion<'_>,
    hoy: NaiveDate,
) -> Resultado<(FilaTipoPaquete, repo::FilaTarifa, Cotizacion)> {
    let codigo = p.tipo_paquete.trim().to_ascii_uppercase();
    let tipo = repo::tipo_paquete_por_codigo(conexion, &codigo, hoy)
        .await?
        .ok_or_else(|| {
            ErrorNucleo::validacion("tipo_paquete", "no es un tipo de paquete disponible")
        })?;
    let peso = envio::validar_peso(p.peso_g, tipo.peso_max_g)?;
    let pais = p
        .pais_destino
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or("ES");
    let cp_origen =
        envio::validar_codigo_postal("codigo_postal_origen", p.codigo_postal_origen, "ES")?;
    let cp_destino =
        envio::validar_codigo_postal("codigo_postal_destino", p.codigo_postal_destino, pais)?;
    let tarifa = repo::tarifa_vigente(conexion, tipo.id, MODALIDAD_DOMICILIO, peso, hoy)
        .await?
        .ok_or_else(|| {
            ErrorNucleo::validacion(
                "peso_g",
                "no hay tarifa para ese tipo y ese peso: elige un tipo mayor",
            )
        })?;
    let dias = envio::dias_de_transporte(&cp_origen, &cp_destino, pais);
    let cotizacion = Cotizacion {
        tipo_paquete: tipo.codigo.clone(),
        peso_g: peso,
        precio_cent: tarifa.precio_cent,
        moneda: tarifa.moneda.clone(),
        dias_laborables: dias,
        fecha_estimada: envio::fecha_estimada(hoy, dias),
    };
    Ok((tipo, tarifa, cotizacion))
}

impl ServicioEnvios {
    /// Tipos de paquete que se pueden contratar, con su precio desde (público; RF-23).
    pub async fn tipos_paquete(&self) -> Resultado<Vec<TipoPaquete>> {
        let mut conexion = self.pool.acquire().await?;
        Ok(
            repo::tipos_paquete_de_alta(&mut conexion, Utc::now().date_naive())
                .await?
                .into_iter()
                .map(Into::into)
                .collect(),
        )
    }

    /// Cotiza un envío sin contratarlo (público; RL2 §3, RF-24, RF-28).
    pub async fn cotizar(&self, peticion: &PeticionCotizacion<'_>) -> Resultado<Cotizacion> {
        let mut conexion = self.pool.acquire().await?;
        let (_, _, cotizacion) = calcular(&mut conexion, peticion, Utc::now().date_naive()).await?;
        Ok(cotizacion)
    }

    /// Contrata un envío a domicilio con la cuenta del cliente (permiso
    /// `envios.mis_envios_contratar`; RF-19, HU-87). Devuelve la ficha del envío creado.
    pub async fn contratar_envio(
        &self,
        actor: &Sujeto,
        datos: &NuevoEnvioParticular<'_>,
    ) -> Resultado<FichaEnvio> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_CONTRATAR, None) {
            return Err(crate::servicio::denegar_en(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_ENVIO,
                None,
                json!({ "cambio": "alta" }),
                permiso::MIS_ENVIOS_CONTRATAR,
            )
            .await);
        }
        let cliente = terceros_if::cliente_de_usuario(&mut tx, actor.usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::Conflicto(
                    "tu cuenta no tiene ficha de cliente: pide a amaSón que la complete".into(),
                )
            })?;
        let id = contratar_en(
            &mut tx,
            &cliente,
            datos,
            actor.usuario_id,
            Etiqueta::Particular,
            "Contratado en el portal de Logística",
        )
        .await?;
        let fila = repo::envio_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let ficha = ficha_de_fila(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(ficha)
    }

    /// Envíos del cliente que ha iniciado sesión, del más reciente al más antiguo (permiso
    /// `envios.mis_envios_ver`; RF-26, RF-70).
    pub async fn mis_envios(
        &self,
        actor: &Sujeto,
        pagina: u32,
        tam: u32,
    ) -> Resultado<Pagina<Envio>> {
        validar_paginacion(pagina, tam)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_VER, None) {
            return Err(prohibido(permiso::MIS_ENVIOS_VER));
        }
        let Some(cliente) =
            terceros_if::cliente_de_usuario(&mut conexion, actor.usuario_id).await?
        else {
            return Ok(Pagina {
                datos: Vec::new(),
                pagina,
                tam,
                total: 0,
            });
        };
        let (filas, total) = repo::listar_envios(
            &mut conexion,
            &FiltroEnvios {
                cliente_id: Some(cliente.id),
                limite: tam,
                desplazamiento: u64::from(pagina - 1) * u64::from(tam),
                ..Default::default()
            },
        )
        .await?;
        let mut datos = Vec::with_capacity(filas.len());
        for f in filas {
            datos.push(envio_de_fila(&mut conexion, f).await?);
        }
        Ok(Pagina {
            datos,
            pagina,
            tam,
            total,
        })
    }

    /// Ficha de un envío propio (permiso `envios.mis_envios_ver`). 404 si no es suyo.
    pub async fn mi_envio(&self, actor: &Sujeto, id: u64) -> Resultado<FichaEnvio> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_VER, None) {
            return Err(prohibido(permiso::MIS_ENVIOS_VER));
        }
        let cliente = terceros_if::cliente_de_usuario(&mut conexion, actor.usuario_id)
            .await?
            .ok_or_else(no_encontrado)?;
        let fila = repo::envio_por_id(&mut conexion, id, false)
            .await?
            .filter(|f| f.cliente_id == Some(cliente.id))
            .ok_or_else(no_encontrado)?;
        ficha_de_fila(&mut conexion, fila).await
    }

    /// Paga un envío propio con el pago simulado (permiso `envios.mis_envios_contratar`).
    ///
    /// **[PROVISIONAL] PI-112, RNF-18:** no hay pasarela: la aplicación solo funciona en la red
    /// local y sin servicios externos, así que el pago se da por bueno y queda en la auditoría.
    /// Cuando se decida el cobro real (Redsys u otro), esta función lo pedirá a facturación.
    pub async fn pagar_mi_envio(&self, actor: &Sujeto, id: u64) -> Resultado<FichaEnvio> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_CONTRATAR, None) {
            return Err(crate::servicio::denegar_en(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_ENVIO,
                Some(id),
                json!({ "pagado": true }),
                permiso::MIS_ENVIOS_CONTRATAR,
            )
            .await);
        }
        let cliente = terceros_if::cliente_de_usuario(&mut tx, actor.usuario_id)
            .await?
            .ok_or_else(no_encontrado)?;
        let fila = repo::envio_por_id(&mut tx, id, true)
            .await?
            .filter(|f| f.cliente_id == Some(cliente.id))
            .ok_or_else(no_encontrado)?;
        if fila.pagado {
            return Err(ErrorNucleo::Conflicto("este envío ya está pagado".into()));
        }
        if estado_de(&fila.estado_codigo)? == EstadoEnvio::Cancelado {
            return Err(ErrorNucleo::Conflicto(
                "un envío cancelado no se paga".into(),
            ));
        }
        repo::marcar_envio_pagado(&mut tx, id, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_ENVIO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_antes(json!({ "pagado": false }))
                .con_despues(json!({
                    "pagado": true,
                    "metodo": "simulado",
                    "importe_cent": fila.precio_cent,
                    "moneda": fila.moneda,
                })),
        )
        .await?;
        let fila = repo::envio_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let ficha = ficha_de_fila(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(ficha)
    }

    /// Envíos para la bandeja de Logística (permiso `envios.envios_ver`; HU-39).
    pub async fn listar_envios(
        &self,
        actor: &Sujeto,
        filtro: &FiltroBandeja<'_>,
    ) -> Resultado<Pagina<Envio>> {
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let q = texto_de_busqueda(filtro.q)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::ENVIOS_VER) {
            return Err(prohibido(permiso::ENVIOS_VER));
        }
        let patron = q.map(patron_contiene);
        let (filas, total) = repo::listar_envios(
            &mut conexion,
            &FiltroEnvios {
                cliente_id: None,
                etiqueta: filtro.etiqueta.map(Etiqueta::como_texto),
                estado: filtro.estado.map(EstadoEnvio::como_texto),
                patron: patron.as_deref(),
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let mut datos = Vec::with_capacity(filas.len());
        for f in filas {
            datos.push(envio_de_fila(&mut conexion, f).await?);
        }
        Ok(Pagina {
            datos,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Ficha de un envío para Logística (permiso `envios.envios_ver`; RF-25).
    pub async fn consultar_envio(&self, actor: &Sujeto, id: u64) -> Resultado<FichaEnvio> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::ENVIOS_VER) {
            return Err(prohibido(permiso::ENVIOS_VER));
        }
        let fila = repo::envio_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        ficha_de_fila(&mut conexion, fila).await
    }

    /// Cambia el estado de un envío (permiso `envios.envios_modificar`), lo apunta en la
    /// trazabilidad y en la auditoría y avisa al cliente (**[PROVISIONAL] PI-122**). Una
    /// incidencia exige explicar qué ha pasado (RF-136 [PROPUESTA], PI-58).
    pub async fn cambiar_estado_envio(
        &self,
        actor: &Sujeto,
        id: u64,
        estado: &str,
        nota: Option<&str>,
    ) -> Resultado<EnvioCambiado> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::ENVIOS_MODIFICAR) {
            return Err(crate::servicio::denegar_en(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_ENVIO,
                Some(id),
                json!({ "estado": estado }),
                permiso::ENVIOS_MODIFICAR,
            )
            .await);
        }
        let destino = EstadoEnvio::desde_texto(estado.trim()).ok_or_else(|| {
            ErrorNucleo::validacion(
                "estado",
                "debe ser solicitado, recogido, en_almacen, en_transito, en_reparto, entregado, \
                 incidencia o cancelado",
            )
        })?;
        let nota = envio::texto_opcional("nota", nota, 255)?;
        if destino == EstadoEnvio::Incidencia && nota.is_none() {
            return Err(ErrorNucleo::validacion(
                "nota",
                "explica qué ha pasado al abrir una incidencia",
            ));
        }
        let fila = repo::envio_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let origen = estado_de(&fila.estado_codigo)?;
        if !origen.puede_pasar_a(destino) {
            return Err(ErrorNucleo::Conflicto(format!(
                "un envío {} no puede pasar a {}",
                origen.nombre().to_lowercase(),
                destino.nombre().to_lowercase()
            )));
        }
        repo::cambiar_estado_envio(
            &mut tx,
            id,
            destino.como_texto(),
            destino == EstadoEnvio::Entregado,
            actor.usuario_id,
        )
        .await?;
        repo::apuntar_evento_envio(
            &mut tx,
            id,
            destino.como_texto(),
            "panel",
            Some(actor.usuario_id),
            nota.as_deref(),
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_ENVIO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": origen.como_texto() }))
                .con_despues(json!({ "estado": destino.como_texto(), "nota": nota })),
        )
        .await?;

        let mut avisados = Vec::new();
        if let Some(cliente_id) = fila.cliente_id
            && let Some(cliente) = terceros_if::cliente(&mut tx, cliente_id).await?
            && let Some(usuario) = cliente.usuario_id
            && interfaz::usuario_activo(&mut tx, usuario).await?
        {
            let titulo = format!(
                "Tu envío {}: {}",
                fila.codigo_seguimiento,
                destino.nombre().to_lowercase()
            );
            let mut cuerpo = format!(
                "El envío {} ha pasado a «{}».",
                fila.codigo_seguimiento,
                destino.nombre()
            );
            if destino == EstadoEnvio::Incidencia
                && let Some(n) = &nota
            {
                cuerpo.push_str(&format!(" Motivo: {n}"));
            }
            let aviso = notif::interfaz::NuevoAviso::new(EVENTO_ENVIO_CAMBIADO, &titulo)
                .con_cuerpo(&cuerpo)
                .sobre(ENTIDAD_ENVIO, id)
                .por(actor.usuario_id);
            notif::interfaz::avisar(&mut tx, &notif::interfaz::Destino::Usuario(usuario), &aviso)
                .await?;
            avisados.push(usuario);
        }
        let fila = repo::envio_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let ficha = ficha_de_fila(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(EnvioCambiado { ficha, avisados })
    }

    /// Seguimiento público por código de seguimiento, sin sesión (RN-11). 404 si no existe.
    pub async fn seguimiento_envio(&self, codigo: &str) -> Resultado<SeguimientoEnvio> {
        let codigo = codigo.trim().to_ascii_uppercase();
        if !envio::codigo_seguimiento_valido(&codigo) {
            return Err(no_encontrado());
        }
        let mut conexion = self.pool.acquire().await?;
        let fila = repo::envio_por_codigo(&mut conexion, &codigo)
            .await?
            .ok_or_else(no_encontrado)?;
        let destino = direccion(&mut conexion, fila.direccion_destino_id).await?;
        let pasos = repo::eventos_de_envio(&mut conexion, fila.id)
            .await?
            .into_iter()
            .map(|p| Ok((estado_de(&p.estado_codigo)?, p.momento)))
            .collect::<Resultado<Vec<_>>>()?;
        Ok(SeguimientoEnvio {
            estado: estado_de(&fila.estado_codigo)?,
            codigo_seguimiento: fila.codigo_seguimiento,
            codigo_postal: destino
                .as_ref()
                .map(|d| d.codigo_postal.clone())
                .unwrap_or_default(),
            localidad: destino.map(|d| d.localidad).unwrap_or_default(),
            fecha_estimada: fila.fecha_estimada,
            pasos,
        })
    }
}

/// Registra un envío contratado por un cliente (en el portal o por la API de empresas), con su
/// paquete, su primer evento y su apunte de auditoría. Devuelve su id.
pub(crate) async fn contratar_en(
    tx: &mut MySqlConnection,
    cliente: &terceros_if::ClienteBreve,
    datos: &NuevoEnvioParticular<'_>,
    usuario: u64,
    etiqueta: Etiqueta,
    nota: &str,
) -> Resultado<u64> {
    let destinatario =
        envio::texto_obligatorio("destinatario.nombre", datos.destinatario_nombre, 150)?;
    let telefono = envio::validar_telefono(datos.destinatario_telefono)?;
    let email = envio::validar_email(datos.destinatario_email)?;

    // Recogida: de su libreta, escrita a mano o la preferida.
    let recogida_id = match (datos.direccion_recogida_id, &datos.recogida_nueva) {
        (Some(id), _) => {
            if !terceros_if::direccion_es_del_cliente(&mut *tx, cliente.id, id).await? {
                return Err(ErrorNucleo::validacion(
                    "direccion_recogida_id",
                    "no es una de tus direcciones",
                ));
            }
            id
        }
        (None, Some(nueva)) => {
            terceros_if::crear_direccion(&mut *tx, &nueva.datos(), usuario)
                .await?
                .0
        }
        (None, None) => terceros_if::direccion_de_envio_preferida(&mut *tx, cliente.id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::validacion(
                    "direccion_recogida_id",
                    "indica dónde recogemos el paquete",
                )
            })?,
    };
    let recogida = terceros_if::direccion(&mut *tx, recogida_id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("direccion_recogida_id", "no existe"))?;
    let (destino_id, destino) =
        terceros_if::crear_direccion(&mut *tx, &datos.destino.datos(), usuario).await?;

    let hoy = Utc::now().date_naive();
    let (tipo, tarifa, cotizacion) = calcular(
        &mut *tx,
        &PeticionCotizacion {
            tipo_paquete: datos.tipo_paquete,
            peso_g: datos.peso_g,
            codigo_postal_origen: &recogida.codigo_postal,
            codigo_postal_destino: &destino.codigo_postal,
            pais_destino: Some(&destino.pais),
        },
        hoy,
    )
    .await?;

    let estado = EstadoEnvio::Solicitado;
    let (id, codigo) = repo::crear_envio(
        &mut *tx,
        &DatosEnvio {
            etiqueta: etiqueta.como_texto(),
            cliente_id: Some(cliente.id),
            pedido_id: None,
            remitente_nombre: &cliente.nombre,
            direccion_origen_id: Some(recogida_id),
            destinatario_nombre: &destinatario,
            destinatario_telefono: telefono.as_deref(),
            destinatario_email: email.as_deref(),
            direccion_destino_id: Some(destino_id),
            punto_destino_id: None,
            tarifa_id: Some(tarifa.id),
            precio_cent: Some(tarifa.precio_cent),
            moneda: &tarifa.moneda,
            estado: estado.como_texto(),
            fecha_estimada: Some(cotizacion.fecha_estimada),
        },
        usuario,
    )
    .await?;
    let (_, qr) = repo::crear_paquete(
        &mut *tx,
        id,
        tipo.id,
        cotizacion.peso_g,
        estado.como_texto(),
        usuario,
    )
    .await?;
    repo::apuntar_evento_envio(
        &mut *tx,
        id,
        estado.como_texto(),
        "sistema",
        Some(usuario),
        Some(nota),
    )
    .await?;
    let departamento = interfaz::id_de_departamento(&mut *tx, DEPARTAMENTO_ENVIOS).await?;
    auditoria::registrar(
        &mut *tx,
        &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_ENVIO)
            .con_usuario(usuario)
            .con_entidad_id(id)
            .con_departamento(departamento)
            .con_despues(json!({
                "codigo_seguimiento": codigo,
                "etiqueta": etiqueta.como_texto(),
                "cliente_id": cliente.id,
                "tipo_paquete": tipo.codigo,
                "peso_g": cotizacion.peso_g,
                "codigo_qr": qr,
                "precio_cent": tarifa.precio_cent,
                "moneda": tarifa.moneda,
                "fecha_estimada": cotizacion.fecha_estimada.to_string(),
                "destino": { "codigo_postal": destino.codigo_postal, "localidad": destino.localidad },
            })),
    )
    .await?;
    Ok(id)
}
