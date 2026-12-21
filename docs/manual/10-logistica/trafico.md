---
id: logistica.trafico
titulo: Encender y apagar el simulador del reparto («Tráfico»)
roles: [ADMIN, JEFE_DEPTO, LOGISTICA]
requisitos: [PI-34, RF-40, RF-48, ADR-0023]
pi_abiertos: [PI-112]
pantallas: [trafico]
estado: borrador
version_erp: "2026-12-19"
---

# Encender y apagar el simulador del reparto

**Para qué sirve.** Mientras no haya furgonetas reales con GPS, el simulador mueve las furgonetas y
decide qué pasa en cada puerta (entregado o ausente), con la misma lógica de rutas, alertas y avisos
que usarán los repartidores (PI-34). Desde «Tráfico» se ve si está encendido y a qué velocidad.

Las rutas que planificas tú en «Rutas», o que el repartidor inicia desde «Mi reparto», las lleva
una persona: el simulador no entrega nada en ellas, pero sí mueve su furgoneta hasta la parada
siguiente y la deja allí hasta que el repartidor registra la entrega. Así el cliente ve el mapa en
el seguimiento (RF-135). Con el simulador apagado, el mapa enseña la furgoneta en la última parada
atendida.

**Antes de empezar.** Para ver la pantalla necesitas poder consultar las rutas
(`reparto.rutas_ver`). Para encenderlo, apagarlo o cambiar la velocidad tienes que ser el
superadministrador (gestiona los parámetros del sistema, §8.1 P-07).

## Pasos

1. En el menú, pulsa «Tráfico». Verás si el simulador está «Encendido» o «Apagado», desde cuándo
   mueve órdenes, su velocidad, los minutos de preparación y la probabilidad de que no haya nadie
   en casa.
2. Si eres el superadministrador, pulsa «Encender el simulador». La primera vez que se enciende
   solo mueve las órdenes creadas a partir de ese momento.
3. Para que vaya más rápido, escribe la velocidad (de 1 a 1000; x60 convierte una hora en un minuto)
   y pulsa «Cambiar la velocidad».
4. Para pararlo, pulsa «Apagar el simulador».

Capturas pendientes, con datos ficticios.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Este servidor no trae el simulador» | El servidor no se arrancó con el simulador | Pide a quien mantiene el servidor que lo active |
| «Solo el superadministrador puede…» | Tu cuenta solo puede consultar | Pide el cambio al superadministrador |
| «la velocidad va de 1 a 1000» | La velocidad no es válida | Escribe un número entre 1 y 1000 |

## Preguntas frecuentes

**¿Se guardan fechas en el futuro al acelerar?** No: hay un solo reloj, la hora real; la velocidad
solo acorta las esperas (PI-34).
