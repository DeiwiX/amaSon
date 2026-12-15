---
id: introduccion.conectar-servidor
titulo: Conectar la aplicación al servidor
roles: [todos]
requisitos: [RNF-01, RNF-05, RNF-17]
pi_abiertos: [PI-72]
pantallas: [login, servidor]
estado: provisional
version_erp: "2026-12-15"
---

# Conectar la aplicación al servidor

> **[PROVISIONAL · PI-72]** Solo para los ejecutables conectados (`ejecutables/conectados/`). Los de
> demostración no se conectan a ningún servidor. Decisión técnica: ADR-0014.

**Para qué sirve.** La aplicación de escritorio, la web y la de Android trabajan con los datos reales
del servidor de amaSón. Normalmente no hay que hacer nada: al abrirla, busca sola el servidor.

**Antes de empezar.** El servidor tiene que estar en marcha. Quien lo administra lo arranca con
doble clic en `despliegue\arrancar-servidor.bat` (o con `despliegue\arrancar-conectado.ps1`) y deja
esa ventana abierta.

## Pasos

1. Abre la aplicación. En la pantalla de inicio de sesión, debajo del botón «Entrar», verás a qué
   servidor está conectada.

   ![Inicio de sesión con la dirección del servidor debajo](../capturas/introduccion/01-login-conectado.jpg)

2. Entra con tu correo y tu contraseña, como siempre.

3. Solo si sale «No se encuentra el servidor de amaSón»: pulsa «Revisar la conexión» y después
   «Buscar el servidor otra vez». Si sigue sin encontrarlo, pide la dirección a quien administra el
   servidor, escríbela en «O escribe la dirección a mano» y pulsa «Usar esta dirección».

   ![Pantalla Servidor](../capturas/introduccion/02-servidor-conectado.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «No se encuentra el servidor de amaSón» | El servidor o el túnel están apagados | Pide que lo arranquen y pulsa «Buscar el servidor otra vez» |
| «En … no responde ningún servidor de amaSón» | La dirección escrita no es correcta o el servidor está apagado | Comprueba la dirección; la del túnel cambia cada vez que se arranca |
| «Tu sesión ha caducado» | Han pasado 30 días o se ha cerrado la sesión desde otro sitio | Vuelve a entrar |

## Preguntas frecuentes

**¿Tengo que escribir la dirección cada vez?** No. La aplicación la busca sola cada vez que se abre.
La dirección escrita a mano se usa primero hasta que pulses «Buscar el servidor otra vez».

**¿Funciona fuera de la oficina?** Sí, mientras el servidor y su túnel estén en marcha, desde
cualquier conexión a Internet.
