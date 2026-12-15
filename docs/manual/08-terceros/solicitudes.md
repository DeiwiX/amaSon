---
id: terceros.solicitudes
titulo: Revisar las solicitudes de colaboración
roles: [Administrador, Jefe de departamento, Superadministrador]
requisitos: [RF-98, RF-95, RF-96, RN-13, RN-16, RN-19, RN-20, PI-89, PI-114]
pi_abiertos: []
pantallas: [solicitudes]
estado: borrador
version_erp: "2026-12-15"
---

# Revisar las solicitudes de colaboración

**Para qué sirve.** Cuando alguien que todavía no colabora con amaSón escribe a cualquier trabajador,
su correo **no se entrega**: entra como **solicitud de colaboración** (RF-98). Aquí también llegan
las peticiones de alta de empresas, proveedores y comercios que quieren ser punto de recogida. Desde
esta pantalla se lee lo que escribieron, se les contesta y se decide si se aceptan o no. Una vez
aceptada, esa empresa es un **colaborador validado** y cualquier trabajador puede escribirle desde el
correo (RF-95).

**Antes de empezar.** Entra en **Solicitudes**, en el menú de la izquierda (apartado «Gestión»).
Solo la ven administración, los jefes de departamento y el superadministrador (PI-89). Si solo tienes
permiso para verlas, no aparecen los botones de responder, aceptar y rechazar.

![Lista de solicitudes pendientes](../capturas/solicitudes/01-lista.jpg)

## Buscar una solicitud

1. Por defecto salen las **Pendientes**, la más reciente arriba. Con el desplegable de la derecha
   puedes ver las **Aceptadas**, las **Rechazadas** o **Todas**.
2. Escribe en el buscador parte del nombre, del correo o del asunto.
3. La columna **Origen** dice si llegó por **Correo** (escribió a un trabajador) o por el
   **Formulario** de alta.

## Leer y responder

1. Pulsa «Abrir». Arriba ves quién escribe, a qué trabajador escribió y cuándo; debajo, la
   **conversación** con todo lo que ha escrito y lo que se le ha contestado.
2. Para pedirle algo (por ejemplo, su CIF), escribe en «Responder a…» y pulsa «Enviar respuesta».
   **Le llega por correo**, desde tu buzón (la copia queda en tus «Enviados»). Si contesta, su
   respuesta vuelve a esta misma solicitud.

   ![Solicitud abierta con la conversación y la respuesta escrita](../capturas/solicitudes/02-solicitud.jpg)

## Aceptar

1. Pulsa «Aceptar».
2. Elige cómo se da de alta: **Empresa cliente**, **Proveedor** o, si tienes permiso de puntos de
   recogida, **Punto de recogida** (en ese caso indica también cuántos paquetes puede guardar).
3. Revisa la razón social, escribe su **CIF** (o DNI/NIE si es autónomo), el teléfono y la dirección.
   El correo de la ficha es el mismo con el que escribió.
4. Pulsa «Aceptar y dar de alta». Se crea su ficha (en **Clientes**, **Proveedores** o puntos de
   recogida) y se le avisa por correo.

   ![Formulario para aceptar la solicitud como proveedor](../capturas/solicitudes/03-aceptar.jpg)

5. Desde ese momento ya se le puede escribir. El botón «Escribirle un correo» abre el correo con su
   dirección ya puesta; también puedes escribirla tú en «Para» desde «Redactar».

   ![Solicitud aceptada con el botón «Escribirle un correo»](../capturas/solicitudes/04-aceptada.jpg)

   ![Correo nuevo con la dirección del colaborador ya puesta](../capturas/solicitudes/05-escribirle.jpg)

## Rechazar

1. Pulsa «Rechazar», escribe el **motivo** (es obligatorio) y pulsa «Confirmar el rechazo».
2. Se le avisa por correo con el motivo. Si vuelve a escribir más adelante, se abre una solicitud nueva.

Aceptar o rechazar siempre lo decide una persona: la aplicación no lo hace sola (RN-16).

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Documento fiscal: debe ser un DNI, NIE o CIF válido…» | La letra o el dígito de control no cuadran | Revisa el documento; los espacios y guiones dan igual |
| «Teléfono: la solicitud no trae teléfono: indícalo» | Escribió sin dar teléfono | Pídeselo respondiendo y escríbelo al aceptar |
| «ya existe un proveedor con ese correo» (o «un cliente») | Ya hay una ficha con esa dirección | Búscala en **Proveedores** o **Clientes**: ya es colaborador |
| «la solicitud ya está resuelta» | Otra persona la ha aceptado o rechazado mientras tanto | Cierra y vuelve a abrir la solicitud |
| «… no es un trabajador de amaSón ni un colaborador validado» al escribirle | Aún no se ha aceptado su solicitud | Acéptala antes, o contéstale desde la propia solicitud |

## Preguntas frecuentes

**¿Por qué me llega también un correo «[Solicitud nº N]» a la bandeja de entrada?** Es una copia
para que los rangos superiores se enteren al momento (RN-20). Lo que se hace con ella se hace aquí, en
**Solicitudes**.

**¿Desde qué dirección le llega mi respuesta?** Desde tu buzón (si el correo sale por la cuenta real
de amaSón, desde esa cuenta, con tu dirección para responder). Si contesta mientras la solicitud está
pendiente, su respuesta se añade a la conversación; si ya está aceptada, le llega a tu bandeja.
