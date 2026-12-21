---
id: flota.vehiculos
titulo: Gestionar los vehículos, el taller y las asignaciones
roles: [administración, jefes de departamento, logística]
requisitos: [RF-36, RF-44, RF-137, RN-01, PI-24, PI-25, PI-26, PI-111]
pi_abiertos: []
pantallas: [flota]
estado: borrador
version_erp: "2026-12-21"
---

# Gestionar los vehículos, el taller y las asignaciones

**Para qué sirve.** Llevar las furgonetas de reparto: sus datos, cuándo les toca la **revisión** y la
**ITV**, sus entradas en el **taller** con la factura, y **qué repartidor lleva cada una**.

**Antes de empezar.** Entra en **Flota** (menú «Operaciones»). Lo que puedes hacer depende de tu rol:
Logística y administración lo tienen todo; un repartidor solo ve su furgoneta en «Mi vehículo».

![Lista de vehículos con quién los lleva y las fechas que vencen](../capturas/flota/01-vehiculos.jpg)

En la lista, la etiqueta naranja junto a una fecha dice cuánto falta («en 6 días»); en rojo, que ya ha
**vencido**. Además, cuando faltan pocos días (15, se puede cambiar), a Logística le llega un **aviso**.

## Dar de alta un vehículo

1. Pulsa «Nuevo vehículo».
2. Escribe la **matrícula** (con o sin espacios: se guarda sin ellos) y, si quieres, marca, modelo,
   volumen, características (refrigerado, rampa, isotermo) y las fechas de la próxima revisión e ITV.
3. Si dejas la **carga máxima** vacía, se ponen 500 kg.
4. Elige el **tipo** (furgoneta o monovolumen), la **base** de la que sale (si no eliges ninguna, MLG)
   y, si quieres, la **ruta fija** que hace: solo salen las rutas de alta de esa base. Con el tipo y la
   base se numeran los viajes del día, como `MLG-F-000001` (furgoneta) o `MLG-M-000001`
   (monovolumen). En la lista, cada vehículo enseña su tipo, su base y su ruta fija.
5. Pulsa «Dar de alta».

![Formulario de alta de un vehículo](../capturas/flota/03-alta.jpg)

## Ver, cambiar o dar de baja un vehículo

Pulsa «Ficha» en su fila. Ves su taller habitual y todas sus **entradas en el taller**. Desde ahí:

- «Modificar» cambia sus datos.
- «Llevar al taller» abre el registro de una entrada con ese vehículo.
- Para darlo de **baja**, escribe el motivo y pulsa «Dar de baja». Se conserva con su historial y se
  puede reactivar. Solo se puede **eliminar** un vehículo de baja que nunca ha pasado por el taller ni
  se ha asignado.

![Ficha de un vehículo con su historial](../capturas/flota/02-ficha.jpg)

## Llevar un vehículo al taller y recogerlo

1. En la pestaña **Mantenimiento**, pulsa «Registrar una entrada en el taller».
2. Elige el vehículo, el tipo (revisión, avería, ITV u otro), el taller y la fecha de entrada.
3. Si el vehículo **se queda** en el taller, deja vacía la salida: pasa a «En el taller» y no se puede
   asignar a nadie.
4. Pulsa «Registrar».

![Registro de una entrada en el taller](../capturas/flota/04-entrada.jpg)

Cuando vuelva, pulsa «Salida» en su fila, apunta la fecha, los kilómetros, el coste y las **fechas de
la próxima revisión e ITV**, y pulsa «Sale del taller». El vehículo vuelve a estar disponible.

![Salida del taller con las próximas fechas](../capturas/flota/05-salida.jpg)

Con «Subir» guardas la **factura** del taller (PDF o imagen); queda también en Documentos, en la
carpeta de Logística. «Ver» la descarga.

## Asignar una furgoneta a un repartidor

1. En la pestaña **Asignaciones**, pulsa «Asignar un vehículo».
2. Elige el vehículo y el repartidor. Si el repartidor tiene ese día vacaciones o una ausencia, sale
   un aviso (puedes asignarlo igualmente, por ejemplo para mañana).
3. Deja «Desde» vacío para que empiece ya, o elige día y hora. Sin «Hasta», sigue hasta que la termines.
4. Pulsa «Asignar». Al repartidor le llega un aviso.

![Asignación de una furgoneta con el aviso de ausencia](../capturas/flota/06-asignar.jpg)

«Terminar» cierra una asignación en curso; «Anular» quita una que aún no ha empezado.

## Talleres

En la pestaña **Talleres** das de alta los talleres con los que trabajáis, los cambias o los das de
baja. Solo se elimina un taller de baja que no figura en ningún vehículo ni entrada.

![Lista de talleres](../capturas/flota/07-talleres.jpg)

## Bases

En la pestaña **Bases** están los sitios de los que salen los vehículos y las rutas fijas. Cada base
tiene un **código** de 2 a 10 letras o cifras (por ejemplo `MLG`) que no cambia una vez creada, un
nombre y, si quieres, su dirección. La lista dice cuántos vehículos y rutas fijas de alta tiene cada una.

- «Nueva base» da de alta una.
- «Ficha» → «Modificar» cambia el nombre o la dirección.
- Para darla de **baja** no puede tener vehículos ni rutas fijas de alta; MLG, la de por defecto, no se
  da de baja. Solo se **elimina** una base de baja que no tiene ningún vehículo ni ruta.

## Rutas fijas

Una **ruta fija** es el recorrido habitual por varios **puntos de entrega**, en orden. Un punto puede
estar en varias rutas. No es el viaje de un día, que se planifica en «Rutas».

1. En la pestaña **Rutas fijas**, pulsa «Nueva ruta fija».
2. Escribe el **código** (único, por ejemplo `MLG-R01`) y el nombre, y elige la base.
3. Añade los puntos uno a uno en el orden en que se recorren; con «Subir», «Bajar» y «Quitar» los
   colocas.
4. Pulsa «Dar de alta». Después, en la ficha del vehículo, elige esta ruta.

Puedes filtrar por base o por punto («¿qué rutas pasan por este punto?»). No se da de baja una ruta
que hace un vehículo de alta, ni se elimina una ruta que tiene vehículos.

## Servicios

Un **servicio** es cada vez que un vehículo pasa por un punto para entregar, recoger o las dos cosas.
Cada punto **numera los suyos desde 1**: el servicio 1 del punto A y el 1 del punto B son distintos.

- Al **iniciar una ruta del día**, se apunta solo un servicio de entrega en cada punto por el que pasa.
- Con «Nuevo servicio» apuntas uno a mano: elige el punto, la fecha, el tipo y el vehículo. Si dejas el
  número vacío se usa el siguiente libre del punto; si eliges la ruta fija, tiene que pasar por el punto.
- En la ficha, «Modificar» cambia la fecha, el tipo, el vehículo, la ruta o las observaciones (el punto y
  el número no cambian) y «Eliminar» lo borra. El contador de servicios del punto se actualiza solo.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «ya existe un vehículo con esa matrícula» | La matrícula ya está dada de alta | Búscala en la lista, también entre los de baja |
| «el vehículo tiene asignaciones sin terminar» | Alguien lo lleva o lo llevará | Termina o anula sus asignaciones antes de la baja |
| «el vehículo está en el taller: registra la salida…» | Sigue en el taller | Apunta la salida en Mantenimiento |
| «el repartidor no tiene permiso de conducir en su ficha (RN-01)» | Falta el dato en su ficha de RR. HH. | Pide a administración que lo complete |
| «el vehículo ya está asignado en ese periodo» | Se solapa con otra asignación | Cambia las fechas o termina la otra |
| «Tipo: …» al guardar un vehículo | El tipo no es furgoneta ni monovolumen | Elige uno de los dos |
| «ya existe una base con el código …» o «ya existe una ruta fija con el código …» | El código está usado | Usa otro; mira también entre las de baja |
| «la base … tiene vehículos o rutas fijas de alta» | La base está en uso | Cambia de base sus vehículos y rutas, o dalos de baja antes |
| «la ruta … sale de la base …, no de …» | La ruta elegida es de otra base | Elige una ruta de la base del vehículo o cambia el vehículo de base |
| «ya existe el servicio N en el punto …: el siguiente libre es el M» | Ese número ya está en el punto | Deja el número vacío o usa el que te dice |
| «no se puede borrar ni cambiar: hay otros registros que dependen de él» | Hay datos que lo usan | Quita antes esas relaciones o dalo de baja |

## Preguntas frecuentes

**¿Puedo cambiar los 15 días del aviso?** Sí: es el parámetro `flota.dias_aviso_mantenimiento`, que
cambia administración.

**¿Dónde veo dónde está ahora una furgoneta?** Aún no: la localización llegará con el módulo de reparto
(de momento, simulada, RF-40).
