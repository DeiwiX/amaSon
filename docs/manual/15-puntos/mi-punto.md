---
id: puntos.mi-punto
titulo: Consultar mi punto de recogida y entregar paquetes
roles: [comercio]
requisitos: [RF-64]
pi_abiertos: [PI-112]
pantallas: [mi_punto]
estado: provisional
version_erp: "2026-12-21"
---

# Consultar mi punto de recogida y entregar paquetes

**Para qué sirve.** Si tu comercio es punto de recogida de amaSón, ver si los clientes pueden elegirlo,
tu horario y tus condiciones (capacidad, días que guardas un paquete y comisión), y llevar los
paquetes que los clientes recogen en tu tienda: cuáles vienen, cuáles tienes y a quién se los diste.

**Antes de empezar.** Entra con la cuenta de comercio que te dio amaSón. Se abre directamente
**Mi punto**. Si te dice que tu cuenta no está vinculada, escribe a amaSón.

![Mi punto en el móvil](../capturas/puntos/04-mi-punto.jpg)

En **Actividad del punto** ves cuántos envíos se han mandado a tu punto (servicios), cuántos te ha
dejado el repartidor (entregados) y cuántos se han llevado ya los clientes (recogidos).

Los datos y el horario los cambia amaSón: si algo no es correcto, pídeselo.

## Paquetes de tu punto

Al final de **Mi punto** está **Paquetes en tu punto**, con los huecos que tienes ocupados. Salen los
que vienen hacia ti, los que guardas y los que entregaste en los últimos 7 días. De cada uno ves solo
el número del paquete, quién lo recoge, el estado, hasta cuándo lo guardas y los bultos.

![Paquetes en tu punto](../capturas/puntos/06-mi-punto-paquetes.jpg)

### Cuando llega un paquete

1. Escribe el número de la etiqueta (por ejemplo ENV-2026-000123) en **Ha llegado el paquete** y pulsa
   **Marcar como llegado**. También puedes pulsar **Ha llegado** en su fila.
2. El paquete pasa a **En tu punto** y el cliente lo ve en su seguimiento. Desde ese momento lo
   guardas los días de custodia de tu punto (columna **Guardar hasta**).

Si pasa ese plazo, la fila sale con **Plazo vencido: vuelve al almacén**. Guárdalo hasta que amaSón
pase a recogerlo **[PROVISIONAL · PI-46]**.

### Cuando el cliente viene a recogerlo

1. Pulsa **Entregar** en la fila del paquete.
2. Escribe el nombre y apellidos y el DNI o NIE de quien lo recoge (míralo en su documento).
3. Pídele que firme en el recuadro con el dedo o el ratón. **Borrar firma** la limpia si sale mal.
4. Pulsa **Confirmar la entrega**. El paquete queda como **Recogido** y el cliente lo ve entregado.

![Entregar un paquete con DNI y firma](../capturas/puntos/07-entrega.jpg)

**[PROVISIONAL · PI-112]** El DNI y la firma solo los ve amaSón, mientras se valida qué datos se
pueden guardar.

## Si algo sale mal

| Mensaje | Qué pasa | Qué hacer |
|---------|----------|-----------|
| «no encontrado: paquete de tu punto» | El número no es de un paquete que venga a tu tienda. | Revisa la etiqueta; si es correcta, escribe a amaSón. |
| «ese paquete todavía no ha salido a reparto hacia tu punto» | Todavía no está en reparto. | No lo aceptes y avisa a amaSón. |
| «ese paquete ya está en tu punto» | Ya lo marcaste como llegado. | No hace falta hacer nada más. |
| «no es un DNI ni un NIE válido» | La letra no corresponde al número. | Vuelve a escribirlo mirando el documento. |
| «falta la firma de quien recoge» | No se firmó en el recuadro. | Pide que firme y pulsa otra vez **Confirmar la entrega**. |
| «solo se entrega un paquete que está en tu punto» | Aún no lo marcaste como llegado, o ya se entregó. | Si lo tienes, márcalo antes como llegado. |
