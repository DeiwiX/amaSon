"""Diagrama E-R del núcleo logístico de la hoja del cliente (21 dic 2026).

Bases, camiones, rutas fijas y sus puntos, puntos de entrega con sus contadores, servicios por
punto y pedidos (órdenes de envío) con punto de origen y de destino. Sale de modelo.py, salvo
envios_orden, que crean las migraciones del backend y no está en el modelo de referencia; se
dibuja aparte con las columnas que importan aquí.

Uso (desde fuente/):
    python3 er_hoja.py ../er/hoja-logistica.dot
    node -e "..."   # o render.js svg con el .dot en doc/dot (ver README)
"""
import html
import sys

import modelo  # noqa: F401  (registra las tablas)
from motor import TABLAS, columnas_completas, fks

TABLAS_HOJA = [
    "flota_base",
    "flota_vehiculo",
    "flota_ruta_fija",
    "flota_ruta_fija_punto",
    "puntos_punto",
    "reparto_servicio",
    "reparto_ruta",
]
OCULTAS = {"creado_en", "creado_por", "actualizado_en", "actualizado_por", "fecha_alta", "fecha_baja",
           "motivo_baja", "aviso_revision_para", "aviso_itv_para", "codigo_origen", "proxima_revision",
           "proxima_itv", "kilometros", "volumen_max_m3", "caracteristicas", "marca", "modelo",
           "persona_contacto", "telefono", "email", "documento_fiscal", "solicitud_id", "usuario_id",
           "dias_custodia", "comision_cent", "moneda", "direccion_id", "taller_id", "descripcion",
           "observaciones", "generada_automaticamente", "criterio", "distancia_estimada_m",
           "duracion_estimada_s", "inicio_real", "iniciada_desde", "fin_real", "version",
           "repartidor_id", "zona_id", "carga_max_kg", "capacidad_maxima", "situacion"}
esc = html.escape


def pk_de(t):
    return t["pk"] or ["id"]


def fila(texto, puerto=None, negrita=False, color=None):
    t = esc(texto)
    if negrita:
        t = f"<B>{t}</B>"
    if color:
        t = f'<FONT COLOR="{color}">{t}</FONT>'
    p = f' PORT="{puerto}"' if puerto else ""
    return f'<TR><TD ALIGN="LEFT"{p}>{t}</TD></TR>'


def nodo(nombre, filas, nota=None):
    cab = f'<TR><TD BGCOLOR="#111A2E" ALIGN="LEFT"><FONT COLOR="#FFFFFF"><B>{nombre}</B></FONT></TD></TR>'
    pie = f'<TR><TD ALIGN="LEFT"><FONT COLOR="#6B7280"><I>{esc(nota)}</I></FONT></TD></TR>' if nota else ""
    lab = ('<<TABLE BORDER="0" CELLBORDER="1" CELLSPACING="0" CELLPADDING="3" COLOR="#CBD2DC">'
           + cab + "".join(filas) + pie + "</TABLE>>")
    return f'"{nombre}" [shape=plain fontsize=9 label={lab}];'


def nodo_tabla(t):
    pk = pk_de(t)
    filas = []
    for c in columnas_completas(t):
        if c.nombre in OCULTAS or (c.nombre == "estado" and t["baja"]):
            continue
        marca = ("PK " if c.nombre in pk else "") + ("FK " if c.fk else "") + ("UK " if c.uk else "")
        texto = f"{marca}{c.nombre}{' ?' if c.nulo else ''}"
        filas.append(fila(texto, c.nombre, negrita=c.nombre in pk, color="#1E3FBF" if c.fk and c.nombre not in pk else None))
    notas = {
        "flota_vehiculo": "tipo: CHECK furgoneta | monovolumen",
        "puntos_punto": "contadores: los mantienen disparadores",
        "reparto_servicio": "clave (punto_id, codigo): numeración por punto",
        "flota_ruta_fija_punto": "N:M rutas fijas - puntos",
        "reparto_ruta": "ruta del día (ADR-0023)",
    }
    return nodo(t["nombre"], filas, notas.get(t["nombre"]))


def arista(origen, columna, destino, nulo, uno_a_uno=False):
    cola = ("teeodot" if nulo else "teetee") if uno_a_uno else ("crowodot" if nulo else "crowtee")
    cabeza = "teeodot" if nulo else "teetee"
    estilo = "dashed" if nulo else "solid"
    return (f'"{origen}":"{columna}" -> "{destino}" [dir=both arrowtail={cola} arrowhead={cabeza} '
            f'style={estilo} color="#475569" arrowsize=0.7];')


def dot():
    out = ['digraph G { graph [rankdir=LR fontname="Arial" nodesep=0.3 ranksep=0.7 pad=0.15 '
           'label="amaSón · núcleo logístico de la hoja del cliente (21 dic 2026)" labelloc=t fontsize=12] '
           'node [fontname="Arial"] edge [fontname="Arial"];']
    for n in TABLAS_HOJA:
        out.append(nodo_tabla(TABLAS[n]))
    # Orden de envío: el «pedido» de Logística (envios, migraciones del backend).
    out.append(nodo("envios_orden", [
        fila("PK id", "id", negrita=True),
        fila("UK codigo", "codigo"),
        fila("FK punto_origen_id ?", "punto_origen_id", color="#1E3FBF"),
        fila("FK punto_destino_id ?", "punto_destino_id", color="#1E3FBF"),
        fila("estado", "estado"),
    ], "pedido: origen <> destino (CHECK)"))
    for n in TABLAS_HOJA:
        t = TABLAS[n]
        for c in fks(t):
            if c.fk in TABLAS_HOJA:
                out.append(arista(n, c.nombre, c.fk, c.nulo))
    out.append(arista("envios_orden", "punto_origen_id", "puntos_punto", True))
    out.append(arista("envios_orden", "punto_destino_id", "puntos_punto", True))
    out.append("}")
    return "\n".join(out)


if __name__ == "__main__":
    salida = sys.argv[1] if len(sys.argv) > 1 else "hoja-logistica.dot"
    with open(salida, "w") as f:
        f.write(dot() + "\n")
    print("escrito", salida)
