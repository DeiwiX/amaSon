---
id: rrhh.plantilla
titulo: Gestionar la plantilla, los horarios y las ausencias
roles: [Superadministrador, Administrador, Jefe de departamento (solo horarios y calendario de su departamento)]
requisitos: [RF-04, RF-118, PI-101, PI-03, RNF-05, RNF-08]
pi_abiertos: [PI-112]
pantallas: [plantilla, ficha]
estado: provisional
version_erp: "2026-12-18"
---

# Gestionar la plantilla, los horarios y las ausencias

**Para qué sirve.** Tener en un sitio la **ficha de cada empleado** (datos personales, puesto,
departamento y si reparte), su **horario semanal**, sus **vacaciones y ausencias**, un **calendario**
del mes para ver quién falta y sus **contratos y nóminas**.

> **Provisional (PI-112).** Los datos de RR. HH. están pendientes de validación legal. Hasta entonces
> la aplicación se prueba **solo con datos ficticios**: no metas datos de personas reales.

**Antes de empezar.** Entra en **Plantilla** (apartado «Administración» del menú). Lo que ves depende
de tu rol:

| Quién | Qué puede hacer |
|---|---|
| Superadministrador y administrador | Todo: fichas, horarios, ausencias, calendario y documentos |
| Jefe de departamento | Ver y cambiar los **horarios** de su departamento y ver su **calendario** |

Las fichas y las ausencias son datos **sensibles**: cada ficha que abres y cada documento que
descargas quedan apuntados en la [auditoría](../05-usuarios/auditoria.md).

![Pantalla «Plantilla», pestaña «Empleados»](../capturas/rrhh/01-plantilla.jpg)

## Buscar a una persona

En la pestaña **Empleados**, escribe en el buscador parte del nombre, el código (`EMP-000003`), el
correo o el DNI. Filtra por estado («De alta», «De baja», «Todos»), por departamento o marca
«Solo repartidores».

## Ver y modificar una ficha

1. Pulsa «Ficha» en la fila de la persona. Arriba se abre su ficha con sus datos, su puesto y sus
   **contratos y nóminas**.

   ![Ficha de un empleado con sus documentos](../capturas/rrhh/02-ficha.jpg)

2. Pulsa «Modificar», cambia lo que haga falta y pulsa «Guardar cambios».

También llegas a la ficha de una persona desde su cuenta, en **Usuarios y roles** («Cuenta» →
«Abrir y editar su ficha»), y a la tuya desde **Mi ficha** («Editar mis datos»).

**Dar de baja** conserva la ficha, su horario y sus documentos, y se puede **reactivar**. Solo se puede
**eliminar** una ficha que ya está de baja y no tiene documentos archivados (RNF-08).

## Dar de alta a una persona

Lo normal es crear la ficha **a la vez que su cuenta**, en «Usuarios y roles» → «Nueva cuenta»
(ficha [Dar de alta, de baja y gestionar las cuentas](../05-usuarios/alta-y-baja-de-cuentas.md)).
Desde aquí se da de alta a quien no tiene cuenta o a quien se le creó la cuenta sin ficha:

1. Pulsa «Nueva ficha».
2. Rellena nombre, apellidos, **DNI o NIE** (se comprueba la letra), correo corporativo, teléfono,
   departamento y domicilio. Sector y puesto son opcionales.
3. Si la persona **reparte**, marca «Es repartidor» y escribe su **permiso de conducir** («B»,
   «B, C1»): sin él no se puede guardar.
4. Si ya tiene cuenta para entrar en la aplicación, elígela en «Cuenta con la que entra»: se rellenan
   solos el nombre, los apellidos, el correo y el departamento, y verá su [ficha propia](mi-ficha.md).
5. Pulsa «Crear la ficha». La aplicación le da un código `EMP-…`.

   ![Formulario de alta](../capturas/rrhh/03-alta.jpg)

## Archivar un contrato o una nómina

En la ficha, abajo, elige el **tipo** (contrato, nómina u otro); para una nómina, el **mes**. Pulsa
«Elegir y archivar…» y elige el fichero. Queda guardado en la gestión documental, en la carpeta de
Administración, y se descarga con «Descargar».

## Cambiar un horario

1. Pestaña **Horarios**: cada fila es una persona con su horario de hoy y las horas a la semana.
2. Pulsa «Cambiar». Elige **desde** qué día vale el horario nuevo (hoy o más adelante: los días
   anteriores conservan el suyo).
3. Para cada día, pon la hora de entrada y de salida. «Tramo» añade otro tramo el mismo día (horario
   partido); un día sin tramos es libre. «Copiar el lunes a martes–viernes» ahorra escribir.
4. Pulsa «Guardar el horario».

   ![Editor del horario semanal](../capturas/rrhh/04-horario.jpg)

## Aprobar o registrar vacaciones y ausencias

La pestaña **Ausencias** abre con las **pendientes de aprobar**: las que han pedido los propios
empleados desde [Mi ficha](mi-ficha.md). Pulsa «Aprobar» o «Rechazar»; a la persona le llega un aviso.

![Solicitudes pendientes de aprobar](../capturas/rrhh/05-ausencias.jpg)

Para apuntar una baja médica u otra ausencia que no ha pedido nadie, pulsa «Registrar una ausencia»,
elige la persona, el tipo y las fechas. Lo que registra administración queda **aprobado**. «Anular»
borra una ausencia ya resuelta.

## Ver quién falta este mes

La pestaña **Calendario** pinta, por persona y día, las vacaciones (naranja) y las demás ausencias
(azul) aprobadas. **No dice el motivo** de una ausencia, solo que la persona no está. Las flechas
cambian de mes; los fines de semana salen sombreados.

![Calendario del mes](../capturas/rrhh/06-calendario.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «DNI o NIE: debe ser un DNI o NIE con su letra correcta» | La letra no corresponde al número | Revisa el documento |
| «Permiso de conducir: un repartidor necesita el permiso de conducir» | Has marcado «Es repartidor» sin permiso | Escribe las clases, por ejemplo «B» |
| «ya hay una ficha con ese documento de identidad» | Esa persona ya tiene ficha (quizá de baja) | Búscala con «Todos» y reactívala |
| «ya hay otra ausencia en esas fechas» | Se solapa con otra pendiente o aprobada | Cambia las fechas o anula la otra |
| «la solicitud ya está resuelta» | Otra persona la aprobó o rechazó antes | Actualiza la pantalla |
| «la ficha tiene documentos archivados y no se puede eliminar» | Los documentos no se pierden (RNF-08) | Déjala de baja |

## Preguntas frecuentes

**¿Cuántos días de vacaciones le quedan a alguien?** De momento la aplicación cuenta los días
laborables de cada ausencia y los aprobados en el año, pero no el saldo: el número de días que
corresponden por convenio está pendiente de PI-112.

**¿Los festivos cuentan?** Aún no: los días laborables son de lunes a viernes.
