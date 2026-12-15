//! Acceso a datos de «Marketplace».
//!
//! El módulo **no tiene tablas propias**: el pedido de cada compra lo guarda `pedidos`
//! ([`pedidos::interfaz`]), la orden de envío la guarda `envios` ([`envios::interfaz`]) y los
//! artículos del escaparate salen de `catalogo` y `almacen` por sus interfaces (ADR-0004,
//! RL2 §4 y §5). Por eso este fichero no tiene SQL. Si un día el Marketplace necesita datos
//! propios (carritos guardados, vendedores, PI-09), sus tablas `marketplace_*` y su SQL irán aquí.
