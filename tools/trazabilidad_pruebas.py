#!/usr/bin/env python3
"""Regenera pruebas/trazabilidad.csv: qué casos del catálogo de pruebas cubren cada requisito.

Lee los identificadores activos (RF, RNF, RN) de los apartados 4 a 6 de
docs/requisitos/requisitos.md y los casos T-… de pruebas/modulos/*.md. Conserva la columna
«Pruebas escritas» de la versión anterior del CSV, que se rellena a mano al escribir cada prueba.
Uso, desde la raíz del repositorio: python3 tools/trazabilidad_pruebas.py
"""
import collections
import csv
import glob
import os
import re

REQ = "docs/requisitos/requisitos.md"
CSV = "pruebas/trazabilidad.csv"

# Responsable de cada catálogo (los casos H de otro dueño se indican en el propio catálogo).
DUENOS = {
    "nucleo-servidor": "David", "ident": "David", "contenidos": "David, Juanjo", "docs": "David",
    "correo": "David", "notif": "David", "rrhh": "David", "terceros": "Carlos",
    "pedidos": "Carlos", "facturacion": "Carlos", "marketplace": "Carlos",
    "api-contrato": "Carlos", "catalogo": "Pablo", "almacen": "Pablo", "compras": "Pablo",
    "envios": "Kenneth", "reparto": "Kenneth", "flota": "Kenneth", "puntos": "Kenneth",
    "frontend": "Juanjo",
}

# Requisitos que a propósito no tienen caso automático.
NOTAS = {
    "RF-126": "sin caso: alcance contable pendiente (§4.5)",
    "RF-131": "sin caso: no implementado; se añade cuando exista",
    "RF-136": "sin caso: propuesta no aprobada",
    "RF-138": "sin caso: propuesta no aprobada",
    "RNF-07": "sin caso automático: validación legal (PI-112)",
    "RNF-10": "sin caso: manual de usuario (lo lleva María)",
}


def clave(prefijo, numero):
    return f"{prefijo}-{int(numero):02d}"


def main():
    texto = open(REQ, encoding="utf-8").read()
    seccion = texto[texto.index("## 4. Requisitos funcionales"):texto.index("## 7. Procesos")]
    ids = []
    for m in re.finditer(r"^\| \*\*((?:RF|RNF|RN)-\d+)\*\*", seccion, re.M):
        if m.group(1) not in ids:
            ids.append(m.group(1))

    casos = collections.defaultdict(set)
    duenos = collections.defaultdict(set)
    for ruta in sorted(glob.glob("pruebas/modulos/*.md")):
        nombre = os.path.splitext(os.path.basename(ruta))[0]
        if nombre.startswith("_"):
            continue
        for fila in re.finditer(r"^\| (T-[A-Z]+-[A-Z]\d+) \|(.*)$", open(ruta, encoding="utf-8").read(), re.M):
            for p, a, b in re.findall(r"\b(RNF|RF|RN)-(\d+)(?:[–-](?:RF-)?(\d+))?", fila.group(2)):
                for n in range(int(a), int(b) + 1) if b else [int(a)]:
                    casos[clave(p, n)].add(fila.group(1))
                    duenos[clave(p, n)].add(DUENOS.get(nombre, "?"))

    escritas = {}
    if os.path.exists(CSV):
        with open(CSV, encoding="utf-8-sig") as f:
            for fila in csv.DictReader(f, delimiter=";"):
                escritas[fila["Requisito"]] = fila.get("Pruebas escritas", "")

    sin_caso = []
    with open(CSV, "w", encoding="utf-8-sig", newline="") as f:
        w = csv.writer(f, delimiter=";", lineterminator="\n")
        w.writerow(["Requisito", "Casos del catálogo", "Responsables", "Pruebas escritas", "Estado"])
        for i in ids:
            p, n = i.rsplit("-", 1)
            c = sorted(casos.get(clave(p, n), []))
            estado = NOTAS.get(i) or ("planificado" if c else "SIN CASO")
            if not c and i not in NOTAS:
                sin_caso.append(i)
            nombres = sorted({x.strip() for d in duenos.get(clave(p, n), []) for x in d.split(",")})
            w.writerow([i, " ".join(c), ", ".join(nombres), escritas.get(i, ""), estado])
    print(f"{len(ids)} requisitos; sin caso: {', '.join(sin_caso) or 'ninguno'}")


if __name__ == "__main__":
    main()
