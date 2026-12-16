---
id: logistica.articulos-del-vendedor
titulo: Marcar qué artículos tiene el vendedor
roles: [Compras, Jefe de departamento, Administración]
requisitos: [RF-143, RNF-01, RNF-05]
pi_abiertos: [PI-119, PI-120]
pantallas: [articulos]
estado: provisional
version_erp: "2026-12-16 (demostración, datos ficticios)"
---

# Marcar qué artículos tiene el vendedor

> **[PROVISIONAL · PI-119, PI-120]** Sale de la 2.ª reunión con Logística (stock «depende», RL2 §6.2).
> Quién es el vendedor y cómo se reparte la mercancía están pendientes de cerrar.

**Para qué sirve.** Algunos artículos no están en un almacén de amaSón: los tiene el vendedor y
Logística va a recogerlos cuando alguien los compra. En «Artículos» se marca dónde está la mercancía
de cada uno, y con eso la orden de envío sigue el recorrido que toca.

**Antes de empezar.** Para ver la lista necesitas «Consultar artículos» (`catalogo.articulos_ver`);
para cambiarla, «Modificar artículos» (`catalogo.articulos_modificar`). Sin el segundo, la columna se
ve pero no se puede cambiar.

## Pasos

1. Inicia sesión y pulsa «Artículos» en tu panel (o en la barra de arriba desde «Órdenes de envío»).
2. Busca el artículo por nombre o código.
3. En «Dónde está la mercancía», elige **«En un almacén de amaSón»** o **«La tiene el vendedor»**. Se
   guarda en el momento y sale «Guardado.».

   ![Lista de artículos con dónde está la mercancía](../capturas/logistica/05-articulos.jpg)

4. En el Marketplace, la ficha del artículo avisa de que lo envía el vendedor y tarda un poco más.

   ![Ficha del Marketplace de un artículo del vendedor](../capturas/marketplace/09-articulo-del-vendedor.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| El comprador ve «… no tiene vendedor del que recogerlo» | El artículo está marcado como del vendedor pero no tiene proveedor preferente | Añádele un proveedor en su ficha o vuelve a marcarlo «En un almacén de amaSón» |
| No puedes cambiar la columna | No tienes `catalogo.articulos_modificar` | Pídeselo a Administración |

## Preguntas frecuentes

**¿Dónde recoge Logística?** En el domicilio del proveedor preferente del artículo, con su teléfono.
Lo ve en la ficha de la orden, en «Dónde recoger».

**¿Y si en la compra hay artículos de los dos tipos?** Sale una sola orden «desde el vendedor»: se
recoge lo del vendedor y viaja todo junto **[PROVISIONAL · PI-120]**.
