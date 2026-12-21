//! Avisos que llegan de Logística (RF-144, RL2 §4, §7.4) **[PROVISIONAL · PI-122]**.
//!
//! Logística no avisa al comprador: manda al Marketplace un aviso por cada orden admitida y cada
//! cambio de estado (`envios::avisos`), por HTTP y firmado con una clave compartida (la firma la
//! comprueba la capa HTTP). Aquí se decide qué hacer con él:
//!
//! - Se apunta en `marketplace_aviso_logistica`; si ya estaba, no se repite nada (Logística
//!   reintenta los avisos que no ve confirmados).
//! - `orden.estado_cambiado`: si el comprador tiene cuenta activa, recibe un aviso en la aplicación
//!   (RF-88, HU-20). Sin cuenta, consulta el seguimiento con su número de pedido (PI-71).
//! - `orden.admitida` y los tipos que todavía no conoce: solo se apuntan, para que Logística pueda
//!   añadir avisos nuevos sin romper el Marketplace.

use ident::interfaz;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;

use crate::repositorio as repo;
use crate::servicio::ServicioMarketplace;

/// Versión del esquema de avisos que entiende el Marketplace.
pub const VERSION: u64 = 1;

/// Evento de los avisos al comprador cuando cambia el estado de su envío.
pub const EVENTO_ESTADO_ENVIO: &str = "envios.estado_cambiado";

/// Entidad de los avisos al comprador: su pedido.
pub(crate) const ENTIDAD_PEDIDO: &str = "pedidos_pedido";

/// Aviso de Logística ya leído.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvisoLogistica {
    pub id: u64,
    pub tipo: String,
    /// `true` si la orden es una devolución (campo `tipo_orden`; sin él, es una entrega).
    pub es_devolucion: bool,
    pub orden_codigo: String,
    pub pedido_id: u64,
    pub pedido_codigo: String,
    pub cliente_usuario_id: Option<u64>,
    pub estado: String,
    pub estado_nombre: String,
}

fn texto<'a>(v: &'a Value, campo: &str) -> Resultado<&'a str> {
    v.get(campo)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty() && t.chars().count() <= 60)
        .ok_or_else(|| ErrorNucleo::validacion(campo, "falta o no es válido"))
}

fn numero(v: &Value, campo: &str) -> Resultado<u64> {
    texto(v, campo)?
        .parse()
        .map_err(|_| ErrorNucleo::validacion(campo, "debe ser un número como texto"))
}

impl AvisoLogistica {
    /// Lee el cuerpo JSON de un aviso (esquema en `envios::avisos`). 422 si no lo entiende.
    pub fn desde_json(cuerpo: &str) -> Resultado<Self> {
        let v: Value = serde_json::from_str(cuerpo)
            .map_err(|_| ErrorNucleo::validacion("aviso", "no es JSON válido"))?;
        if v.get("version").and_then(Value::as_u64) != Some(VERSION) {
            return Err(ErrorNucleo::validacion(
                "version",
                format!("solo se entiende la versión {VERSION}"),
            ));
        }
        let datos = v
            .get("datos")
            .filter(|d| d.is_object())
            .ok_or_else(|| ErrorNucleo::validacion("datos", "falta"))?;
        let cliente_usuario_id = match datos.get("cliente_usuario_id") {
            None | Some(Value::Null) => None,
            Some(_) => Some(numero(datos, "cliente_usuario_id")?),
        };
        Ok(Self {
            id: numero(&v, "id")?,
            tipo: texto(&v, "tipo")?.to_string(),
            es_devolucion: datos.get("tipo_orden").and_then(Value::as_str) == Some("devolucion"),
            orden_codigo: texto(datos, "orden_codigo")?.to_string(),
            pedido_id: numero(datos, "pedido_id")?,
            pedido_codigo: texto(datos, "pedido_codigo")?.to_string(),
            cliente_usuario_id,
            estado: texto(datos, "estado")?.to_string(),
            estado_nombre: texto(datos, "estado_nombre")?.to_string(),
        })
    }
}

/// ¿Este cambio de estado se cuenta también por correo al comprador? Solo los momentos clave,
/// como en cualquier tienda en línea (decisión del Product Owner del 17 dic 2026, que amplía
/// RF-135): el resto de cambios llegan solo a la campana de la aplicación.
pub fn momento_clave(es_devolucion: bool, estado: &str) -> bool {
    if es_devolucion {
        // Devolución registrada, terminada, o con algún problema.
        matches!(estado, "recibida" | "devuelta" | "incidencia" | "cancelada")
    } else {
        // Sale del almacén, sale a reparto, espera en el punto, entregado, o con algún problema.
        matches!(
            estado,
            "en_transito" | "en_reparto" | "en_punto" | "entregada" | "incidencia" | "cancelada"
        )
    }
}

/// Resultado de atender un aviso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvisoAtendido {
    /// `false` si ya se había atendido antes (reintento de Logística).
    pub nuevo: bool,
    /// Usuarios avisados: quien llama los anuncia en el bus de eventos después de confirmar
    /// (`notif::interfaz::anunciar`, RNF-12).
    pub avisados: Vec<u64>,
}

impl ServicioMarketplace {
    /// Atiende un aviso de Logística ya autenticado por su firma (sin sesión de usuario).
    ///
    /// Cuando una entrega pasa a `entregada`, la factura del pedido se archiva en PDF en la
    /// carpeta de facturas (`almacen` es el de la gestión documental) y va adjunta al correo
    /// que avisa al comprador (decisión de Pablo del 21 dic 2026, amplía PI-65).
    pub async fn recibir_aviso_logistica(
        &self,
        aviso: &AvisoLogistica,
        almacen: &facturacion::interfaz::Almacen,
    ) -> Resultado<AvisoAtendido> {
        let mut tx = self.pool.begin().await?;
        if !repo::apuntar_aviso_logistica(&mut tx, aviso).await? {
            return Ok(AvisoAtendido {
                nuevo: false,
                avisados: Vec::new(),
            });
        }
        // El pedido comercial sigue a su envío de entrega (PI-12, ADR-0023).
        if aviso.tipo == "orden.estado_cambiado" && !aviso.es_devolucion {
            pedidos::interfaz::seguir_envio(
                &mut tx,
                aviso.pedido_id,
                &aviso.estado,
                &aviso.orden_codigo,
            )
            .await?;
        }
        let factura = if aviso.tipo == "orden.estado_cambiado"
            && !aviso.es_devolucion
            && aviso.estado == "entregada"
        {
            facturacion::interfaz::archivar_factura_de_pedido(&mut tx, almacen, aviso.pedido_id)
                .await?
        } else {
            None
        };
        let mut avisados = Vec::new();
        if aviso.tipo == "orden.estado_cambiado"
            && let Some(cliente) = aviso.cliente_usuario_id
            && interfaz::usuario_activo(&mut tx, cliente).await?
        {
            let (titulo, cuerpo) = if aviso.es_devolucion {
                (
                    format!(
                        "Devolución del pedido {}: {}",
                        aviso.pedido_codigo,
                        aviso.estado_nombre.to_lowercase()
                    ),
                    format!(
                        "La devolución {} ha pasado a «{}».",
                        aviso.orden_codigo, aviso.estado_nombre
                    ),
                )
            } else {
                (
                    format!(
                        "Tu pedido {}: {}",
                        aviso.pedido_codigo,
                        aviso.estado_nombre.to_lowercase()
                    ),
                    format!(
                        "La orden de envío {} ha pasado a «{}».",
                        aviso.orden_codigo, aviso.estado_nombre
                    ),
                )
            };
            let cuerpo = if factura.is_some() {
                format!("{cuerpo}\n\nTe adjuntamos la factura de tu pedido en PDF.")
            } else {
                cuerpo
            };
            let mut nuevo = notif::interfaz::NuevoAviso::new(EVENTO_ESTADO_ENVIO, &titulo)
                .con_cuerpo(&cuerpo)
                .sobre(ENTIDAD_PEDIDO, aviso.pedido_id);
            if momento_clave(aviso.es_devolucion, &aviso.estado) {
                nuevo = nuevo.tambien_por_correo();
            }
            if let Some(f) = &factura {
                nuevo = nuevo.con_adjunto(&f.nombre_pdf, "application/pdf", &f.pdf);
            }
            notif::interfaz::avisar(&mut tx, &notif::interfaz::Destino::Usuario(cliente), &nuevo)
                .await?;
            avisados.push(cliente);
        }
        tx.commit().await?;
        Ok(AvisoAtendido {
            nuevo: true,
            avisados,
        })
    }
}

impl ServicioMarketplace {
    /// Pone al día el estado de los pedidos del Marketplace que siguen abiertos con el de su
    /// orden de envío de entrega (PI-12). El servidor lo llama al arrancar: arregla los pedidos
    /// anteriores a este cambio y los avisos que se perdieron. Devuelve cuántos ha cambiado.
    pub async fn poner_al_dia_estados_de_pedidos(&self) -> Resultado<usize> {
        let mut tx = self.pool.begin().await?;
        let abiertos =
            pedidos::interfaz::pedidos_abiertos(&mut tx, pedidos::dominio::Canal::Marketplace)
                .await?;
        let mut cambiados = 0;
        for trozo in abiertos.chunks(500) {
            for orden in envios::interfaz::estados_por_pedidos(&mut tx, trozo).await? {
                let Some(pedido_id) = orden.pedido_id else {
                    continue;
                };
                if orden.tipo != envios::interfaz::TipoOrden::Entrega {
                    continue;
                }
                if pedidos::interfaz::seguir_envio(
                    &mut tx,
                    pedido_id,
                    orden.estado.como_texto(),
                    &orden.codigo,
                )
                .await?
                {
                    cambiados += 1;
                }
            }
        }
        tx.commit().await?;
        Ok(cambiados)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AVISO: &str = r#"{"id":"42","tipo":"orden.estado_cambiado","version":1,
        "momento":"2026-12-16T10:00:00.000Z",
        "datos":{"orden_codigo":"ENV-2026-000001","pedido_id":"7","pedido_codigo":"PED-2026-000007",
                 "cliente_usuario_id":"15","recorrido":"desde_almacen","estado":"en_reparto",
                 "estado_nombre":"En reparto","anterior":"en_transito","plazo_entrega":"2026-12-18"}}"#;

    #[test]
    fn lee_el_aviso_de_logistica() {
        let a = AvisoLogistica::desde_json(AVISO).expect("válido");
        assert_eq!(a.id, 42);
        assert_eq!(a.cliente_usuario_id, Some(15));
        assert_eq!(a.estado, "en_reparto");
        assert!(!a.es_devolucion);
        let devolucion = AVISO.replace(
            "\"recorrido\":\"desde_almacen\"",
            "\"tipo_orden\":\"devolucion\",\"recorrido\":\"devolucion\"",
        );
        assert!(
            AvisoLogistica::desde_json(&devolucion)
                .expect("válido")
                .es_devolucion
        );
    }

    #[test]
    fn solo_los_momentos_clave_van_por_correo() {
        for estado in [
            "en_transito",
            "en_reparto",
            "en_punto",
            "entregada",
            "incidencia",
            "cancelada",
        ] {
            assert!(momento_clave(false, estado), "{estado}");
        }
        for estado in [
            "recibida",
            "en_preparacion",
            "recogida_pendiente",
            "recogida",
        ] {
            assert!(!momento_clave(false, estado), "{estado}");
        }
        assert!(momento_clave(true, "recibida"));
        assert!(momento_clave(true, "devuelta"));
        assert!(!momento_clave(true, "en_transito"));
        assert!(!momento_clave(true, "en_centro"));
    }

    #[test]
    fn rechaza_lo_que_no_entiende() {
        assert!(AvisoLogistica::desde_json("{").is_err());
        let otra_version = AVISO.replace("\"version\":1", "\"version\":2");
        assert!(AvisoLogistica::desde_json(&otra_version).is_err());
        let sin_cliente = AVISO.replace("\"cliente_usuario_id\":\"15\",", "");
        assert_eq!(
            AvisoLogistica::desde_json(&sin_cliente)
                .expect("válido")
                .cliente_usuario_id,
            None
        );
    }
}
