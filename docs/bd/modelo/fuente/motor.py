"""Motor del modelo de datos de amaSón.

Define módulos y tablas con una sintaxis compacta y genera:
- el SQL de MariaDB por módulo (en orden de dependencias),
- los datos de la documentación (diccionario, relaciones, normalización).

Sintaxis de columna:  "nombre TIPO[?] [uk] [fk=tabla[.columna][:cascade|:setnull]] [def=VALOR] [gen=EXPR] // descripción"
(con «.columna», la FK apunta a esa columna única en lugar de a la clave primaria)
  - TIPO es SQL de MariaDB, con alias: ID, CENT, MONEDA, FECHAHORA, BOOL, JSON, EMAIL, TEL.
  - '?' detrás del tipo = admite NULL.
"""
import re
from collections import OrderedDict

ALIAS = {
    "ID": "BIGINT UNSIGNED",
    "CENT": "BIGINT",
    "MONEDA": "CHAR(3)",
    "FECHAHORA": "DATETIME(3)",
    "BOOL": "BOOLEAN",
    "JSON": "LONGTEXT",
    "EMAIL": "VARCHAR(254)",
    "TEL": "VARCHAR(20)",
    "CODIGO": "VARCHAR(20)",
    "PCT": "DECIMAL(5,2)",
    "COORD": "DECIMAL(9,6)",
}

MODULOS = OrderedDict()
TABLAS = OrderedDict()


class Col:
    def __init__(self, spec):
        spec, _, desc = spec.partition("//")
        self.desc = desc.strip()
        toks = spec.split()
        self.nombre = toks[0]
        # el tipo puede contener espacios dentro de paréntesis (ENUM('a','b'))
        rest = spec.strip()[len(self.nombre):].strip()
        m = re.match(r"((?:ENUM|SET)\([^)]*\)|[A-Z_]+(?:\([^)]*\))?(?: UNSIGNED)?)(\?)?\s*(.*)", rest)
        if not m:
            raise ValueError(spec)
        tipo, opc, extra = m.group(1), m.group(2), m.group(3)
        base = tipo.split("(")[0]
        self.tipo_doc = tipo
        self.tipo = ALIAS.get(tipo, tipo)
        self.nulo = bool(opc)
        self.uk = False
        self.fk = None
        self.fk_columna = None
        self.fk_accion = "RESTRICT"
        self.default = None
        self.gen = None
        self.json = tipo == "JSON"
        for t in re.findall(r"(\w+=(?:'[^']*'|\([^)]*\)|\S+)|\w+)", extra):
            if t == "uk":
                self.uk = True
            elif t.startswith("fk="):
                v = t[3:]
                if ":" in v:
                    v, acc = v.split(":")
                    self.fk_accion = {"cascade": "CASCADE", "setnull": "SET NULL"}[acc]
                if "." in v:
                    v, self.fk_columna = v.split(".")
                self.fk = v
            elif t.startswith("def="):
                self.default = t[4:]
            elif t.startswith("gen="):
                self.gen = t[4:]
        if self.gen:
            g = re.search(r"gen=(\(.*\))\s*$", spec)
            self.gen = g.group(1) if g else self.gen

    def sql(self):
        s = f"    {self.nombre:<28} {self.tipo}"
        if self.gen:
            return s + f" AS {self.gen} PERSISTENT"
        s += " NULL" if self.nulo else " NOT NULL"
        if self.default is not None:
            s += f" DEFAULT {self.default}"
        if self.desc:
            s += " COMMENT " + sql_str(self.desc)
        if self.json:
            s += f" CHECK (JSON_VALID({self.nombre}))" if not self.nulo else f" CHECK ({self.nombre} IS NULL OR JSON_VALID({self.nombre}))"
        return s


def sql_str(t):
    t = re.sub(r"\s+", " ", t)
    return "'" + t.replace("\\", "\\\\").replace("'", "''")[:1024] + "'"


def modulo(codigo, nombre, depende, desc):
    MODULOS[codigo] = dict(codigo=codigo, nombre=nombre, depende=depende, desc=desc, tablas=[])


def tabla(mod, nombre, desc, refs, cols, uniques=(), checks=(), indices=(), baja=False,
          prov=None, pk=None, auditoria=True, solo_insercion=False, notas=()):
    assert nombre.startswith(mod + "_"), nombre
    cs = [Col(c) for c in cols]
    t = dict(modulo=mod, nombre=nombre, desc=desc, refs=refs, cols=cs, uniques=list(uniques),
             checks=list(checks), indices=list(indices), baja=baja, prov=prov, pk=pk,
             auditoria=auditoria, solo_insercion=solo_insercion, notas=list(notas))
    TABLAS[nombre] = t
    MODULOS[mod]["tablas"].append(nombre)
    return t


def columnas_completas(t):
    """Columnas en el orden final: id, propias, baja lógica, control."""
    out = []
    if t["pk"] is None:
        out.append(Col("id ID // Identificador interno."))
        out[-1].auto = True
    out += t["cols"]
    if t["baja"]:
        out += [Col("estado ENUM('alta','baja') def='alta' // Baja lógica: una baja admite alta posterior (PI-98)."),
                Col("fecha_alta DATE def=(CURRENT_DATE) // Fecha de alta."),
                Col("fecha_baja DATE? // Fecha de baja."),
                Col("motivo_baja VARCHAR(255)? // Motivo de la baja.")]
    if t["solo_insercion"]:
        pass
    elif t["auditoria"]:
        out += [Col("creado_en FECHAHORA def=CURRENT_TIMESTAMP(3) // Alta del registro (UTC)."),
                Col("creado_por ID? // Usuario que lo creó (sin FK: lo audita nucleo_auditoria)."),
                Col("actualizado_en FECHAHORA? // Última modificación (UTC)."),
                Col("actualizado_por ID? // Usuario de la última modificación.")]
    return out


def fks(t):
    for c in columnas_completas(t):
        if c.fk:
            yield c


def check_dependencias():
    errores = []
    for t in TABLAS.values():
        for c in fks(t):
            if c.fk not in TABLAS:
                errores.append(f"{t['nombre']}.{c.nombre} -> {c.fk}: tabla inexistente")
                continue
            m1, m2 = t["modulo"], TABLAS[c.fk]["modulo"]
            if m1 != m2 and m2 not in cierre(m1):
                errores.append(f"{t['nombre']}.{c.nombre} -> {c.fk}: {m1} no depende de {m2}")
            if m1 != m2 and c.fk_accion != "RESTRICT":
                errores.append(f"{t['nombre']}.{c.nombre}: entre módulos solo RESTRICT")
    # ciclos
    orden_modulos()
    return errores


def cierre(m, vistos=None):
    vistos = vistos if vistos is not None else set()
    for d in MODULOS[m]["depende"]:
        if d not in vistos:
            vistos.add(d)
            cierre(d, vistos)
    return vistos


def orden_modulos():
    orden, temp, perm = [], set(), set()

    def visita(m):
        if m in perm:
            return
        if m in temp:
            raise ValueError("ciclo en módulos: " + m)
        temp.add(m)
        for d in MODULOS[m]["depende"]:
            visita(d)
        temp.discard(m)
        perm.add(m)
        orden.append(m)

    for m in MODULOS:
        visita(m)
    return orden


def sql_tabla(t):
    cols = columnas_completas(t)
    lineas = []
    for c in cols:
        s = c.sql()
        if getattr(c, "auto", False):
            s = f"    {'id':<28} BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.'"
        lineas.append(s)
    pk = t["pk"] or ["id"]
    lineas.append(f"    PRIMARY KEY ({', '.join(pk)})")
    for c in cols:
        if c.uk:
            lineas.append(f"    UNIQUE KEY uk_{t['nombre']}_{c.nombre} ({c.nombre})"[:64 + 20])
    for i, u in enumerate(t["uniques"], 1):
        lineas.append(f"    UNIQUE KEY uk_{t['nombre']}_{i} ({u})")
    for i, ix in enumerate(t["indices"], 1):
        lineas.append(f"    KEY ix_{t['nombre']}_{i} ({ix})")
    for c in cols:
        if c.fk:
            nombre = f"fk_{t['nombre']}_{c.nombre}"[:64]
            ref = [c.fk_columna] if c.fk_columna else (TABLAS[c.fk]["pk"] or ["id"])
            lineas.append(f"    CONSTRAINT {nombre} FOREIGN KEY ({c.nombre}) REFERENCES {c.fk} ({ref[0]})"
                          f" ON DELETE {c.fk_accion} ON UPDATE RESTRICT")
    if t["baja"]:
        lineas.append(f"    CONSTRAINT ck_{t['nombre']}_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)")
    for i, ck in enumerate(t["checks"], 1):
        lineas.append(f"    CONSTRAINT ck_{t['nombre']}_{i} CHECK ({ck})")
    cuerpo = ",\n".join(lineas)
    return (f"CREATE TABLE IF NOT EXISTS {t['nombre']} (\n{cuerpo}\n)"
            f" ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci\n  COMMENT={sql_str(t['desc'])};\n")


def orden_tablas(mod):
    """Ordena las tablas de un módulo para que las FK internas apunten a tablas ya creadas."""
    nombres = MODULOS[mod]["tablas"]
    orden, hechas = [], set()

    def visita(n, pila=()):
        if n in hechas:
            return
        for c in fks(TABLAS[n]):
            if c.fk in nombres and c.fk != n and c.fk not in hechas:
                if c.fk in pila:
                    raise ValueError(f"ciclo de FK dentro del módulo: {n} <-> {c.fk}")
                visita(c.fk, pila + (n,))
        hechas.add(n)
        orden.append(n)

    for n in nombres:
        visita(n)
    return orden
