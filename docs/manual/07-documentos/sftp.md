---
id: documentos.sftp
titulo: Subir y bajar documentos con un programa de SFTP
roles: [SUPERADMIN, ADMIN, ADMINISTRATIVO, JEFE_DEPTO, COMPRAS, VENTAS, CONTABILIDAD, LOGISTICA, ALMACEN]
requisitos: [RF-141, RF-149, RNF-17, RNF-18, RF-02, RF-16, RF-102, RNF-08]
pi_abiertos: [PI-112]
pantallas: []
estado: provisional
version_erp: "2026-12-21"
---

# Subir y bajar documentos con un programa de SFTP

**Para qué sirve.** Para pasar muchos ficheros de golpe entre tu ordenador y la gestión
documental de amaSón, arrastrándolos como si fuera una carpeta más (por ejemplo, con FileZilla o
WinSCP). Ves y puedes tocar lo mismo que en la aplicación: ni más ni menos.

**Antes de empezar.** Necesitas:

- Tu correo corporativo y tu contraseña de amaSón. Si es la primera vez que entras, cambia antes la
  contraseña en la aplicación: con la contraseña inicial el programa no te deja entrar.
- Estar en la **red local** de la empresa (cable o wifi): el SFTP no se abre a Internet (RNF-18).
- Los datos de conexión que te dé el administrador: **servidor** (la IP o el nombre del equipo del
  servidor, por ejemplo `192.168.1.20`; la muestra su ventana al arrancar), **puerto** (por defecto
  2222) y protocolo **SFTP**. No uses «FTP» a secas: no está disponible porque enviaría tu
  contraseña sin cifrar.

## Pasos

1. Abre tu programa de SFTP y crea una conexión nueva con el protocolo «SFTP», el servidor y el
   puerto que te han dado.
2. En «Usuario» escribe tu correo corporativo y en «Contraseña», tu contraseña de amaSón.
3. La primera vez, el programa te pregunta si te fías de la «clave del servidor». Comprueba con el
   administrador que la huella coincide y acéptala.
4. Verás las carpetas en las que tienes privilegio, las mismas que en la pantalla «Documentos».
   Arriba del todo salen agrupadas por departamento (una carpeta por cada código, como `VENT`);
   las que no son de ningún departamento, como «Clientes y empresas», salen ahí mismo, junto a
   los departamentos. Dentro están las mismas carpetas que en la aplicación.
5. Para **bajar** un documento, arrástralo a tu ordenador. Siempre te llevas la última versión.
6. Para **subir** un documento, arrástralo a una carpeta. Si ya hay uno con el mismo nombre, no se
   pierde: se guarda como **versión nueva** del mismo documento.
7. En la columna **«Propietario»** (en WinSCP; con `ls -l`, la tercera columna) ves de quién es cada
   documento: el nombre de su cuenta sin `@amason.es`. Solo su propietario, quien gestiona la carpeta
   y administración lo renombran, lo mueven o lo borran.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Acceso denegado» al conectar | Contraseña incorrecta, cuenta bloqueada o contraseña inicial sin cambiar | Entra en la aplicación y cambia la contraseña; si sigue fallando, avisa al administrador |
| «Permiso denegado» al subir o crear | En esa carpeta solo puedes leer | Pide el privilegio «Escribir» a quien la gestiona o al administrador |
| «Permiso denegado» al renombrar, mover o borrar un documento | Es de otra persona (mira «Propietario») y solo tienes «Escribir» | Pídeselo a su propietario, a quien gestiona la carpeta o a administración |
| No ves una carpeta o un documento | No tienes privilegio en ella o es un documento sensible | Es normal: pídeselo a quien la gestiona |
| «No se puede conectar» o «tiempo agotado» | No estás en la red de la oficina o el servidor está apagado | Conéctate a la red local y comprueba con el administrador que el servidor está en marcha |
| «Fallo» al subir un fichero muy grande | Pasa de 100 MiB | Divide el fichero o pide ayuda al administrador |

## Preguntas frecuentes

**¿Si borro un documento desde el programa, se pierde?** No. Va a la papelera de la gestión
documental y se puede recuperar desde la aplicación.

**¿Puedo borrar, renombrar o mover un documento que subió otra persona?** Solo si **gestionas** la
carpeta o eres de administración. Con «escribir» haces eso solo con los tuyos (de los que eres
propietario); si lo intentas con uno ajeno, el programa da un error de permiso y el intento queda en
la auditoría. Sí puedes subir una versión nueva encima. Igual que en la aplicación.

**¿Puedo cambiar el nombre o moverlo a otra carpeta?** Un documento tuyo, si puedes escribir en su
carpeta y en la de destino; una carpeta, si la gestionas. Igual que en la aplicación. Queda anotado
en el historial.

**¿Puedo crear carpetas?** Sí, dentro de una carpeta en la que puedes escribir. Las carpetas
principales solo las crea administración.
