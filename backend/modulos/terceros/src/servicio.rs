//! Casos de uso de «Clientes, proveedores y solicitudes».
//!
//! Cada función pública es un caso de uso: comprueba el permiso (denegado por defecto), valida
//! con las reglas de `dominio`, abre una transacción, llama al repositorio y publica los eventos
//! en `nucleo::eventos::BusEventos`. Todo cambio debe quedar auditado (RF-106).
