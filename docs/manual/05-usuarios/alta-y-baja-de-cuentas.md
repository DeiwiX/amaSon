---
id: usuarios.alta-y-baja-de-cuentas
titulo: Dar de alta, de baja y gestionar las cuentas del personal
roles: [Superadministrador, Administrador, Jefe de departamento]
requisitos: [RF-04, RF-14, RF-95, RNF-05]
pi_abiertos: []
pantallas: [usuarios]
estado: borrador
version_erp: "2026-12-21"
---

# Dar de alta, de baja y gestionar las cuentas del personal

**Para qué sirve.** Crear la cuenta con la que un empleado nuevo (o un comercio colaborador) entra en
el ERP, cambiar su nombre o su correo, darle una contraseña nueva si la ha olvidado y darle de baja
cuando se va. Con la cuenta de un empleado se crea a la vez su **ficha de empleado** de RR. HH.
(RF-04), para que le salga «Mi ficha» al entrar, y su **buzón de correo** (RF-95). Los **clientes** no se dan de alta aquí: piden el
alta y se acepta desde «Solicitudes» (PI-68).

**Antes de empezar.** Entra en **Usuarios y roles** (apartado «Administración»). Según tu rol (§8.1 de
los requisitos, regla 12):

| Quién | Qué puede hacer con las cuentas |
|---|---|
| Superadministrador | Todo, también con otros superadministradores. |
| Administrador | Dar de alta con cualquier rol menos el de superadministrador, cambiar datos, restablecer contraseñas, dar de baja, reactivar y eliminar. |
| Jefe de departamento | Dar de alta en **su** departamento y solo con roles de empleado, y cambiar los datos de su gente. Las bajas las pide a administración. |

## Dar de alta una cuenta

1. En **Cuentas**, pulsa «Nueva cuenta».
2. Escribe el **nombre y apellidos** y el **correo con el que entrará** (el corporativo, `nombre.apellido@amason.es`).
3. Elige la **clase de cuenta** (Empleado o Comercio colaborador), el **rol inicial** y el **departamento**.
4. La **contraseña inicial** se genera sola; pulsa «Otra» si quieres otra distinta.
5. Si es un empleado y tienes permiso para crear fichas (administración), deja marcado **«Crear también
   su ficha de empleado»** y escribe su **DNI o NIE**, su **teléfono** y su **domicilio** (el puesto es
   opcional; si reparte, marca «Es repartidor» y escribe su permiso de conducir). El nombre, el
   apellido, el correo y el departamento se copian solos de la cuenta, así que el nombre tiene que
   llevar al menos un apellido y hay que elegir departamento. Si no quieres crearla todavía, desmárcalo.
6. Si es un empleado y eres administración, deja marcado **«Crear ya su buzón de correo»**: su
   buzón queda listo con la dirección con la que entrará, sin esperar a que lo abra por primera vez.
   Si lo desmarcas, se crea solo la primera vez que abra el correo, o lo creas después desde «Cuenta».
   Un jefe de departamento no ve esta casilla: el buzón de sus altas se crea al abrirlo.
7. Pulsa «Dar de alta».

   ![Formulario «Nueva cuenta» con la ficha de empleado](../capturas/usuarios/06-nueva-cuenta.jpg)

8. Aparecen el correo, la contraseña inicial, el código de su ficha (`EMP-…`) y su buzón de correo. **Dáselos a la
   persona en mano o por teléfono**, no por correo. Al entrar por primera vez tendrá que poner una
   contraseña suya.

Si la cuenta se crea pero la ficha no (por ejemplo, porque la letra del DNI no cuadra), la cuenta se
queda creada: corrige el dato marcado en rojo y pulsa «Crear la ficha», o «Seguir sin ficha» para
crearla más tarde desde la cuenta o desde [Plantilla](../11-rrhh/plantilla.md).

   ![Cuenta creada, con el correo y la contraseña inicial](../capturas/usuarios/07-cuenta-creada.jpg)

Si la persona necesita más roles o trabaja en varios departamentos, añádeselos con «Roles» (ficha
[Asignar roles y conceder permisos](roles-y-permisos.md)).

## Cambiar los datos, la contraseña o dar de baja

Pulsa «Cuenta» en la fila de la persona:

![Recuadro «Cuenta de Sergio Pardo Lozano»](../capturas/usuarios/08-gestionar-una-cuenta.jpg)

- **Datos de acceso**: cambia el nombre o el correo y pulsa «Guardar».
- **Restablecer la contraseña**: genera una nueva al azar y la enseña una vez. Sus sesiones abiertas
  se cierran y tendrá que cambiarla al entrar (PI-69).
- **Dar de baja**: deja de poder entrar al instante y se cierran sus sesiones. La cuenta se conserva;
  «Reactivar» la devuelve.
- **Ficha de empleado**: enseña el código de su ficha de RR. HH. y el botón «Abrir y editar su
  ficha», que lleva a Plantilla con ella abierta. Si no tiene ficha, «Crear su ficha» abre el alta ya
  rellena con su nombre, su correo y su departamento. Solo lo ve quien tiene permiso sobre las fichas.
- **Buzón de correo** (solo administración, cuentas de empleado): «Crear su buzón de correo» lo crea
  si aún no lo tiene; si ya lo tenía, enseña su dirección.
- **Eliminar definitivamente**: solo con la cuenta ya de baja, y pide confirmarlo. Si la persona
  figura en otros registros (correos, pedidos…), el sistema no la borra y la deja de baja. Un buzón
  vacío, sin ningún correo, no lo impide: se quita con la cuenta.

Tu propia cuenta no la puedes dar de baja ni restablecer desde aquí: tu contraseña se cambia en
«Cambiar la contraseña».

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «… (ident.permisos_gestionar)» al dar de alta | Ese rol (administrador, jefe) solo lo da administración | Elige un rol de empleado o pídelo a administración |
| «… (ident.usuarios_crear)» | Estás dando de alta fuera de tu departamento | Elige tu departamento |
| «ya existe un usuario con ese correo» | El correo ya tiene cuenta, quizá de baja | Busca la cuenta y reactívala |
| «La cuenta está creada, pero no su buzón de correo» | La dirección ya es la de un buzón de departamento | Cambia el correo de la cuenta o habla con quien gestiona ese buzón |
| «la contraseña debe tener al menos 10 caracteres» | Contraseña inicial demasiado corta | Pulsa «Otra» |
| «no puede empezar ni acabar en espacio» | La contraseña inicial tiene un espacio al principio o al final, a menudo por copiar y pegar | Bórralo o pulsa «Otra» |
| «La cuenta ya está creada, pero la ficha no se ha podido crear» | La cuenta existe; un dato de la ficha no es válido (DNI, teléfono, código postal…) | Corrige el campo en rojo y pulsa «Crear la ficha» |
| «ya existe un empleado con ese documento de identidad» | Esa persona ya tiene ficha | Pulsa «Seguir sin ficha» y enlaza su ficha a la cuenta desde Plantilla |
| «es el único superadministrador activo» | No puede quedarse el sistema sin superadministrador | Da antes el rol a otra persona |
