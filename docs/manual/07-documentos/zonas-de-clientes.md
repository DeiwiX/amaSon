---
id: documentos.zonas-clientes
titulo: Documentos de cada cliente («Mis documentos»)
roles: [CLIENTE, SUPERADMIN, ADMIN, ADMINISTRATIVO, VENTAS]
requisitos: [RF-150, RN-28, RF-149, RF-142, PI-66, RNF-05, RNF-08]
pi_abiertos: [PI-112]
pantallas: [mis_documentos, documentos.zonas]
estado: borrador
version_erp: "2026-12-21"
---

# Documentos de cada cliente («Mis documentos»)

**Para qué sirve.** Cada cliente o empresa tiene su propia carpeta de documentos con dos partes y,
desde su primera compra, una tercera con sus facturas:

| Parte | Quién la ve | Para qué |
|---|---|---|
| Privada | Solo amaSón | Lo que amaSón guarda del cliente y el cliente no debe ver |
| Pública | amaSón y el cliente | El cliente sube aquí sus archivos (por ejemplo, una factura escaneada) y ve solo los que ha subido él |
| Facturas | amaSón y el cliente | La aplicación guarda aquí la factura en PDF de cada pedido del cliente. El cliente las ve y las descarga, pero no las cambia ni las borra |

Lo que amaSón deje en la parte pública no lo ve el cliente: solo ve lo suyo. Las facturas son la
excepción: las ve aunque no las haya subido él.

## Si eres cliente

**Antes de empezar.** Necesitas tu cuenta de cliente (la da de alta administración). Entra y abre
«Mis documentos» en el menú.

**Tus facturas.** Arriba del todo está **Facturas**. La carpeta se crea sola la primera vez que
compras y, desde entonces, cada factura de tus pedidos aparece ahí en PDF, de la más reciente a la
más antigua (también las que se emiten a fin de mes si pagas a periodo vencido y las
rectificativas). Pulsa su nombre o el ojo para verla dentro de la aplicación, o la flecha para
descargarla. Las facturas no se pueden cambiar ni borrar; si ves un error, avisa a amaSón.

Para subir tus propios archivos:

1. En **Subir un archivo**, elige el fichero. El nombre se rellena solo; puedes cambiarlo.
2. Si amaSón te ha preparado carpetas (por ejemplo, «Facturas»), elige en cuál va.
3. Pulsa **Subir**. Si ya tenías un archivo con ese nombre, al nuevo se le añade un número, por
   ejemplo «Factura (2).pdf».

En **Lo que has subido** ves tus archivos, del más reciente al más antiguo. Para **verlo sin
descargarlo**, pulsa su nombre o el ojo: se abre dentro de la aplicación (imágenes, PDF, Word,
Excel, CSV y texto), igual que en «Documentos», pero solo para leer. Durante los **30
minutos** siguientes a la subida puedes:

- cambiarle el nombre (lápiz),
- sustituirlo por otro fichero (flechas; queda como versión nueva),
- borrarlo (papelera).

Cada archivo dice cuántos minutos te quedan. Pasado ese plazo solo puedes verlo y descargarlo: para
cambiarlo o borrarlo, **pídeselo a un responsable de amaSón** (RN-28). Lo que borras no se pierde:
va a la papelera de amaSón (RNF-08).

## Si trabajas en amaSón

Las carpetas de los clientes están en «Documentos», dentro de **Clientes y empresas**, una por
cliente con el nombre y su código («Laura Ejemplo (CLI-000001)»), y dentro **Privada**,
**Pública** y, si ya ha comprado, **Facturas**. Llevan una etiqueta de color para reconocerlas.

- La carpeta de un cliente se crea sola la primera vez que el cliente entra en «Mis documentos» o
  cuando alguien de amaSón pulsa **Documentos del cliente** en la ficha del cliente.
- Al principio solo las ve administración. Para que otros las vean (por ejemplo, Ventas), dales
  privilegios en «Clientes y empresas» o en la carpeta de un cliente (ver
  [Dar privilegios en una carpeta](privilegios.md)).
- Puedes crear subcarpetas dentro de Pública (el cliente las verá para subir allí) y dentro de
  Privada. Las carpetas Clientes y empresas, la de cada cliente, Privada y Pública no se renombran,
  ni se mueven, ni van a la papelera.
- **Facturas** la crea la aplicación con la primera compra del cliente y guarda en ella el PDF de
  cada factura emitida a su nombre. Las facturas que se emiten después de la compra (fin de mes,
  a mano o rectificativas) se guardan la próxima vez que el cliente abre «Mis documentos». Es una
  copia para el cliente: la de Contabilidad se guarda en Facturación › Facturas al entregarse el
  pedido.
- Lo que el cliente sube aparece en Pública con su nombre; quien tenga privilegio lo cambia o lo
  borra en cualquier momento, también pasados los 30 minutos.

[CAPTURA: «Mis documentos» con un archivo recién subido y los minutos que quedan]
[CAPTURA: «Documentos» › Clientes y empresas › carpeta de un cliente con Privada y Pública]
[CAPTURA: «Mis documentos» con la sección Facturas tras una compra]
