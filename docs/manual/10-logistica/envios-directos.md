---
id: logistica.envios-directos
titulo: Enviar un paquete y seguir los envíos directos
roles: [Cliente, Logística, Jefe de departamento, Administración]
requisitos: [RF-19, RF-24, RF-25, RF-26, RF-145, RNF-01, RNF-05, RNF-18]
pi_abiertos: [PI-15, PI-31, PI-112, PI-122]
pantallas: [enviar, mis-envios, bandeja-envios]
estado: provisional
version_erp: "2026-12-16 (demostración, datos ficticios)"
---

# Enviar un paquete y seguir los envíos directos

> **[PROPUESTA · RL2]** Pantallas nuevas de la 2.ª reunión con Logística (RF-145). Tarifas, plazos
> y pago son **[PROVISIONAL]** (PI-15, PI-31, PI-112): el pago es de demostración y no cobra nada.
> **Capturas pendientes:** se harán con datos ficticios cuando Logística valide las pantallas.

**Para qué sirve.** Un particular o una empresa cliente puede pedir que amaSón recoja un paquete en
su casa y lo entregue en otra dirección, sin pasar por una compra. Logística lo ve en su bandeja y lo
mueve por sus etapas; el cliente recibe un aviso en cada cambio.

Un envío directo **no es un pedido**: no hay venta, solo el servicio de transporte (RN-22).

**Antes de empezar.** Para **calcular el precio** no hace falta cuenta. Para **contratar** necesitas
una cuenta de cliente con su ficha completa (permiso `envios.mis_envios_contratar`). Para la
**bandeja**, Logística necesita `envios.envios_ver` y, para cambiar estados, `envios.envios_modificar`.

## Pasos

### Calcular el precio (sin cuenta)

1. Abre «Enviar un paquete» (también hay un enlace en «Seguimiento»).
2. Elige el «Tipo de envío» (carta, paquete pequeño, mediano o grande), escribe el «Peso (gramos)» y
   los códigos postales de recogida y de entrega.
3. Pulsa «Calcular precio». Verás el **precio** y la **entrega estimada** en días laborables.

### Contratar el envío

4. Inicia sesión con tu cuenta de cliente y rellena «Datos del envío»: la recogida (si la dejas vacía,
   se recoge en tu dirección guardada), el destinatario y la dirección de entrega.
5. Pulsa «Contratar el envío». Verás «¡Envío contratado!» con el **código de seguimiento**
   (AMS-AAAA-NNNNNN) y la etiqueta del paquete.
6. Pulsa «Pagar (simulado)». Es un pago de demostración: no se pide ninguna tarjeta.

### Ver mis envíos

7. En «Mis envíos» tienes una tabla con cada envío: código, destino, tipo, precio, estado, entrega
   estimada y si está pagado.
8. Cualquiera puede seguir el envío con su código en el seguimiento público, sin ver datos personales.

### Bandeja de Logística

9. En «Envíos» (menú de Logística) busca por código, remitente o destinatario, o filtra por estado.
10. En cada fila, «Pasar a» enseña solo los pasos posibles. Para marcar una **incidencia** escribe
    antes la nota: es obligatoria y le llega al cliente.

| Estado | Qué significa |
|---|---|
| Solicitado | El cliente lo acaba de contratar |
| Recogido | El repartidor ya lo tiene |
| En almacén / En tránsito / En reparto | Va camino del destino |
| Entregado | Ha llegado. El envío queda cerrado |
| Incidencia | Hay un problema (se explica en la nota) |
| Cancelado | No se envía. Queda cerrado |

## Tarifas y API para empresas

- Las **tarifas** por tipo y peso las mantiene el jefe de Logística con el permiso
  `envios.tarifas_gestionar` (RF-24). Un tramo no se borra ni cambia de precio: se cierra y se crea
  otro. **[PROVISIONAL · PI-15]** De momento solo por la API (`/api/v1/envios/tarifas`).
- Las **empresas** pueden contratar por la API con una clave que emite Logística (RF-147,
  `envios.credenciales_api_gestionar`), solo en la red local (RNF-18). **[PROVISIONAL · PI-121,
  PI-123]** Las pantallas de tarifas y claves llegarán cuando se validen.
