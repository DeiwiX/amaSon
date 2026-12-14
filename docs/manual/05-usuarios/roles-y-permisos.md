---
id: usuarios.roles-y-permisos
titulo: Asignar roles y conceder permisos
roles: [Superadministrador, Administrador, Jefe de departamento]
requisitos: [RF-14, RF-16, RNF-05, RN-17]
pi_abiertos: []
pantallas: [usuarios]
estado: borrador
version_erp: "2026-12-14"
---

# Asignar roles y conceder permisos

**Para qué sirve.** Decide qué puede hacer cada persona en el ERP. Una persona tiene uno o varios
**roles**, cada uno en un departamento (por ejemplo, «Empleado de almacén · Almacén»). Cada rol
lleva una lista de **permisos**. Lo que ve cada persona al entrar (su menú y su panel) sale de la
suma de los permisos de sus roles: un repartidor ve muy poco y un administrador casi todo.

**Antes de empezar.** Entra en **Usuarios y roles**, en el menú de la izquierda (apartado
«Administración»). Lo que puedes cambiar depende de tus propios permisos (§8.1 de los requisitos):

| Quién | Qué puede hacer aquí |
|---|---|
| Superadministrador | Todo, incluido dar el rol de superadministrador y el permiso de gestionar permisos. |
| Administrador | Asignar y retirar cualquier rol menos el de superadministrador, conceder y retirar permisos (salvo el de gestionar permisos y el de parámetros del sistema) y crear roles. |
| Jefe de departamento | Asignar y retirar roles de empleado de **su** departamento. Ve los roles, pero no cambia sus permisos: lo solicita a administración. |

Todos los cambios valen **al instante** y quedan en la auditoría. No se pide confirmación (P-21, P-22).

![Pantalla «Usuarios y roles»: lista de roles con su número de permisos y lista de cuentas](../capturas/usuarios/01-usuarios-y-roles.jpg)

## Dar o quitar un rol a una persona

1. En la tabla **Cuentas**, pulsa «Roles» en la fila de la persona. Si la lista es larga, escribe
   parte de su nombre o su correo en «Filtrar por nombre, correo o rol».
2. Aparece el recuadro «Roles de …» con los roles que tiene ahora.
3. Para darle uno nuevo, elige el **Rol**, el **Departamento** en el que lo tendrá y, si es algo
   temporal (una sustitución, unas prácticas), la fecha **Hasta**. Pulsa «Asignar rol».
4. Para quitarle uno, pulsa «Retirar» junto a ese rol.

   ![Recuadro «Roles de Sergio Pardo Lozano» con un rol que caduca el 31 de enero](../capturas/usuarios/02-roles-de-una-cuenta.jpg)

Cuando llega la fecha de fin, el rol deja de valer solo; no hace falta retirarlo.

## Cambiar los permisos de un rol

1. En la lista **Roles**, pulsa «Editar» en el rol. Se abre el recuadro «Permisos de …», con los
   permisos agrupados por módulo y, a la derecha, sobre qué datos valen.
2. Para quitar uno, pulsa «Retirar».
3. Para dar uno nuevo, elígelo en **Conceder permiso** (los marcados «sensible» son datos de
   RR. HH., DNI y firma o pagos). Indica **Sobre los datos de**:
   - «Su departamento»: solo datos del departamento en el que la persona tiene el rol.
   - «Todos los departamentos»: datos de cualquier departamento.

   Si solo quieres dárselo a quienes tienen el rol en un departamento concreto, elígelo en
   **Solo para quien lo tenga en**. Pulsa «Conceder».

   ![Permisos del rol «Repartidor» con el formulario para conceder uno nuevo](../capturas/usuarios/03-permisos-de-un-rol.jpg)

El cambio afecta a todas las personas con ese rol y el servidor lo aplica desde ese momento. Su
menú se actualiza cuando recargan la página o vuelven a entrar; el tuyo, en cuanto guardas.

![Menú de un repartidor al que se le ha añadido un rol de almacén y el permiso de ver usuarios](../capturas/usuarios/05-vista-repartidor-con-permiso.jpg)

## Crear un rol nuevo

Sirve para las excepciones: en la primera versión no hay permisos sueltos por persona (P-06), así
que una persona con necesidades distintas recibe un rol hecho a medida.

1. En **Roles**, pulsa «Nuevo rol».
2. Escribe el **Código** (mayúsculas sin tilde, cifras y guion bajo, por ejemplo `AUDITOR`), el
   **Nombre** y, si quieres, una descripción. Pulsa «Crear rol».

   ![Formulario de rol nuevo](../capturas/usuarios/04-nuevo-rol.jpg)

3. El rol nace sin permisos y se abre solo para que le concedas los suyos.

Los roles creados a mano se pueden renombrar, **dar de baja** (si nadie lo tiene asignado) y
reactivar después con los permisos que tenían. Los roles de sistema no se renombran ni se dan de
baja, pero sus permisos sí se pueden cambiar.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «No tienes permiso para esta operación (ident.roles_asignar)» | Eres jefe y el rol o el departamento no son los tuyos (P-12). | Pídeselo a administración. |
| «No tienes permiso para esta operación (ident.permisos_gestionar)» | Ese rol (administrador, jefe) o ese permiso solo los da administración o, en algunos casos, solo el superadministrador (P-04, P-07). | Pídeselo a quien corresponda. |
| «Un permiso sensible no entra en el acceso de los jefes a todos los departamentos» | Los datos sensibles quedan fuera del acceso transversal de los jefes (P-05). | Concédelo con «Su departamento». |
| «El usuario ya tiene ese rol en ese departamento» | No hace falta asignarlo otra vez. | Si querías cambiar la fecha de fin, retíralo y asígnalo de nuevo. |
| «El rol lo tienen asignado N usuarios» al darlo de baja | Un rol en uso no se puede dar de baja. | Retíraselo antes a esas personas. |
| No aparece el botón «Roles» ni «Editar» | Tu rol no tiene permiso para cambiar roles o permisos. | Es lo esperado; la pantalla solo enseña lo que puedes hacer. |

## Preguntas frecuentes

**¿Ocultar una opción del menú impide que alguien la use?** No basta con eso y no es lo que la
protege: el servidor comprueba el permiso en cada operación (RNF-05). El menú solo evita enseñar
lo que la persona no puede usar.

**¿Puedo darle un permiso a una sola persona?** No en esta versión (P-06). Crea un rol para ese
caso y asígnaselo.
