---
id: panel.panel-y-avisos
titulo: Usar «Mi panel» y la campana de avisos
roles: [todos]
requisitos: [RNF-01, RNF-05, RNF-12, RF-144, RF-139]
pi_abiertos: [PI-122]
pantallas: [panel, avisos]
estado: provisional
version_erp: "2026-12-16"
---

# Usar «Mi panel» y la campana de avisos

**Para qué sirve.** «Mi panel» es lo primero que ves al entrar: una tarjeta por cada cosa que puedes
hacer. La campana de arriba a la derecha te avisa al momento de lo que te afecta, por ejemplo cuando
tu pedido cambia de estado.

**Antes de empezar.** Solo necesitas haber entrado con tu cuenta.

## Pasos

1. En «Mi panel», pulsa una tarjeta para ir a su pantalla. Solo ves las que tu rol tiene concedidas y
   que ya tienen pantalla. Si eres cliente, verás «Mis pedidos», donde está también el estado del envío.

   ![Panel de un cliente](../capturas/panel/01-panel-cliente.jpg)

2. El número naranja de la campana son los avisos sin leer (en rojo si alguno es importante). Pulsa la
   campana para ver los últimos.

   ![Avisos de un cliente](../capturas/panel/02-campana.jpg)

3. Pulsa un aviso para marcarlo como leído e ir a lo que cuenta. «Marcar todos como leídos» los
   limpia de una vez.
4. Los avisos importantes salen en un recuadro aunque estés en otra pantalla. Si piden confirmación,
   pulsa «Confirmar que lo he visto».

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Sin conexión en directo: se comprueba cada poco.» | Se ha cortado la conexión con el servidor | Nada: se reconecta solo y no se pierde ningún aviso |
| No ves la campana | Tu rol no tiene avisos o el servidor no tiene el módulo | Pregunta a administración |

## Preguntas frecuentes

**¿Los avisos de mi pedido son definitivos?** Los avisos de cambio de estado del envío dependen de
cómo se cierre el PI-122 **[PROVISIONAL]**.
