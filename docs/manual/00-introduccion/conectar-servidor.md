---
id: introduccion.conectar-servidor
titulo: Conectar la aplicación al servidor
roles: [todos]
requisitos: [RNF-01, RNF-05, RNF-17, RNF-18]
pi_abiertos: [PI-72]
pantallas: [login, servidor]
estado: provisional
version_erp: "2026-12-16"
---

# Conectar la aplicación al servidor

> **[PROVISIONAL · PI-72]** Para los ejecutables de `ejecutables/`. Decisión técnica: ADR-0014,
> ADR-0016, ADR-0019 y ADR-0021.
> La aplicación solo funciona dentro de la red local de la empresa, sin servicios en la nube
> (RNF-18): tu equipo o tu móvil tienen que estar en la misma red (cable o wifi) que el servidor.

**Para qué sirve.** La aplicación de escritorio, la web y la de Android trabajan con los datos reales
del servidor de amaSón. Normalmente no hay que hacer nada: al abrirla, busca sola el servidor.

**Antes de empezar.** El servidor tiene que estar en marcha. Va dentro de la aplicación de
escritorio: basta con abrirla en el equipo que hace de servidor, que tiene que estar encendido
mientras se use la aplicación. Ese equipo se elige una sola vez (ver «¿Cómo hago que este equipo
sea el servidor?», más abajo).

## Pasos

1. Abre la aplicación. En la pantalla de inicio de sesión, debajo del botón «Entrar», verás a qué
   servidor está conectada.

   ![Inicio de sesión con la dirección del servidor debajo](../capturas/introduccion/01-login-conectado.jpg)

2. Entra con tu correo y tu contraseña, como siempre.

3. Solo si sale «No se encuentra el servidor de amaSón»: pulsa «Revisar la conexión» y después
   «Buscar el servidor otra vez». Si sigue sin encontrarlo, pide la dirección a quien administra el
   servidor (la que muestra su ventana, por ejemplo `http://192.168.1.20:8080`), escríbela en
   «O escribe la dirección a mano» y pulsa «Usar esta dirección».

   ![Pantalla Servidor](../capturas/introduccion/02-servidor-conectado.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «No se encuentra el servidor de amaSón» | El servidor está apagado o no estás en su misma red | Conéctate a la misma red (wifi o punto de acceso) que el equipo del servidor, pide que lo arranquen y pulsa «Buscar el servidor otra vez» |
| «En … no responde ningún servidor de amaSón» | La dirección escrita no es correcta o el servidor está apagado | Comprueba la dirección; la IP del servidor puede cambiar si cambia de red |
| «Tu sesión ha caducado» | Han pasado 30 días o se ha cerrado la sesión desde otro sitio | Vuelve a entrar |

## Preguntas frecuentes

**¿Tengo que escribir la dirección cada vez?** No. La aplicación la busca sola cada vez que se abre.
La dirección escrita a mano se usa primero hasta que pulses «Buscar el servidor otra vez».

**¿Y si el servidor cambia de red?** Por ejemplo, si se usa el punto de acceso de un móvil y,
cuando no está, el de otro. No pasa nada: si la dirección de siempre no responde, la aplicación de
escritorio y la de Android buscan el servidor en la red en la que estés (tarda unos segundos). Solo
tienes que estar conectado a la misma red que el equipo del servidor. En la web, escribe la
dirección nueva a mano.

**¿Funciona fuera de la oficina?** No. Por requisito del cliente, la aplicación solo funciona en la
red local de la empresa, sin servicios en la nube (RNF-18).

**¿Y si la red de la oficina no deja que los equipos se vean entre sí?** El equipo del servidor
puede crear su propia wifi con la «Zona con cobertura inalámbrica móvil» de Windows; conéctate a
esa wifi y usa la dirección que muestre la ventana del servidor.

**¿Cómo instalo la aplicación de escritorio?** Una sola vez: abre en el navegador
`http://<dirección del servidor>/api/v1/app/escritorio/instalador` (por ejemplo,
`http://192.168.1.20:8080/api/v1/app/escritorio/instalador`), o usa
`ejecutables\escritorio\amaSon-escritorio-instalador.exe` del repositorio, y ejecútalo. No pide
permiso de administrador. Si Windows avisa de que el programa no está firmado, pulsa «Más
información» y «Ejecutar de todas formas».

**¿Cómo hago que este equipo sea el servidor?** Solo en un equipo de la red, una vez. Abre la
aplicación de escritorio, pulsa «Revisar la conexión» (o el enlace del servidor bajo «Entrar») y,
en «Este equipo como servidor», escribe la carpeta que tiene el fichero `.env` del servidor (por
ejemplo, `C:\amaSon\backend`) y pulsa «Este equipo es el servidor». Windows pide permiso de
administrador para abrir el servidor a la red local: acéptalo. Desde entonces, al abrir la
aplicación en ese equipo se arranca el servidor, y sigue en marcha aunque cierres la aplicación.
Si algo falla, el aviso dice dónde está su registro (`datos\servidor.log` en esa carpeta).
**[PROVISIONAL · PI-72]** (ADR-0021).

**¿Tengo que instalar las versiones nuevas?** No. Al abrirse, la aplicación de escritorio pregunta al
servidor si hay una versión nueva, como cualquier otro programa. Si la hay, sale «Actualizando amaSón»,
se instala sola y la aplicación se vuelve a abrir ya actualizada en unos segundos. Solo lo comprueba
al abrirla: mientras trabajas no te interrumpe. Si la actualización falla, pulsa «Seguir con esta
versión» y avisa a quien lleve el servidor. La aplicación de Android y la web no se actualizan solas. **[PROVISIONAL ·
PI-72]** (ADR-0019).
