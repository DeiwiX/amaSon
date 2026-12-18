---
id: marketplace.cancelar
titulo: Cancelar un pedido
roles: [cliente registrado]
requisitos: [RF-74, RF-55, RN-10, RF-144]
pi_abiertos: [PI-112]
pantallas: [pedido]
estado: borrador
version_erp: "2026-12-18 (demostración, datos ficticios)"
---

# Cancelar un pedido

> **[PROVISIONAL · PI-112]** Cancelar no tiene coste ni plazo propio mientras no se valide la
> política con un asesor. Si ya habías pagado, el reembolso lo tramita Contabilidad: no sale solo.

**Para qué sirve.** Para anular una compra que ya no quieres, también cuando ya va en reparto (RF-74).

**Antes de empezar.** Necesitas tu cuenta de cliente. Solo puedes cancelar tus propios pedidos y
mientras no se hayan entregado.

## Pasos

1. Entra en «Mis pedidos» y abre el pedido.
2. En el recuadro **«Cancelar el pedido»** escribe, si quieres, el motivo.
3. Pulsa **«Cancelar el pedido»**. Verás «Pedido cancelado.» y el estado del pedido cambia.

Si ya iba en reparto, el aviso dice que el repartidor no lo entregará: el paquete se queda en la
furgoneta y vuelve al almacén al terminar la ruta (§7.3, RN-10). El repartidor recibe el aviso en
el momento (RF-55).

> Capturas pendientes (se harán con datos ficticios en la próxima ronda del manual).

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| No sale el recuadro «Cancelar el pedido» | Ya está entregado o cancelado | Si ya lo tienes, pide la devolución |
| «Este pedido ya no se puede cancelar: …» | Ha cambiado de estado mientras tanto | Recarga la página para ver su estado |

## Preguntas frecuentes

**¿Me cobran algo por cancelar?** No, de momento (PI-112).

**¿Y si ya lo he recibido?** Entonces no se cancela: pide la devolución desde el mismo pedido.
