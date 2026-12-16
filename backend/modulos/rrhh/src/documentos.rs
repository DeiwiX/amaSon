//! Contratos y nóminas archivados en la ficha del empleado (RF-118; PI-101; RNF-08).
//!
//! No se calculan nóminas: los documentos se archivan tal cual en la gestión documental, como
//! documentos de administración sin carpeta (RR. HH. está dentro de administración, P-18), y la
//! ficha guarda el enlace, la clase (contrato, nómina u otro) y, en las nóminas, el mes. Como no
//! están en ninguna carpeta, no aparecen en las pantallas de documentos: solo los ve quien tiene
//! el permiso sensible sobre la ficha, y cada descarga queda en la auditoría (P-05).
//!
//! Los documentos archivados no se borran (RN-18, RNF-08).

use chrono::NaiveDateTime;
use docs::almacen::Almacen;
use docs::interfaz::{FichaDocumento, FicheroAjeno};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, EstadoEmpleado, TipoDocumento};
use crate::empleados::{ENTIDAD as ENTIDAD_EMPLEADO, no_encontrado};
use crate::repositorio as repo;
use crate::servicio::{
    DEPARTAMENTO_ADMINISTRACION, Departamentos, ServicioRrhh, denegar, opcional, permitido,
    sin_permiso,
};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "rrhh_documento";

/// Fichero que se archiva en la ficha de un empleado.
#[derive(Debug, Clone)]
pub struct NuevoDocumento<'a> {
    pub tipo: TipoDocumento,
    /// Nombre del fichero, con su extensión.
    pub nombre: &'a str,
    pub tipo_mime: Option<&'a str>,
    /// Mes de la nómina, `AAAA-MM`. Obligatorio en las nóminas.
    pub periodo: Option<&'a str>,
    pub descripcion: Option<&'a str>,
    pub contenido: &'a [u8],
}

/// Documento archivado, sin su contenido.
#[derive(Debug, Clone)]
pub struct DocumentoEmpleado {
    pub documento_id: u64,
    /// `contrato`, `nomina` u `otro`.
    pub tipo: String,
    pub periodo: Option<String>,
    pub descripcion: Option<String>,
    pub nombre: String,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
    pub archivado_en: NaiveDateTime,
}

impl ServicioRrhh {
    /// Documentos archivados de un empleado (permiso sensible `rrhh.empleados_ver`).
    pub async fn documentos_de_empleado(
        &self,
        actor: &Sujeto,
        empleado_id: u64,
    ) -> Resultado<Vec<DocumentoEmpleado>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        let fila = repo::empleado_por_id(&mut conexion, empleado_id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let departamentos = Departamentos::leer(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::EMPLEADOS_VER,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(sin_permiso(permiso::EMPLEADOS_VER));
        }
        let mut documentos = Vec::new();
        for d in repo::documentos_de(&mut conexion, empleado_id).await? {
            if let Some(f) = docs::interfaz::ficha_documento(&mut conexion, d.documento_id).await? {
                documentos.push(DocumentoEmpleado {
                    documento_id: d.documento_id,
                    tipo: d.tipo,
                    periodo: d.periodo,
                    descripcion: d.descripcion,
                    nombre: f.nombre,
                    tipo_mime: f.tipo_mime,
                    tamano_bytes: f.tamano_bytes,
                    archivado_en: d.creado_en,
                });
            }
        }
        Ok(documentos)
    }

    /// Archiva un contrato, una nómina u otro documento en la ficha de un empleado de alta
    /// (permiso sensible `rrhh.empleados_modificar`). Devuelve el identificador del documento.
    pub async fn archivar_documento(
        &self,
        actor: &Sujeto,
        empleado_id: u64,
        almacen: &Almacen,
        datos: &NuevoDocumento<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let fila = repo::empleado_por_id(&mut tx, empleado_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::EMPLEADOS_MODIFICAR,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "empleado_id": empleado_id, "tipo": datos.tipo.como_texto() }),
                permiso::EMPLEADOS_MODIFICAR,
            )
            .await);
        }
        if fila.estado != EstadoEmpleado::Alta.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "la ficha está de baja: reactívala antes de archivar documentos".into(),
            ));
        }
        let periodo = match datos.periodo.map(str::trim).filter(|t| !t.is_empty()) {
            Some(p) => Some(dominio::periodo_nomina(p)?),
            None => None,
        };
        if datos.tipo == TipoDocumento::Nomina && periodo.is_none() {
            return Err(ErrorNucleo::validacion(
                "periodo",
                "una nómina necesita el mes (AAAA-MM)",
            ));
        }
        let descripcion = opcional("descripcion", datos.descripcion, 255)?;
        let documento_id = docs::interfaz::guardar_documento(
            &mut tx,
            almacen,
            &FicheroAjeno {
                modulo: CODIGO,
                nombre: datos.nombre,
                tipo_mime: datos.tipo_mime,
                contenido: datos.contenido,
                subido_por: Some(actor.usuario_id),
                departamento_id: departamentos.id_de_alta(DEPARTAMENTO_ADMINISTRACION),
            },
        )
        .await?;
        repo::archivar_documento(
            &mut tx,
            empleado_id,
            documento_id,
            datos.tipo.como_texto(),
            periodo.as_deref(),
            descripcion.as_deref(),
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(documento_id)
                .con_departamento(Some(fila.departamento_id))
                .con_despues(json!({
                    "empleado_id": empleado_id,
                    "tipo": datos.tipo.como_texto(),
                    "periodo": periodo,
                    "nombre": datos.nombre,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(documento_id)
    }

    /// Contenido de un documento archivado en la ficha de un empleado (permiso sensible
    /// `rrhh.empleados_ver`). La descarga queda en la auditoría (P-05).
    pub async fn descargar_documento(
        &self,
        actor: &Sujeto,
        empleado_id: u64,
        documento_id: u64,
        almacen: &Almacen,
    ) -> Resultado<(FichaDocumento, Vec<u8>)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let fila = repo::empleado_por_id(&mut tx, empleado_id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::EMPLEADOS_VER,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(sin_permiso(permiso::EMPLEADOS_VER));
        }
        if !repo::documento_es_del_empleado(&mut tx, empleado_id, documento_id).await? {
            return Err(ErrorNucleo::NoEncontrado("documento".into()));
        }
        let resultado = docs::interfaz::contenido_documento(&mut tx, almacen, documento_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Descarga, ENTIDAD_EMPLEADO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(empleado_id)
                .con_departamento(Some(fila.departamento_id))
                .con_despues(json!({ "documento_id": documento_id })),
        )
        .await?;
        tx.commit().await?;
        Ok(resultado)
    }
}
