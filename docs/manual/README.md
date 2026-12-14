# Manual de usuario de amaSón

Manual comprensible de la aplicación (RNF-10, ampliado el 14 dic 2026): recoge **todas las
funcionalidades**, explica **cómo usar cada una** con **capturas de pantalla e imágenes**, y cuenta
**cómo se presentan y gestionan los textos e imágenes** de la aplicación, que se guardan en la base de
datos (RF-139, RF-140). El alcance es «manual completo, totalmente explicado» (PI-84).

Crece con el desarrollo: cada historia que se entrega actualiza su ficha (Definition of Done del
backlog). Con este texto, la subcontrata hará después una web interactiva.

## Cómo está organizado

| Carpeta o fichero | Qué contiene |
|---|---|
| [`indice.yml`](indice.yml) | Orden de capítulos y fichas, con el estado de cada una |
| `00-introduccion/` | Primeros pasos y el capítulo de [textos e imágenes de la aplicación](00-introduccion/contenidos.md) |
| `NN-modulo/` | Un capítulo por módulo; dentro, **una ficha por tarea** («Seguir un pedido», «Escribir un correo») |
| `capturas/<modulo>/` | Capturas de pantalla, numeradas por orden de aparición (`01-…jpg`) |
| `imagenes/` | Esquemas y dibujos explicativos (SVG) |
| [`plantilla-ficha.md`](plantilla-ficha.md) | Modelo para escribir una ficha nueva |

## Cómo es una ficha

Cada ficha empieza con una cabecera que permite montar la web y saber qué revisar cuando cambia algo:

```yaml
---
id: correo.escribir              # único; capítulo.tarea
titulo: Escribir un correo
roles: [todos los trabajadores]  # quién puede hacerlo (matriz de permisos)
requisitos: [RF-93, RF-100, RN-19]
pi_abiertos: []                  # si alguno condiciona lo que se explica
pantallas: [correo.bandeja, correo.redactar]   # pantallas de contenidos que se ven en la ficha
estado: borrador                 # borrador | revisado | provisional
version_erp: "2026-12-14"        # versión de la aplicación que se ha fotografiado
---
```

Después: **para qué sirve**, **antes de empezar**, **pasos** numerados con su captura, **qué puede
salir mal** y **preguntas frecuentes**.

## Las capturas

- Se toman con **datos ficticios** (RF-06), nunca con datos reales, en una ventana de 1366 × 768 o
  mayor, y se guardan en JPEG de 1600 px de ancho como máximo para no engordar el repositorio.
- Muestran los textos **tal como están en la base de datos** en ese momento. Si alguien cambia un texto
  desde la pantalla «Contenidos», la captura puede quedar desfasada: la ficha cita sus `pantallas` para
  poder localizar las afectadas (ver [contenidos](00-introduccion/contenidos.md)).
- El texto de la ficha nombra los botones con el texto que ve el usuario, entre comillas latinas:
  «Redactar», «Enviar».

## Estado

Primer borrador del 14 dic 2026: estructura, capítulo de contenidos y fichas de seguimiento y correo, que
son las pantallas que ya funcionan. Plan completo (fases 0 a 4) en el documento de planificación del
manual enlazado desde el `README.md` principal.
