# Base de datos de amaSón

| Carpeta | Qué hay | Para quién |
|---------|---------|------------|
| [`modelo/`](modelo/README.md) | Modelo de datos de referencia v1.0-borrador sobre los requisitos v0.4: PDF, un script SQL por módulo y la fuente para regenerarlo | El equipo: referencia para los módulos que faltan |
| [`enunciado/`](enunciado/) | Enunciado vigente para la subcontrata ([v0.7](enunciado/amaSon_enunciado_BD_v0.7.pdf)), que describe la base de datos que crean hoy las migraciones; [documento de cambios](enunciado/amaSon_cambios_BD_v0.7.pdf) desde la v0.6; y los enunciados de modificación de la v0.6 para cada grupo ([grupo 1](enunciado/amaSon_enunciado_BD_v0.6_grupo1.pdf), [grupo 2](enunciado/amaSon_enunciado_BD_v0.6_grupo2.pdf)) | La subcontrata |
| [`revisiones/`](revisiones/) | Revisión de cada entrega de la subcontrata frente al modelo de referencia, con la fecha, el grupo y el número de entrega en el nombre | El equipo y la subcontrata |

La base de datos real la crean las migraciones de cada módulo (`backend/modulos/<modulo>/migraciones/`).
Las versiones anteriores de los enunciados (v0.1 a v0.6) y del modelo (v0.1) están en el historial
de git.

## Pendiente de llevar al modelo y al enunciado v0.8

- `compras` (HU-49, 17 dic 2026): depende también de `notif` (avisos del pedido de compra
  automático, PI-99), que solo depende de `ident`, sin ciclos. Siembra en `nucleo_parametro`
  `compras.reposicion_activa`, `compras.reposicion_intervalo_min` y
  `compras.almacen_destino_defecto`. Las tablas se copian tal cual del modelo (D-07): sin columna
  `origen` en `compras_pedido` (el borrador automático se distingue en la auditoría) ni estado
  `anulada` en `compras_factura`.
- `ident` (RF-151, RF-152, 18 dic 2026): `ident_sesion` gana `equipo_hash CHAR(64) NULL` (huella del
  identificador al azar del equipo, tras `agente`). Ya está en el modelo de referencia (21 dic 2026); falta
  el enunciado. Siembra en `nucleo_parametro` `ident.sesion_unica`
  e `ident.sesion_minutos_inactividad`.

## Regenerar el enunciado y el documento de cambios

Desde `enunciado/fuente/` (necesita `playwright` de Node y `pypdf`):

```bash
python3 enunciado.py && node render_enunciado.js ../amaSon_enunciado_BD_v0.X.pdf 0.X
python3 cambios.py   && node render_cambios.js   ../amaSon_cambios_BD_v0.X.pdf 0.X
```

La versión se cambia en `VERSION`, dentro de `enunciado.py` y `cambios.py`. `enunciado_grupo.py`
genera los enunciados de modificación por grupo (`GRUPO=1|2 SALIDA=<carpeta> python3 enunciado_grupo.py`).
