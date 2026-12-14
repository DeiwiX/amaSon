---
id: introduccion.contenidos
titulo: Textos e imágenes de la aplicación
roles: [todos; la gestión, administrador y superadministrador (PI-115)]
requisitos: [RF-139, RF-140, RN-27, RNF-10, RNF-16, RNF-08, RF-106]
pi_abiertos: [PI-113]
pantallas: [contenidos]
estado: borrador
version_erp: "2026-12-14"
---

# Textos e imágenes de la aplicación

**Para qué sirve.** Todo lo que lees y ves en amaSón (títulos, menús, botones, avisos, ayudas,
logotipos e ilustraciones) está guardado en la base de datos, no escrito dentro del programa. Por eso
se puede corregir una palabra, cambiar un aviso o sustituir el logotipo **sin pedir una versión nueva
de la aplicación** (RF-139).

![Cómo llegan los textos y las imágenes a la pantalla](../imagenes/contenidos-flujo.svg)

## Cómo se presentan

- **Cada texto y cada imagen tiene una clave** con la forma `pantalla.elemento`. Por ejemplo, el botón
  de la pantalla de acceso es `acceso.boton_entrar` y su texto es «Entrar»; el logotipo que aparece en
  todas las pantallas es `comun.logotipo`.
- **Las claves se agrupan por pantalla** (`acceso`, `correo.bandeja`, `seguimiento`…). Lo que se repite
  en muchas pantallas, como «Cargando…» o el logotipo, está en `comun`.
- **Cada contenido tiene idioma.** De momento todo está en español (`es`); la aplicación está preparada
  para añadir otros idiomas cuando se decidan (RNF-16, PI-113).
- **Cada imagen tiene un texto alternativo**, que leen los lectores de pantalla y que se ve si la imagen
  no carga.
- **Al abrir una pantalla**, la aplicación pide sus textos e imágenes y los guarda en el equipo; solo los
  vuelve a descargar si alguien los ha cambiado, para que vaya rápida en portátiles sencillos (RNF-03).
- **Si algo falla** (el servidor no responde o falta un texto), la aplicación usa una copia de respaldo
  que lleva dentro y avisa del fallo a administración: nunca verás una pantalla vacía ni un código raro
  en lugar del texto (RN-27).

Las fichas de este manual indican en su cabecera (`pantallas`) qué grupos de contenidos aparecen en sus
capturas. Si un texto se cambia, la captura puede mostrar todavía el texto anterior: lo que manda es lo
que ves en la aplicación.

## Cómo se gestionan

> La pantalla «Contenidos» todavía no está construida: las capturas se añadirán cuando esté. Lo que
> sigue es cómo funcionará, según lo decidido el 14 dic 2026 (PI-115, PI-116).

**Quién.** El administrador y el superadministrador, con el permiso «Gestionar los textos e imágenes de
la aplicación».

### Cambiar un texto

1. En el menú, abre «Configuración» › «Contenidos».
2. Elige la **pantalla** en la lista o busca por palabra (por ejemplo, «Entrar»).
3. Pulsa el texto que quieres cambiar. Verás su **clave**, **dónde aparece**, el **texto actual** y la
   **longitud máxima** que cabe en la pantalla.
4. Escribe el texto nuevo. Si lleva marcadores entre llaves, como `{nombre}`, déjalos tal cual: la
   aplicación los cambia por el dato que toque.
5. Mira la **vista previa** y pulsa «Guardar». Opcionalmente, escribe el motivo del cambio.
6. El cambio se ve al momento en todos los equipos que abran esa pantalla.

### Sustituir una imagen

1. En «Contenidos», elige la pantalla y la imagen.
2. Pulsa «Sustituir» y elige el fichero: PNG, JPG, WebP o SVG, de **2 MB como máximo** (lo marca el
   parámetro `contenidos.imagen_max_bytes`). Respeta las medidas recomendadas que indica la ficha.
3. Escribe o revisa el **texto alternativo**.
4. Pulsa «Guardar».

### Ver el historial y deshacer un cambio

Cada cambio guarda la versión anterior, con la fecha y quién lo hizo; nada se pierde (RNF-08). En la
ficha del contenido, pulsa «Historial», elige una versión y pulsa «Restaurar»: la restauración es un
cambio más y también queda registrada. Todos los cambios quedan en la auditoría (RF-106).

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «El texto es demasiado largo para esta pantalla» | Supera la longitud máxima del contenido | Acórtalo; si no es posible, pide que se revise el diseño |
| «Alguien ha cambiado este contenido mientras lo editabas» | Otra persona guardó antes | Recarga, revisa su cambio y vuelve a editar |
| «Debe conservar los marcadores del texto» | Has borrado o añadido algo entre llaves, como `{nombre}` | Deja exactamente los marcadores que tenía el texto |
| «El SVG lleva guiones, eventos o contenido incrustado» | El fichero SVG trae código que podría ejecutarse | Expórtalo de nuevo como SVG sencillo, o usa PNG |
| «La imagen supera el tamaño máximo» | Más de 2 MB | Redúcela o guárdala en JPG o WebP |
| Una pantalla muestra un texto antiguo | El equipo tenía guardada la versión anterior | Recarga la página |

## Qué abarca

Entran todas las pantallas de todas las aplicaciones (gestión, portal, punto de recogida y repartidor),
los avisos y mensajes de error que ve el usuario y las plantillas de notificaciones. Quedan fuera los
documentos con validez legal (facturas, albaranes) hasta su validación (PI-112), y este manual, que se
mantiene aparte. Los datos de negocio (artículos, clientes, pedidos) ya están en la base de datos y no
son «contenidos» (PI-116). Qué idiomas se añadirán está pendiente (PI-113).

Detalle técnico: `docs/adr/0012-contenidos-en-base-de-datos.md` y tablas `nucleo_contenido_*` en
`docs/bd/modelo`.
