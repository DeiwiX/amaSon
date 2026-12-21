---
id: documentos.privilegios
titulo: Dar privilegios en una carpeta
roles: [SUPERADMIN, ADMIN, JEFE_DEPTO]
requisitos: [RF-149, RF-02, RF-16, RNF-05, RF-141, RF-14]
pi_abiertos: []
pantallas: [documentos.privilegios]
estado: borrador
version_erp: "2026-12-21"
---

# Dar privilegios en una carpeta

**Para qué sirve.** Para decidir quién ve cada carpeta de documentos y qué puede hacer en ella: por
ejemplo, que una persona suba y ordene las facturas de un cliente, que otra solo pueda leerlas y que
una tercera ni siquiera sepa que esa carpeta existe.

**Antes de empezar.** Necesitas el privilegio «Gestionar» en la carpeta (el administrador y el
superadministrador lo tienen en todas). Entra en «Documentos» y abre la carpeta.

Hay cuatro niveles. Cada uno incluye lo del anterior:

| Nivel | Qué deja hacer |
|---|---|
| Oculto | Nada: la carpeta no se ve |
| Leer | Ver y descargar los documentos |
| Escribir | Crear subcarpetas y subir documentos y versiones nuevas. Renombrar, mover y mandar a la papelera **solo los tuyos** (de los que eres propietario) |
| Gestionar | Además renombrar, mover y mandar a la papelera documentos de otros, renombrar, mover y mandar carpetas a la papelera, y dar privilegios a otros |

**Propietario.** Cada documento tiene un propietario: al principio, quien lo subió. Lo ves en la ficha
del documento («Propietario»). Si no eres su propietario y solo tienes «Escribir», no te salen los
botones de renombrar ni de mandarlo a la papelera; puedes subir versiones nuevas.

**Cómo se reparten.** Un privilegio vale para la carpeta y para todas las que tiene dentro, hasta que
una de ellas tenga el suyo: manda siempre el más cercano. Se puede dar a **una persona** o a **un
rol** (por ejemplo, «Ventas» en el departamento de Ventas); si una persona tiene uno propio en la
carpeta, cuenta el suyo y no el de su rol. Quien no tiene ningún privilegio en una carpeta ni en las de
arriba no la ve.

## Pasos

1. **Abre el panel.** Con la carpeta abierta, pulsa «Privilegios» en la línea de arriba (junto a
   «Subir documento»). Solo aparece si gestionas la carpeta.

2. **Mira quién tiene acceso.** En «Dados en esta carpeta» ves las personas y los roles con privilegio
   propio aquí. En «Heredados de arriba» ves los que vienen de una carpeta superior y de cuál.

3. **Da un privilegio.** En «Dar o cambiar un privilegio»:
   - En «Para», elige «Un usuario» o «Un rol».
   - Elige la persona (si no te sale la lista, escribe su número de usuario) o el rol y, si quieres,
     el departamento en el que debe tener ese rol («Cualquiera» vale para todos).
   - Elige el nivel. Debajo se explica qué deja hacer.
   - Pulsa «Guardar privilegio». Si esa persona o ese rol ya tenía uno aquí, se cambia.

4. **Cambia un nivel** con el desplegable de su línea en «Dados en esta carpeta»: se guarda al
   momento.

5. **Quita un privilegio** con la «×» de su línea y confirma. Pasa a valer el de la carpeta de arriba,
   si lo hay; si no, esa persona o ese rol deja de ver la carpeta.

6. **Esconde una rama.** Para que alguien que ve la carpeta de arriba no vea esta, dale aquí el nivel
   «Oculto».

## Desde el panel de administración

Administración también puede ver y cambiar los privilegios **de una persona o de un rol en todo el
árbol**, sin ir carpeta por carpeta:

1. Entra en «Usuarios y roles».
2. Para una persona, pulsa «Roles» en su línea; para un rol, pulsa el rol en la lista de roles.
3. Abajo, en «Documentos y FTP», ves cada carpeta en la que tiene privilegio propio, con su ruta
   (por ejemplo «VENT / Ventas / Clientes»). Cambia el nivel con el desplegable o pulsa «Retirar».
4. Para dar uno nuevo, elige la carpeta y el nivel (en un rol, también el departamento si quieres
   limitarlo) y pulsa «Dar privilegio».

Lo que cambies aquí vale al instante en «Documentos» y por SFTP.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| No aparece «Privilegios» | No gestionas esta carpeta | Pídeselo a quien la gestiona o a administración |
| No sale la lista de usuarios | Tu rol no puede consultar usuarios | Escribe el número del usuario (está en «Usuarios», o pídeselo a administración) |
| Alguien sigue viendo la carpeta tras quitarle el privilegio | Le llega otro de su rol o de una carpeta de arriba | Mira «Heredados de arriba» o dale «Oculto» aquí |
| «No tienes permiso para esta acción» | Has perdido el nivel «Gestionar» en la carpeta | Pídeselo a administración |
| Ves un documento pero no puedes renombrarlo ni mandarlo a la papelera | Es de otra persona y solo tienes «Escribir» | Pídeselo a su propietario, a quien gestiona la carpeta o a administración |

## Preguntas frecuentes

**¿Puedo quitarme a mí mismo el privilegio?** Sí, pero dejarás de gestionar la carpeta; solo
administración o quien la gestione podrá devolvértelo.

**¿Queda registrado?** Sí: dar, cambiar y quitar privilegios queda en la auditoría con quién lo hizo
y cuándo.

**¿Vale también por SFTP?** Sí: con el programa de SFTP ves las mismas carpetas y puedes hacer lo
mismo que en la aplicación (ver [Subir y bajar documentos con un programa de SFTP](sftp.md)).
