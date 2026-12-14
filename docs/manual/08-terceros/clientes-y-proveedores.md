---
id: terceros.clientes-y-proveedores
titulo: Dar de alta y gestionar clientes y proveedores
roles: [Administrador, Administrativo, Jefe de departamento, Empleado de ventas, Empleado de compras]
requisitos: [RF-03, RF-112, RF-114, RNF-01, RNF-05]
pi_abiertos: []
pantallas: [clientes, proveedores]
estado: borrador
version_erp: "2026-12-14"
---

# Dar de alta y gestionar clientes y proveedores

**Para qué sirve.** Llevar la ficha de cada **cliente** (quien compra o contrata envíos) y de cada
**proveedor** (quien nos sirve la mercancía en la distribución por dropshipping). Las dos pantallas
funcionan igual: una lista que se filtra como en Excel y, al pulsar en una fila, su ficha.

**Antes de empezar.** Entra en **Clientes** o en **Proveedores**, en el menú de la izquierda (apartado
«Gestión»). Lo que puedes hacer depende de tus permisos (matriz de permisos):

| Quién | Clientes | Proveedores |
|---|---|---|
| Administrador | Todo | Todo |
| Administrativo | Ver, dar de alta, modificar y dar de baja | Ver |
| Jefe de departamento | Ver; el resto, en su departamento | Ver; el resto, en su departamento |
| Empleado de ventas | Ver, dar de alta, modificar y dar de baja | — |
| Empleado de compras | — | Ver, dar de alta, modificar y dar de baja |

Contabilidad y logística también pueden consultar los clientes, y almacén los proveedores. Si no
tienes un permiso, su botón no aparece.

![Lista de clientes con el buscador y los filtros de estado y clase](../capturas/terceros/01-lista-de-clientes.jpg)

## Buscar un cliente o un proveedor

1. Escribe en el buscador parte del nombre, el código (`CLI-…`, `PRV-…`), el correo o el documento.
   La lista se actualiza sola.
2. Combina los filtros de la derecha: **De alta**, **De baja** o **Todos** y, en clientes,
   **Particulares** o **Empresas** (RF-114).

## Dar de alta un cliente

1. Pulsa «Nuevo cliente».
2. Elige si es **Particular** o **Empresa**. Una empresa no lleva apellidos y su nombre es la razón social.
3. Rellena el nombre, el **DNI, NIE o CIF**, el correo, el teléfono y la **dirección de facturación**.
4. Marca qué contrata: **Compra en la distribución**, **Contrata envíos** o las dos.
5. Pulsa «Dar de alta». El sistema le da un código (`CLI-000005`) y abre su ficha.

   ![Formulario «Nuevo cliente» relleno](../capturas/terceros/02-nuevo-cliente.jpg)

   ![Ficha del cliente recién dado de alta, con su código](../capturas/terceros/03-ficha-del-cliente.jpg)

Un proveedor se da de alta igual desde **Proveedores** › «Nuevo proveedor», con su razón social,
su CIF (o DNI/NIE si es autónomo), su domicilio y, si quieres, sus **condiciones comerciales**
(plazos de pago, portes…).

![Ficha de un proveedor con sus condiciones comerciales](../capturas/terceros/05-ficha-de-proveedor.jpg)

## Cambiar los datos

1. Abre la ficha con «Ficha» y pulsa «Modificar».
2. Cambia lo que haga falta y pulsa «Guardar cambios». Solo se guarda lo que has cambiado.

La clase de cliente (particular o empresa) no se puede cambiar: da de baja la ficha y crea otra.

## Dar de baja y reactivar

1. En la ficha, pulsa «Dar de baja», escribe el motivo si quieres y pulsa «Confirmar la baja».
2. La ficha **no se borra**: deja de salir en la lista «De alta» y en los buscadores (por ejemplo, al
   hacer un pedido), pero se conserva con su historial. Para verla, elige **De baja**.
3. Para deshacerlo, abre la ficha y pulsa «Reactivar».

   ![Recuadro para dar de baja con el motivo](../capturas/terceros/04-dar-de-baja.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Documento fiscal: debe ser un DNI, NIE o CIF válido…» | La letra o el dígito de control no cuadran | Revisa el documento; los espacios y guiones dan igual |
| «ya existe un cliente con ese documento fiscal» (o «con ese correo») | Ya hay una ficha con ese dato, quizá de baja | Busca con **Todos** y reactívala en vez de crear otra |
| «Teléfono: debe tener 9 dígitos, o prefijo internacional con +» | Formato de teléfono no válido | Escribe 9 cifras o `+` y el prefijo |
| «Código postal: en España tiene 5 dígitos» | Código postal incompleto | Escribe las 5 cifras; para otro país, cambia «País» (`PT`, `FR`…) |
| «No tienes permiso para esta acción» | Tu rol no tiene ese permiso | Pídelo a administración |

## Preguntas frecuentes

**¿Puedo borrar un cliente del todo?** Todavía no: la eliminación definitiva llegará más adelante y
solo podrán hacerla administración y los jefes (P-08). Mientras, se da de baja.

**¿Dónde están las condiciones de pago de un cliente?** Aún no están en la aplicación.
