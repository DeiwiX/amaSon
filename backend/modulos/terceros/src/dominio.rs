//! Dominio de «Clientes, proveedores y solicitudes»: tipos y reglas de negocio puras.
//!
//! Aquí no hay base de datos ni HTTP, para que las reglas se prueben con pruebas unitarias
//! rápidas. Los errores se devuelven como `nucleo::ErrorNucleo` y los importes como
//! `nucleo::importe::Importe`.
