---
id: introduccion.moverse
titulo: Moverse por la aplicación
roles: [todos]
requisitos: [RNF-01, RNF-05, RF-14, RF-16]
pi_abiertos: []
pantallas: [panel, pedidos, correo, clientes, proveedores, solicitudes, documentos, logistica, auditoria, usuarios, reparto]
estado: borrador
version_erp: "2026-12-15"
---

# Moverse por la aplicación

**Para qué sirve.** Para saber dónde está cada cosa: el menú de la izquierda lleva a todos los apartados que
tu rol puede usar, y la barra de arriba tiene atajos a lo que más se necesita desde la pantalla en la que
estás.

**Antes de empezar.** Inicia sesión con tu cuenta. Al entrar, la aplicación empieza siempre en «Mi panel»
(la primera vez, después de cambiar la contraseña). Solo verás lo que tu rol tiene permitido (RF-14, RF-16).

## Pasos

1. Arriba tienes la **barra superior**. A la izquierda, los atajos de la pantalla en la que estás. Por
   ejemplo, en «Pedidos» salen «Nuevo pedido», «Clientes», «Envíos» y «Seguir un pedido». A la
   derecha, «Mi panel», la **campana de avisos**, tu nombre y «Cerrar sesión».

   ![Barra superior en la pantalla de pedidos](../capturas/introduccion/barra-superior.jpg)

2. Pulsa un atajo para ir directamente a ese apartado. Para volver a tu página de inicio, pulsa «Mi panel».
   En pantallas estrechas los atajos se quedan solo con el icono: deja el ratón encima para ver su nombre.
3. La **campana** enseña en naranja cuántos avisos tienes sin leer (en rojo si alguno es urgente). Púlsala
   para ver los últimos; al pulsar un aviso queda leído, y los que lo piden tienen un botón «Confirmar».
   «Marcar todos como leídos» limpia la lista de golpe. Pulsa fuera o la tecla Esc para cerrarla.
4. El **menú de la izquierda** sigue teniendo todos los apartados de tu rol, agrupados en Operaciones,
   Gestión y Administración. Al cambiar de apartado, el menú y la barra superior se quedan donde están:
   solo cambia el contenido.
5. En el móvil la barra superior no aparece: cada pantalla tiene su botón de volver y el panel enseña las
   opciones de tu rol.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| Falta un atajo que esperabas | Tu rol no tiene ese permiso o el servidor todavía no tiene ese módulo | Pide el permiso a administración |
| Un atajo te lleva a una pantalla que dice «sin permiso» | El servidor comprueba de nuevo los permisos (RNF-05) | Pide el permiso a administración |
| Al entrar sale «Esta cuenta ya está abierta en otro equipo…» | Cada cuenta la usa una sola persona a la vez (RF-151): alguien la tiene abierta en otro equipo | Cierra la sesión en ese equipo. Si se quedó abierta sin usar (equipo apagado o ventana cerrada sin salir), espera unos minutos y vuelve a intentarlo |
| Te lleva a «Iniciar sesión» con «Tu sesión ha caducado» | La sesión se cerró: caducó o se dejó sin usar y alguien entró después con la misma cuenta | Vuelve a entrar. Si no has sido tú, avisa a administración |

## Preguntas frecuentes

**¿Tengo que entrar cada vez que abro la aplicación?** Depende de «Mantener la sesión iniciada»,
debajo de la contraseña al entrar (RF-152). Si la marcas, la aplicación te recuerda hasta que pulses
«Cerrar sesión». Si no, al cerrarla tendrás que volver a entrar. No la marques en un equipo que usen
otras personas.

![Casilla «Mantener la sesión iniciada» en la pantalla de acceso](../capturas/acceso/01-mantener-sesion.jpg)

**¿Puedo elegir qué atajos salen?** De momento no: son los mismos para todos según la pantalla y tu rol.
La lista es una propuesta que se revisará con los departamentos.
