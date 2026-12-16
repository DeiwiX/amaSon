//! Aviso a Logística de las próximas revisiones e ITV (RF-137, aprobado el 16 dic 2026).
//!
//! Cuando falten N días (parámetro `flota.dias_aviso_mantenimiento`, 15 por defecto) o menos
//! para la próxima revisión o la próxima ITV de un vehículo de alta, o si la fecha ya ha pasado,
//! se deja un aviso interno a quien puede gestionar los mantenimientos de Logística. Se avisa
//! una sola vez por fecha: el vehículo guarda de qué fecha ya se avisó, y si la fecha cambia se
//! vuelve a avisar cuando toque.
//!
//! Lo ejecuta el servidor de forma periódica; es un aviso acordado con el Product Owner, no una
//! automatización que decida nada (RN-16): solo informa.

use chrono::{Duration, NaiveDate};
use notif::interfaz::NuevoAviso;
use nucleo::Resultado;

use crate::dominio::{self, DEPARTAMENTO_LOGISTICA};
use crate::permiso;
use crate::repositorio as repo;
use crate::servicio::ServicioFlota;

/// Evento del aviso de la próxima revisión.
pub const EVENTO_REVISION: &str = "flota.revision_proxima";
/// Evento del aviso de la próxima ITV.
pub const EVENTO_ITV: &str = "flota.itv_proxima";

impl ServicioFlota {
    /// Como [`Self::avisar_mantenimientos`], con la fecha de hoy (UTC).
    pub async fn avisar_mantenimientos_hoy(&self) -> Resultado<Vec<u64>> {
        self.avisar_mantenimientos(chrono::Utc::now().date_naive())
            .await
    }

    /// Deja los avisos de revisión e ITV que tocan `hoy`. Devuelve las cuentas avisadas, para
    /// anunciarlo por el canal de eventos.
    pub async fn avisar_mantenimientos(&self, hoy: NaiveDate) -> Resultado<Vec<u64>> {
        let mut tx = self.pool.begin().await?;
        let parametro =
            nucleo::parametros::por_clave(&mut tx, dominio::PARAMETRO_DIAS_AVISO).await?;
        let dias = dominio::dias_de_aviso(parametro.as_ref().map(|p| p.valor.as_str()));
        let limite = hoy + Duration::days(dias);
        let mut avisados = Vec::new();
        for v in repo::vehiculos_con_fechas_hasta(&mut tx, limite).await? {
            let mut revision = None;
            let mut itv = None;
            for (que, evento, proxima, avisada) in [
                (
                    "revisión",
                    EVENTO_REVISION,
                    v.proxima_revision,
                    v.aviso_revision_para,
                ),
                ("ITV", EVENTO_ITV, v.proxima_itv, v.aviso_itv_para),
            ] {
                let Some(fecha) =
                    proxima.filter(|_| dominio::toca_avisar(proxima, avisada, hoy, dias))
                else {
                    continue;
                };
                let titulo = dominio::texto_de_aviso(que, &v.matricula, fecha, hoy);
                let aviso = NuevoAviso::new(evento, &titulo)
                    .con_cuerpo("Pide cita en el taller y registra el mantenimiento en Flota.")
                    .sobre("flota_vehiculo", v.id);
                // Los mismos destinatarios que `notif::interfaz::avisar_a_quien_puede`, pero
                // guardando quiénes son para anunciarlo por el canal de eventos.
                let usuarios = ident::interfaz::usuarios_con_permiso(
                    &mut tx,
                    permiso::MANTENIMIENTOS_GESTIONAR,
                    Some(DEPARTAMENTO_LOGISTICA),
                )
                .await?;
                notif::interfaz::avisar_a_usuarios(&mut tx, &usuarios, &aviso).await?;
                avisados.extend(usuarios);
                if evento == EVENTO_REVISION {
                    revision = Some(fecha);
                } else {
                    itv = Some(fecha);
                }
            }
            if revision.is_some() || itv.is_some() {
                repo::marcar_avisado(&mut tx, v.id, revision, itv).await?;
            }
        }
        tx.commit().await?;
        avisados.sort_unstable();
        avisados.dedup();
        Ok(avisados)
    }
}
