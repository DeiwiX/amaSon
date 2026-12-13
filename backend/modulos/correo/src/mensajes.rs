//! El buzón de cada trabajador: enviar, leer y ordenar su correo (RF-95, RF-96, RF-100).
//!
//! - Todos los trabajadores escriben a otros trabajadores y a colaboradores validados: empresas
//!   cliente, proveedores y puntos de recogida de alta, y sus contactos (RN-19, PI-114).
//! - A un contacto del círculo de confianza que no es colaborador solo escribe quien tiene el
//!   permiso `correo.externo_usar` (RN-20).
//! - A cualquier otra dirección no se puede escribir.
//!
//! El correo es simulado (PI-86): entre trabajadores, el envío deja una copia en «enviados» del
//! remitente y otra en «entrada» de cada destinatario; lo dirigido a un externo queda solo en
//! «enviados». Nada se borra: la papelera conserva el correo (RNF-08).

use chrono::{DateTime, Utc};
use ident::interfaz::{self, Trabajador};
use ident::permisos::Sujeto;
use nucleo::{ErrorNucleo, Resultado};
use terceros::servicio::ServicioTerceros;
use terceros::solicitudes::CorreoDeNoRegistrado;

use crate::dominio::{self, Carpeta, MAXIMO_DESTINATARIOS};
use crate::permiso;
use crate::repositorio::{
    self as repo, DatosMensaje, FilaMensaje, FilaParticipante, FiltroMensajes,
};
use crate::servicio::{
    Pagina, ServicioCorreo, activo, asegurar_buzon, denegar_envio, puede_usar_su_buzon, sin_buzon,
    trabajador_actual, validar_paginacion,
};

const SALIENTE: &str = "saliente";
const ENTRANTE: &str = "entrante";
const CLASE_CONFIANZA: &str = "confianza";
/// Resultados que devuelve como mucho la búsqueda de destinatarios.
const MAXIMO_SUGERENCIAS: u32 = 20;

/// El buzón del trabajador.
#[derive(Debug, Clone)]
pub struct Buzon {
    /// Su dirección de correo corporativo.
    pub direccion: String,
    pub nombre: String,
    /// Correos sin leer en la bandeja de entrada.
    pub no_leidos: u64,
}

/// Remitente o destinatario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Persona {
    pub correo: String,
    pub nombre: Option<String>,
}

/// Correo que se quiere enviar.
#[derive(Debug, Clone)]
pub struct NuevoCorreo<'a> {
    pub para: &'a [String],
    pub cc: &'a [String],
    pub asunto: &'a str,
    pub cuerpo: &'a str,
    /// Correo del propio buzón al que se responde: el nuevo entra en su conversación.
    pub responde_a: Option<u64>,
}

/// Correo que llega de fuera de amaSón (formulario público «Escribir a amaSón», PI-86).
#[derive(Debug, Clone)]
pub struct CorreoExterno<'a> {
    /// Nombre o razón social de quien escribe.
    pub nombre: &'a str,
    pub email: &'a str,
    pub telefono: Option<&'a str>,
    /// Dirección del trabajador al que escribe.
    pub para: &'a str,
    pub asunto: &'a str,
    pub cuerpo: &'a str,
}

/// Qué se ha hecho con un correo que llega de fuera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recepcion {
    /// El remitente es un colaborador validado: el correo está en el buzón del trabajador.
    Entregado,
    /// El remitente no está registrado: el correo ha entrado en la cola de solicitudes.
    Solicitud,
    /// El remitente es un colaborador, pero la dirección de destino no es de ningún trabajador.
    SinDestinatario,
}

/// Filtros y página de una carpeta.
#[derive(Debug, Clone)]
pub struct FiltroCarpeta<'a> {
    pub carpeta: Carpeta,
    pub solo_no_leidos: bool,
    /// Texto contenido en el asunto, el texto o los participantes.
    pub buscar: Option<&'a str>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::servicio::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroCarpeta<'_> {
    fn default() -> Self {
        Self {
            carpeta: Carpeta::Entrada,
            solo_no_leidos: false,
            buscar: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Un correo del buzón.
#[derive(Debug, Clone)]
pub struct Mensaje {
    pub id: u64,
    /// Identificador de la conversación.
    pub hilo: String,
    /// Lo envió el titular del buzón.
    pub saliente: bool,
    pub de: Option<Persona>,
    pub para: Vec<Persona>,
    pub cc: Vec<Persona>,
    pub asunto: String,
    /// Comienzo del texto, en una línea.
    pub extracto: String,
    /// Texto completo; en los listados no viene.
    pub cuerpo: Option<String>,
    pub momento: DateTime<Utc>,
    /// `entrada`, `enviados` o `papelera`.
    pub carpeta: String,
    pub leido: bool,
    pub destacado: bool,
}

fn montar(
    filas: Vec<FilaMensaje>,
    participantes: Vec<FilaParticipante>,
    entero: bool,
) -> Vec<Mensaje> {
    filas
        .into_iter()
        .map(|f| {
            let de_tipo = |tipo: &str| -> Vec<Persona> {
                participantes
                    .iter()
                    .filter(|p| p.mensaje_id == f.id && p.tipo == tipo)
                    .map(|p| Persona {
                        correo: p.email.clone(),
                        nombre: p.nombre.clone(),
                    })
                    .collect()
            };
            Mensaje {
                id: f.id,
                hilo: f.hilo_id.unwrap_or(f.message_id),
                saliente: f.sentido == SALIENTE,
                de: de_tipo("de").into_iter().next(),
                para: de_tipo("para"),
                cc: de_tipo("cc"),
                asunto: f.asunto,
                extracto: dominio::extracto(&f.cuerpo),
                cuerpo: entero.then_some(f.cuerpo),
                momento: f.momento,
                carpeta: f.carpeta,
                leido: f.leido,
                destacado: f.destacado,
            }
        })
        .collect()
}

/// Identificador único del correo, con la forma estándar `<aleatorio@amason>`.
fn nuevo_message_id() -> Resultado<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|e| ErrorNucleo::Interno(format!("sin generador de números aleatorios: {e}")))?;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("<{hex}@amason>"))
}

/// Une «para» y «cc», normaliza las direcciones y quita las repetidas («para» gana).
fn destinatarios(para: &[String], cc: &[String]) -> Resultado<Vec<(&'static str, String)>> {
    let mut lista: Vec<(&'static str, String)> = Vec::new();
    for (papel, direcciones) in [("para", para), ("cc", cc)] {
        for texto in direcciones {
            let d = dominio::direccion(papel, texto)?;
            if !lista.iter().any(|(_, otra)| *otra == d) {
                lista.push((papel, d));
            }
        }
    }
    if !lista.iter().any(|(papel, _)| *papel == "para") {
        return Err(ErrorNucleo::validacion(
            "para",
            "indica al menos un destinatario",
        ));
    }
    if lista.len() > MAXIMO_DESTINATARIOS {
        return Err(ErrorNucleo::validacion(
            "para",
            format!("un correo admite hasta {MAXIMO_DESTINATARIOS} destinatarios"),
        ));
    }
    Ok(lista)
}

impl ServicioCorreo {
    /// Devuelve el buzón del trabajador, y lo crea si es la primera vez que lo abre
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn mi_buzon(&self, actor: &Sujeto) -> Resultado<Buzon> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !puede_usar_su_buzon(&matriz, actor) {
            return Err(sin_buzon());
        }
        let yo = trabajador_actual(&mut tx, actor).await?;
        let buzon = asegurar_buzon(&mut tx, &yo, actor.usuario_id).await?;
        let no_leidos = repo::contar_no_leidos(&mut tx, buzon.id).await?;
        tx.commit().await?;
        Ok(Buzon {
            direccion: buzon.direccion,
            nombre: yo.nombre,
            no_leidos,
        })
    }

    /// Trabajadores a los que se puede escribir, por nombre o correo
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn buscar_destinatarios(
        &self,
        actor: &Sujeto,
        buscar: Option<&str>,
    ) -> Resultado<Vec<Persona>> {
        let buscar = buscar.map(str::trim).filter(|t| !t.is_empty());
        if buscar.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "buscar",
                "admite hasta 100 caracteres",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !puede_usar_su_buzon(&matriz, actor) {
            return Err(sin_buzon());
        }
        Ok(
            interfaz::buscar_trabajadores(&mut conexion, buscar, MAXIMO_SUGERENCIAS)
                .await?
                .into_iter()
                .filter(|t| t.id != actor.usuario_id)
                .map(|t| Persona {
                    correo: t.correo.to_lowercase(),
                    nombre: Some(t.nombre),
                })
                .collect(),
        )
    }

    /// Envía un correo desde el buzón del trabajador (permiso `correo.mi_buzon_usar`).
    ///
    /// Devuelve el identificador de la copia que queda en «enviados». Si algún destinatario no
    /// se admite, no se envía a nadie.
    pub async fn enviar(&self, actor: &Sujeto, correo: &NuevoCorreo<'_>) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !puede_usar_su_buzon(&matriz, actor) {
            return Err(denegar_envio(tx, actor, permiso::MI_BUZON_USAR).await);
        }
        let yo = trabajador_actual(&mut tx, actor).await?;
        let asunto = dominio::asunto(correo.asunto)?;
        let cuerpo = dominio::cuerpo(correo.cuerpo)?;
        let lista = destinatarios(correo.para, correo.cc)?;
        let mi_buzon = asegurar_buzon(&mut tx, &yo, actor.usuario_id).await?;
        if !activo(&mi_buzon) {
            return Err(ErrorNucleo::Conflicto(
                "tu buzón no está activo; habla con administración".into(),
            ));
        }

        // A quién va: trabajadores (se les entrega) o externos admitidos (queda en «enviados»).
        let mut entregas: Vec<(&'static str, String, Option<Trabajador>)> = Vec::new();
        for (papel, direccion) in lista {
            if direccion == mi_buzon.direccion {
                return Err(ErrorNucleo::validacion(
                    papel,
                    "no puedes enviarte un correo a ti mismo",
                ));
            }
            if let Some(t) = interfaz::trabajador_por_correo(&mut tx, &direccion).await? {
                entregas.push((papel, direccion, Some(t)));
                continue;
            }
            let clases = repo::clases_de_externo(&mut tx, &direccion).await?;
            if clases.is_empty() {
                return Err(ErrorNucleo::validacion(
                    papel,
                    format!("{direccion} no es un trabajador de amaSón ni un colaborador validado"),
                ));
            }
            let solo_confianza = clases.iter().all(|c| c == CLASE_CONFIANZA);
            if solo_confianza && !matriz.puede(actor, permiso::EXTERNO_USAR, None) {
                return Err(denegar_envio(tx, actor, permiso::EXTERNO_USAR).await);
            }
            entregas.push((papel, direccion, None));
        }

        let message_id = nuevo_message_id()?;
        let hilo = match correo.responde_a {
            None => message_id.clone(),
            Some(id) => {
                let original = repo::mensaje_de_buzon(&mut tx, mi_buzon.id, id, false)
                    .await?
                    .ok_or_else(|| {
                        ErrorNucleo::validacion("responde_a", "ese correo no está en tu buzón")
                    })?;
                original.hilo_id.unwrap_or(original.message_id)
            }
        };
        let momento = Utc::now();
        let mut participantes: Vec<(&str, &str, Option<&str>)> =
            vec![("de", &mi_buzon.direccion, Some(&yo.nombre))];
        for (papel, direccion, trabajador) in &entregas {
            participantes.push((
                papel,
                direccion,
                trabajador.as_ref().map(|t| t.nombre.as_str()),
            ));
        }

        let enviado = repo::crear_mensaje(
            &mut tx,
            &DatosMensaje {
                buzon_id: mi_buzon.id,
                sentido: SALIENTE,
                message_id: &message_id,
                hilo_id: &hilo,
                asunto: &asunto,
                cuerpo: &cuerpo,
                momento,
                carpeta: Carpeta::Enviados.como_texto(),
                leido: true,
                creado_por: Some(actor.usuario_id),
            },
        )
        .await?;
        repo::crear_participantes(&mut tx, enviado, &participantes).await?;

        for (_, direccion, trabajador) in &entregas {
            let Some(t) = trabajador else { continue };
            let buzon = asegurar_buzon(&mut tx, t, actor.usuario_id).await?;
            if !activo(&buzon) {
                return Err(ErrorNucleo::Conflicto(format!(
                    "el buzón de {direccion} no está activo"
                )));
            }
            let copia = repo::crear_mensaje(
                &mut tx,
                &DatosMensaje {
                    buzon_id: buzon.id,
                    sentido: ENTRANTE,
                    message_id: &message_id,
                    hilo_id: &hilo,
                    asunto: &asunto,
                    cuerpo: &cuerpo,
                    momento,
                    carpeta: Carpeta::Entrada.como_texto(),
                    leido: false,
                    creado_por: Some(actor.usuario_id),
                },
            )
            .await?;
            repo::crear_participantes(&mut tx, copia, &participantes).await?;
        }
        tx.commit().await?;
        Ok(enviado)
    }

    /// Recibe un correo de fuera de amaSón (RF-96, RF-98). No exige sesión.
    ///
    /// Si quien escribe es un colaborador validado o un contacto de confianza, el correo se
    /// entrega al trabajador al que va dirigido. Si no está registrado, no se entrega: entra en
    /// la cola de solicitudes de colaboración, que revisan los rangos superiores (RN-20).
    pub async fn recibir_externo(&self, correo: &CorreoExterno<'_>) -> Resultado<Recepcion> {
        let nombre = correo.nombre.trim();
        if nombre.is_empty() || nombre.chars().count() > 150 {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica tu nombre, con 150 caracteres como mucho",
            ));
        }
        let remitente = dominio::direccion("email", correo.email)?;
        let para = dominio::direccion("para", correo.para)?;
        let asunto = dominio::asunto(correo.asunto)?;
        let cuerpo = dominio::cuerpo(correo.cuerpo)?;

        let mut tx = self.pool.begin().await?;
        if interfaz::trabajador_por_correo(&mut tx, &remitente)
            .await?
            .is_some()
        {
            return Err(ErrorNucleo::validacion(
                "email",
                "esa dirección es de un trabajador de amaSón",
            ));
        }
        let destinatario = interfaz::trabajador_por_correo(&mut tx, &para).await?;
        if repo::clases_de_externo(&mut tx, &remitente)
            .await?
            .is_empty()
        {
            drop(tx);
            ServicioTerceros::new(self.pool.clone())
                .recibir_correo_de_no_registrado(&CorreoDeNoRegistrado {
                    nombre,
                    email: &remitente,
                    telefono: correo.telefono,
                    destinatario_usuario_id: destinatario.as_ref().map(|t| t.id),
                    destinatario_email: &para,
                    asunto: &asunto,
                    texto: &cuerpo,
                })
                .await?;
            return Ok(Recepcion::Solicitud);
        }
        let Some(trabajador) = destinatario else {
            return Ok(Recepcion::SinDestinatario);
        };
        let buzon = asegurar_buzon(&mut tx, &trabajador, trabajador.id).await?;
        if !activo(&buzon) {
            return Ok(Recepcion::SinDestinatario);
        }
        let message_id = nuevo_message_id()?;
        let copia = repo::crear_mensaje(
            &mut tx,
            &DatosMensaje {
                buzon_id: buzon.id,
                sentido: ENTRANTE,
                message_id: &message_id,
                hilo_id: &message_id,
                asunto: &asunto,
                cuerpo: &cuerpo,
                momento: Utc::now(),
                carpeta: Carpeta::Entrada.como_texto(),
                leido: false,
                creado_por: None,
            },
        )
        .await?;
        repo::crear_participantes(
            &mut tx,
            copia,
            &[
                ("de", &remitente, Some(nombre)),
                ("para", &buzon.direccion, Some(&trabajador.nombre)),
            ],
        )
        .await?;
        tx.commit().await?;
        Ok(Recepcion::Entregado)
    }

    /// Lista una carpeta del buzón, del correo más reciente al más antiguo
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn listar_carpeta(
        &self,
        actor: &Sujeto,
        filtro: &FiltroCarpeta<'_>,
    ) -> Resultado<Pagina<Mensaje>> {
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = filtro.buscar.map(str::trim).filter(|t| !t.is_empty());
        if buscar.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "buscar",
                "admite hasta 100 caracteres",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let Some(buzon_id) = self.buzon_existente(&mut conexion, actor).await? else {
            return Ok(Pagina {
                datos: Vec::new(),
                pagina: filtro.pagina,
                tam: filtro.tam,
                total: 0,
            });
        };
        let (filas, total) = repo::listar_mensajes(
            &mut conexion,
            &FiltroMensajes {
                buzon_id,
                carpeta: filtro.carpeta.como_texto(),
                solo_no_leidos: filtro.solo_no_leidos,
                buscar,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let ids: Vec<u64> = filas.iter().map(|f| f.id).collect();
        let participantes = repo::participantes(&mut conexion, &ids).await?;
        Ok(Pagina {
            datos: montar(filas, participantes, false),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Devuelve un correo del buzón, con su texto completo (permiso `correo.mi_buzon_usar`).
    ///
    /// Leerlo no lo marca como leído: eso se hace con [`Self::marcar`].
    pub async fn leer(&self, actor: &Sujeto, mensaje_id: u64) -> Resultado<Mensaje> {
        let mut conexion = self.pool.acquire().await?;
        let fila = match self.buzon_existente(&mut conexion, actor).await? {
            Some(buzon_id) => {
                repo::mensaje_de_buzon(&mut conexion, buzon_id, mensaje_id, false).await?
            }
            None => None,
        }
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        let participantes = repo::participantes(&mut conexion, &[fila.id]).await?;
        montar(vec![fila], participantes, true)
            .pop()
            .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))
    }

    /// Devuelve la conversación de un correo: todos los del buzón que comparten hilo, del más
    /// antiguo al más reciente y sin los de la papelera (permiso `correo.mi_buzon_usar`).
    pub async fn hilo(&self, actor: &Sujeto, mensaje_id: u64) -> Resultado<Vec<Mensaje>> {
        let mut conexion = self.pool.acquire().await?;
        let buzon_id = self
            .buzon_existente(&mut conexion, actor)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        let fila = repo::mensaje_de_buzon(&mut conexion, buzon_id, mensaje_id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        let clave = fila.hilo_id.unwrap_or(fila.message_id);
        let filas = repo::mensajes_de_hilo(&mut conexion, buzon_id, &clave).await?;
        let ids: Vec<u64> = filas.iter().map(|f| f.id).collect();
        let participantes = repo::participantes(&mut conexion, &ids).await?;
        Ok(montar(filas, participantes, true))
    }

    /// Marca un correo como leído o no leído, o como destacado o no
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn marcar(
        &self,
        actor: &Sujeto,
        mensaje_id: u64,
        leido: Option<bool>,
        destacado: Option<bool>,
    ) -> Resultado<()> {
        if leido.is_none() && destacado.is_none() {
            return Err(ErrorNucleo::validacion(
                "leido",
                "indica al menos un dato que cambiar",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let fila = match self.buzon_existente(&mut tx, actor).await? {
            Some(buzon_id) => repo::mensaje_de_buzon(&mut tx, buzon_id, mensaje_id, true).await?,
            None => None,
        }
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        repo::marcar_mensaje(&mut tx, fila.id, leido, destacado, actor.usuario_id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Envía un correo a la papelera (permiso `correo.mi_buzon_usar`). No lo borra (RNF-08).
    pub async fn enviar_a_papelera(&self, actor: &Sujeto, mensaje_id: u64) -> Resultado<()> {
        self.mover(actor, mensaje_id, true).await
    }

    /// Saca un correo de la papelera y lo devuelve a su carpeta
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn restaurar(&self, actor: &Sujeto, mensaje_id: u64) -> Resultado<()> {
        self.mover(actor, mensaje_id, false).await
    }

    async fn mover(&self, actor: &Sujeto, mensaje_id: u64, a_papelera: bool) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let fila = match self.buzon_existente(&mut tx, actor).await? {
            Some(buzon_id) => repo::mensaje_de_buzon(&mut tx, buzon_id, mensaje_id, true).await?,
            None => None,
        }
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        let en_papelera = fila.carpeta == Carpeta::Papelera.como_texto();
        if a_papelera == en_papelera {
            return Err(ErrorNucleo::Conflicto(if a_papelera {
                "el correo ya está en la papelera".into()
            } else {
                "el correo no está en la papelera".into()
            }));
        }
        let destino = if a_papelera {
            Carpeta::Papelera
        } else if fila.sentido == SALIENTE {
            Carpeta::Enviados
        } else {
            Carpeta::Entrada
        };
        repo::mover_mensaje(&mut tx, fila.id, destino.como_texto(), actor.usuario_id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Comprueba el permiso y devuelve el buzón del actor, si ya lo tiene.
    async fn buzon_existente(
        &self,
        conexion: &mut sqlx::MySqlConnection,
        actor: &Sujeto,
    ) -> Resultado<Option<u64>> {
        let matriz = interfaz::matriz_vigente(conexion).await?;
        if !puede_usar_su_buzon(&matriz, actor) {
            return Err(sin_buzon());
        }
        Ok(repo::buzon_de_usuario(conexion, actor.usuario_id)
            .await?
            .map(|b| b.id))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn destinatarios_sin_repetir() {
        let para = vec![
            " Ana@Amason.example ".to_string(),
            "luis@amason.example".into(),
        ];
        let cc = vec![
            "ana@amason.example".to_string(),
            "eva@amason.example".into(),
        ];
        let lista = destinatarios(&para, &cc).expect("válidos");
        assert_eq!(
            lista,
            vec![
                ("para", "ana@amason.example".to_string()),
                ("para", "luis@amason.example".to_string()),
                ("cc", "eva@amason.example".to_string()),
            ]
        );
        assert!(destinatarios(&[], &cc).is_err());
        assert!(destinatarios(&["sin-arroba".to_string()], &[]).is_err());
    }

    #[test]
    fn identificadores_de_correo_distintos() {
        let a = nuevo_message_id().expect("generador");
        let b = nuevo_message_id().expect("generador");
        assert_ne!(a, b);
        assert!(a.starts_with('<') && a.ends_with("@amason>"));
    }
}
