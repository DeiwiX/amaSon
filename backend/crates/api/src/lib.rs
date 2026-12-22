//! Capa HTTP del ERP amaSón (ADR-0003).
//!
//! - Rutas REST bajo `/api/v1`. Cada módulo aporta su fichero de rutas (fase 1 en adelante) y
//!   solo se monta si el módulo está activo.
//! - Errores en formato RFC 9457 (`application/problem+json`), traducidos desde
//!   [`nucleo::ErrorNucleo`].
//! - Contrato OpenAPI generado desde el código con utoipa ([`openapi::DocApi`]); el binario lo
//!   exporta con `amason openapi` y CI comprueba que `backend/openapi/openapi.json` está al día.
//!
//! Este crate no contiene reglas de negocio: valida formato y llama a los servicios de los módulos.

pub mod actualizaciones;
pub mod almacen;
pub mod avisos_logistica;
pub mod catalogo;
pub mod compras;
pub mod contenidos;
pub mod correo;
pub mod cors;
pub mod denegados;
pub mod docs;
pub mod docs_zonas;
pub mod envios;
pub mod envios_api_empresas;
pub mod envios_directos;
pub mod envios_tarifas;
pub mod error;
pub mod estado;
pub mod eventos;
pub mod facturacion;
pub mod flota;
pub mod ident;
pub mod limite;
pub mod marketplace;
pub mod marketplace_pagos;
pub mod notif;
pub mod openapi;
pub mod pedidos;
pub mod puntos;
pub mod red_local;
pub mod reparto;
pub mod reparto_servicios;
pub mod rrhh;
pub mod rutas;
pub mod terceros;
pub mod web;

pub use estado::EstadoApp;
pub use limite::LimitesPeticiones;
pub use rutas::{router, router_completo, router_con_limites};
