---
id: usuarios.configuracion
titulo: Cambiar los parámetros del sistema
roles: [Superadministrador]
requisitos: [RNF-05, RF-106, RNF-13, RNF-16, PI-93, PI-94, PI-100]
pi_abiertos: [PI-112, PI-113]
pantallas: [configuracion]
estado: provisional
version_erp: "2026-12-17"
---

# Cambiar los parámetros del sistema

**Para qué sirve.** Ajustar los valores con los que trabaja la aplicación sin pedir una versión
nueva: cuántos días se puede recuperar un documento de la papelera, a partir de cuántas unidades se
avisa de que queda poco de un artículo, cuántos días guarda un punto de recogida un paquete, etc.
Un cambio vale **desde ese momento** y queda en la auditoría con el valor anterior y el nuevo.

**Antes de empezar.** Solo lo puede hacer el **superadministrador**: el administrador no cambia los
parámetros del sistema (regla 7 de los permisos, P-07). A los demás no les sale la opción.

## Pasos

1. En el menú, en **Administración**, pulsa «Configuración». Los parámetros salen agrupados por
   módulo. En cada fila tienes qué es, su nombre técnico en pequeño, el valor y cuándo se cambió por
   última vez («Valor inicial» si nunca se ha tocado).

   ![Pantalla de configuración con los parámetros agrupados](../capturas/configuracion/01-configuracion.jpg)

2. Escribe el valor nuevo en su casilla, como en una hoja de Excel. La fila se marca y se activa
   «Guardar». Si te equivocas, «Deshacer» vuelve al valor que había.

   ![Un valor cambiado, con Guardar y Deshacer](../capturas/configuracion/02-cambiar-valor.jpg)

3. Pulsa «Guardar» (o Intro). Arriba sale «Guardado. Vale desde ahora.» y la fila enseña el valor tal
   como lo ha guardado el servidor y la hora del cambio.

Con «Buscar» puedes filtrar por el nombre o por el nombre técnico del parámetro.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| Un mensaje en rojo bajo la casilla, por ejemplo «Debe ser un número con punto decimal» | El valor no es del tipo que pide el parámetro | Corrígelo. Los decimales se pueden escribir con coma: la aplicación la cambia por punto |
| La moneda y el idioma salen en gris, sin «Guardar» | Están bloqueados **[PROVISIONAL · PI-113]**: la primera versión va en español y en euros | Nada: se podrán cambiar cuando se decida qué idiomas y monedas habrá |
| «No tienes permiso para esta acción» | Tu cuenta no es de superadministrador | Pide el cambio a un superadministrador |

![Mensaje de un valor no válido](../capturas/configuracion/03-valor-no-valido.jpg)

## Preguntas frecuentes

**¿Puedo crear o borrar parámetros?** No. Cada módulo trae los suyos; aquí solo se cambia su valor.

**¿Cuánto puedo bajar el plazo de devolución del Marketplace?** La pantalla no lo limita, pero al
consumidor no se le pueden dar menos de 14 días para desistir. Está pendiente de un asesor legal
**[PROVISIONAL · PI-112]**.

**¿Puede una cuenta estar abierta en dos equipos a la vez?** No (RF-151). En el grupo «Acceso»,
«ident.sesion_unica» enciende o apaga la regla y «ident.sesion_minutos_inactividad» dice tras cuántos
minutos sin uso se da por abandonada una sesión (5 de entrada, **[PROPUESTA]**). Los programas de
correo y de archivos de la misma persona no cuentan.

**¿Dónde veo quién cambió un parámetro?** En «Auditoría», con el objeto «Parámetro».
