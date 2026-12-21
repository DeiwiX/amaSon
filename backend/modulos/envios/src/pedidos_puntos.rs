//! Pedidos con punto de origen y punto de destino (hoja del cliente, 21 dic 2026; ADR-0027).
//!
//! En la hoja, «pedido» es la orden de envío (`envios_orden`) con dos referencias a puntos de
//! entrega: dónde se recoge y adónde va. El pedido comercial no cambia (RN-22).
//!
//! - Alta: Logística da de alta un pedido entre dos puntos (permiso `envios.envios_crear`). Es
//!   una orden de tipo «directo» sin cliente ni pago (`pago_vuelta = no_aplica`), con su envío
//!   y su paquete, que sigue el mismo camino que las demás (preparación, reparto, seguimiento).
//! - Modificación: punto de origen, punto de destino, destinatario, unidades y plazo de
//!   cualquier orden que todavía no ha salido (recibida, en preparación o con la recogida
//!   pendiente) (permiso `envios.envios_modificar`).
//! - Borrado: solo de un pedido dado de alta por Logística que sigue «recibido» sin moverse
//!   (permiso `envios.envios_eliminar`); lo demás se cancela, que conserva el historial
//!   (RNF-08). El borrado deja en la auditoría todos sus datos.

use chrono::{Days, NaiveDate, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::dominio::{
    DestinoValido, EstadoOrden, MAXIMO_UNIDADES, Origen, OrigenCambio, RecogidaValida, TipoOrden,
};
use crate::interfaz::estado_de_texto;
use crate::ordenes::{FichaOrden, ficha, no_encontrada};
use crate::repositorio::{self as repo, DatosOrden, FilaOrden};
use crate::servicio::{DEPARTAMENTO_ENVIOS, ENTIDAD_ORDEN, ServicioEnvios, denegar, permitido};
use crate::{CODIGO, permiso, transiciones};

/// Días de plazo de un pedido entre puntos si no se indica otro.
pub const PLAZO_POR_DEFECTO_DIAS: u64 = 2;

/// Nota del primer paso del historial de un pedido que da de alta Logística.
const NOTA_ALTA: &str = "Pedido entre puntos dado de alta por Logística";

/// Pedido nuevo entre dos puntos de entrega.
#[derive(Debug, Clone, Default)]
pub struct NuevoPedidoEntrePuntos<'a> {
    pub punto_origen_id: Option<u64>,
    pub punto_destino_id: Option<u64>,
    /// Quién lo recibe; por defecto, el comercio del punto de destino.
    pub destinatario: Option<&'a str>,
    /// Por defecto, 1.
    pub unidades: Option<u32>,
    /// Peso total en gramos; sin él, el de las unidades por defecto.
    pub peso_g: Option<u32>,
    /// Por defecto, dentro de [`PLAZO_POR_DEFECTO_DIAS`] días.
    pub plazo_entrega: Option<NaiveDate>,
}

/// Cambios sobre un pedido. Lo que va a `None` no se toca; `punto_origen_id: Some(None)` lo
/// quita.
#[derive(Debug, Clone, Default)]
pub struct CambiosPedido<'a> {
    pub punto_origen_id: Option<Option<u64>>,
    pub punto_destino_id: Option<Option<u64>>,
    pub destinatario: Option<&'a str>,
    pub unidades: Option<u32>,
    pub plazo_entrega: Option<NaiveDate>,
}

impl CambiosPedido<'_> {
    fn vacios(&self) -> bool {
        self.punto_origen_id.is_none()
            && self.punto_destino_id.is_none()
            && self.destinatario.is_none()
            && self.unidades.is_none()
            && self.plazo_entrega.is_none()
    }
}

/// Estados en los que un pedido todavía no ha salido y se le puede cambiar el origen o el
/// destino.
fn sin_salir(estado: EstadoOrden) -> bool {
    matches!(
        estado,
        EstadoOrden::Recibida | EstadoOrden::EnPreparacion | EstadoOrden::RecogidaPendiente
    )
}

/// Punto que existe y admite paquetes (de alta y activo).
async fn punto_valido(
    conexion: &mut MySqlConnection,
    campo: &str,
    id: u64,
) -> Resultado<puntos::interfaz::PuntoDeEntrega> {
    let p = puntos::interfaz::punto_por_id(conexion, id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion(campo, "no existe ese punto de entrega"))?;
    if !p.admite_envios {
        return Err(ErrorNucleo::validacion(
            campo,
            format!("el punto {} no está de alta o está desactivado", p.codigo),
        ));
    }
    Ok(p)
}

fn destino_de_punto(p: &puntos::interfaz::PuntoDeEntrega, destinatario: &str) -> DestinoValido {
    DestinoValido {
        destinatario: destinatario.to_string(),
        linea1: p.direccion.linea1.clone(),
        linea2: p.direccion.linea2.clone(),
        codigo_postal: p.direccion.codigo_postal.clone(),
        localidad: p.direccion.localidad.clone(),
        provincia: p.direccion.provincia.clone(),
        pais: p.direccion.pais.clone(),
    }
}

fn recogida_de_punto(p: &puntos::interfaz::PuntoDeEntrega, unidades: u32) -> RecogidaValida {
    RecogidaValida {
        proveedor_id: None,
        direccion: destino_de_punto(p, &p.nombre_comercio),
        telefono: None,
        unidades,
    }
}

fn destinatario(valor: Option<&str>, por_defecto: &str) -> Resultado<String> {
    let v = valor
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(por_defecto);
    if v.chars().count() > 150 {
        return Err(ErrorNucleo::validacion(
            "destinatario",
            "admite hasta 150 caracteres",
        ));
    }
    Ok(v.to_string())
}

fn unidades(valor: u32) -> Resultado<u32> {
    if valor == 0 || valor > MAXIMO_UNIDADES {
        return Err(ErrorNucleo::validacion(
            "unidades",
            format!("debe estar entre 1 y {MAXIMO_UNIDADES}"),
        ));
    }
    Ok(valor)
}

fn plazo(valor: NaiveDate, hoy: NaiveDate) -> Resultado<NaiveDate> {
    if valor < hoy {
        return Err(ErrorNucleo::validacion(
            "plazo_entrega",
            "no puede ser anterior a hoy",
        ));
    }
    Ok(valor)
}

fn para_auditoria(f: &FilaOrden) -> Value {
    json!({
        "codigo": f.codigo,
        "tipo": f.tipo,
        "estado": f.estado,
        "punto_origen_id": f.punto_origen_id,
        "punto_destino_id": f.punto_destino_id,
        "destinatario": f.destinatario,
        "codigo_postal": f.codigo_postal,
        "localidad": f.localidad,
        "unidades": f.unidades,
        "plazo_entrega": f.plazo_entrega.to_string(),
    })
}

impl ServicioEnvios {
    /// Da de alta un pedido entre dos puntos de entrega (permiso `envios.envios_crear`).
    /// Devuelve su ficha.
    pub async fn crear_pedido_entre_puntos(
        &self,
        actor: &Sujeto,
        datos: &NuevoPedidoEntrePuntos<'_>,
    ) -> Resultado<FichaOrden> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::ENVIOS_CREAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                None,
                json!({ "punto_origen_id": datos.punto_origen_id, "punto_destino_id": datos.punto_destino_id }),
                permiso::ENVIOS_CREAR,
            )
            .await);
        }
        let origen_id = datos
            .punto_origen_id
            .ok_or_else(|| ErrorNucleo::validacion("punto_origen_id", "es obligatorio"))?;
        let destino_id = datos
            .punto_destino_id
            .ok_or_else(|| ErrorNucleo::validacion("punto_destino_id", "es obligatorio"))?;
        if origen_id == destino_id {
            return Err(ErrorNucleo::validacion(
                "punto_destino_id",
                "el punto de destino tiene que ser distinto del de origen",
            ));
        }
        let origen = punto_valido(&mut tx, "punto_origen_id", origen_id).await?;
        let destino_punto = punto_valido(&mut tx, "punto_destino_id", destino_id).await?;
        let unidades = unidades(datos.unidades.unwrap_or(1))?;
        let hoy = Utc::now().date_naive();
        let plazo = match datos.plazo_entrega {
            Some(p) => plazo(p, hoy)?,
            None => hoy + Days::new(PLAZO_POR_DEFECTO_DIAS),
        };
        let destinatario = destinatario(datos.destinatario, &destino_punto.nombre_comercio)?;
        let destino = destino_de_punto(&destino_punto, &destinatario);
        let estado = EstadoOrden::Recibida;
        let (id, codigo) = repo::crear_orden(
            &mut tx,
            &DatosOrden {
                tipo: TipoOrden::Directo.como_texto(),
                orden_origen_id: None,
                motivo: None,
                pago_vuelta: "no_aplica",
                pedido_id: None,
                pedido_codigo: "-",
                cliente_usuario_id: None,
                origen: Origen::Cliente.como_texto(),
                almacen_id: None,
                unidades,
                destino: &destino,
                direccion_destino_id: None,
                punto_destino_id: Some(destino_id),
                plazo_entrega: plazo,
                estado: estado.como_texto(),
            },
            actor.usuario_id,
        )
        .await?;
        repo::sustituir_recogidas(&mut tx, id, &[recogida_de_punto(&origen, unidades)]).await?;
        repo::apuntar_evento(
            &mut tx,
            id,
            estado.como_texto(),
            Some(actor.usuario_id),
            OrigenCambio::Panel.como_texto(),
            Some(NOTA_ALTA),
        )
        .await?;
        transiciones::crear_envio_de_orden(
            &mut tx,
            &transiciones::EnvioDeOrden {
                orden_id: id,
                orden_codigo: &codigo,
                tipo: TipoOrden::Directo,
                pedido_id: None,
                remitente: Some(&origen.nombre_comercio),
                destinatario: &destinatario,
                direccion_destino_id: None,
                punto_destino_id: Some(destino_id),
                plazo_entrega: plazo,
                almacen_id: None,
                peso_g: datos.peso_g,
                tipo_paquete_id: None,
                unidades,
                creado_por: actor.usuario_id,
            },
        )
        .await?;
        // El punto de origen, en la orden y en su envío.
        repo::fijar_puntos_de_orden(
            &mut tx,
            id,
            Some(origen_id),
            Some(destino_id),
            &destino,
            actor.usuario_id,
        )
        .await?;
        let fila = repo::orden_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_ORDEN)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(para_auditoria(&fila)),
        )
        .await?;
        let resultado = ficha(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(resultado)
    }

    /// Cambia el origen, el destino, el destinatario, las unidades o el plazo de un pedido que
    /// todavía no ha salido (permiso `envios.envios_modificar`). Devuelve su ficha.
    pub async fn modificar_pedido(
        &self,
        actor: &Sujeto,
        id: u64,
        cambios: &CambiosPedido<'_>,
    ) -> Resultado<FichaOrden> {
        if cambios.vacios() {
            return Err(ErrorNucleo::validacion(
                "cambios",
                "no hay nada que cambiar",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::ENVIOS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                Some(id),
                Value::Null,
                permiso::ENVIOS_MODIFICAR,
            )
            .await);
        }
        let fila = repo::orden_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let estado = estado_de_texto(&fila.estado)?;
        if !sin_salir(estado) {
            return Err(ErrorNucleo::Conflicto(format!(
                "el pedido {} ya ha salido («{}»): no se cambian su origen, su destino ni sus \
                 datos; cancélalo y da de alta otro",
                fila.codigo,
                estado.nombre()
            )));
        }
        let origen_orden = Origen::desde_texto(&fila.origen)
            .ok_or_else(|| ErrorNucleo::Interno(format!("origen: {}", fila.origen)))?;
        let hoy = Utc::now().date_naive();

        // Punto de origen: solo cuando la mercancía no sale de un almacén propio.
        let punto_origen = match cambios.punto_origen_id {
            None => fila.punto_origen_id,
            Some(None) => None,
            Some(Some(p)) => {
                if origen_orden == Origen::AlmacenPropio {
                    return Err(ErrorNucleo::validacion(
                        "punto_origen_id",
                        "este pedido sale de un almacén propio: no tiene punto de origen",
                    ));
                }
                punto_valido(&mut tx, "punto_origen_id", p).await?;
                Some(p)
            }
        };
        // Punto de destino: se puede cambiar o poner, pero no quitar (la dirección de entrega
        // sería la del punto).
        let punto_destino = match cambios.punto_destino_id {
            None => fila.punto_destino_id,
            Some(None) if fila.punto_destino_id.is_some() => {
                return Err(ErrorNucleo::validacion(
                    "punto_destino_id",
                    "un pedido que va a un punto no se pasa a domicilio: cancélalo y da de alta \
                     otro",
                ));
            }
            Some(None) => None,
            Some(Some(p)) => Some(p),
        };
        if let (Some(o), Some(d)) = (punto_origen, punto_destino)
            && o == d
        {
            return Err(ErrorNucleo::validacion(
                "punto_destino_id",
                "el punto de destino tiene que ser distinto del de origen",
            ));
        }
        let destinatario = match cambios.destinatario {
            Some(d) => destinatario(Some(d), &fila.destinatario)?,
            None => fila.destinatario.clone(),
        };
        let destino = match punto_destino {
            Some(p) if cambios.punto_destino_id.is_some() => {
                let punto = punto_valido(&mut tx, "punto_destino_id", p).await?;
                destino_de_punto(&punto, &destinatario)
            }
            _ => DestinoValido {
                destinatario: destinatario.clone(),
                linea1: fila.linea1.clone(),
                linea2: fila.linea2.clone(),
                codigo_postal: fila.codigo_postal.clone(),
                localidad: fila.localidad.clone(),
                provincia: fila.provincia.clone(),
                pais: fila.pais.clone(),
            },
        };
        let unidades = match cambios.unidades {
            Some(u) => unidades(u)?,
            None => fila.unidades,
        };
        let plazo = match cambios.plazo_entrega {
            Some(p) => plazo(p, hoy)?,
            None => fila.plazo_entrega,
        };
        repo::fijar_puntos_de_orden(
            &mut tx,
            id,
            punto_origen,
            punto_destino,
            &destino,
            actor.usuario_id,
        )
        .await?;
        if unidades != fila.unidades || plazo != fila.plazo_entrega {
            repo::modificar_unidades_y_plazo(&mut tx, id, unidades, plazo, actor.usuario_id)
                .await?;
        }
        // Si la mercancía la entrega el cliente, se recoge en el punto de origen.
        if origen_orden == Origen::Cliente
            && cambios.punto_origen_id.is_some()
            && let Some(p) = punto_origen
        {
            let punto = punto_valido(&mut tx, "punto_origen_id", p).await?;
            repo::sustituir_recogidas(&mut tx, id, &[recogida_de_punto(&punto, unidades)]).await?;
        }
        let despues = repo::orden_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_ORDEN)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(para_auditoria(&fila))
                .con_despues(para_auditoria(&despues)),
        )
        .await?;
        let resultado = ficha(&mut tx, despues).await?;
        tx.commit().await?;
        Ok(resultado)
    }

    /// Borra un pedido entre puntos que dio de alta Logística y sigue «recibido» sin moverse
    /// (permiso `envios.envios_eliminar`). Cualquier otro se cancela (RNF-08).
    pub async fn eliminar_pedido(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::ENVIOS_ELIMINAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                Some(id),
                Value::Null,
                permiso::ENVIOS_ELIMINAR,
            )
            .await);
        }
        let fila = repo::orden_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let de_logistica = fila.tipo == TipoOrden::Directo.como_texto()
            && fila.cliente_usuario_id.is_none()
            && fila.pago_vuelta == "no_aplica";
        if !de_logistica {
            return Err(ErrorNucleo::Conflicto(format!(
                "el pedido {} viene de una compra o de un cliente: no se borra, se cancela \
                 (cambia su estado a «cancelada») para conservar su historial",
                fila.codigo
            )));
        }
        if fila.estado != EstadoOrden::Recibida.como_texto()
            || repo::cuantos_eventos(&mut tx, id).await? > 1
        {
            return Err(ErrorNucleo::Conflicto(format!(
                "el pedido {} ya ha empezado a moverse: no se borra, se cancela",
                fila.codigo
            )));
        }
        if !repo::eliminar_orden_sin_mover(&mut tx, id).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "el pedido {} ya está en una ruta o en un punto: no se borra, se cancela",
                fila.codigo
            )));
        }
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD_ORDEN)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(para_auditoria(&fila)),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_cambia_lo_que_no_ha_salido() {
        assert!(sin_salir(EstadoOrden::Recibida));
        assert!(sin_salir(EstadoOrden::EnPreparacion));
        assert!(!sin_salir(EstadoOrden::EnReparto));
        assert!(!sin_salir(EstadoOrden::Entregada));
    }

    #[test]
    fn unidades_y_plazo() {
        assert!(unidades(0).is_err());
        assert!(unidades(3).is_ok());
        let hoy = NaiveDate::from_ymd_opt(2026, 12, 21).expect("fecha");
        assert!(plazo(NaiveDate::from_ymd_opt(2026, 12, 20).expect("fecha"), hoy).is_err());
        assert!(plazo(hoy, hoy).is_ok());
    }
}
