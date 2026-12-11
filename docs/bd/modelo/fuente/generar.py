"""Genera el SQL por módulo y el script completo."""
import os, sys
import motor, modelo  # noqa
from motor import MODULOS, TABLAS, orden_modulos, orden_tablas, sql_tabla, check_dependencias

SAL = sys.argv[1] if len(sys.argv) > 1 else "sql"
os.makedirs(SAL, exist_ok=True)
err = check_dependencias()
if err:
    print("\n".join(err)); sys.exit(1)
extra = {}
if os.path.exists("extra.py"):
    import extra as ex
    extra = ex.EXTRA
completo = ["-- amaSón · esquema completo (borrador) · MariaDB 10.11\nSET NAMES utf8mb4;\n"]
for i, m in enumerate(orden_modulos(), 1):
    md = MODULOS[m]
    partes = [f"-- Módulo {md['codigo']}: {md['nombre']}\n-- Depende de: {', '.join(md['depende']) or '(ninguno)'}\n-- {md['desc']}\n"]
    for n in orden_tablas(m):
        partes.append(sql_tabla(TABLAS[n]))
    if m in extra:
        partes.append(extra[m])
    txt = "\n".join(partes)
    open(f"{SAL}/{i:02d}_{m}.sql", "w").write(txt)
    completo.append(txt)
open(f"{SAL}/esquema_completo.sql", "w").write("\n".join(completo))
print(len(TABLAS), "tablas en", len(MODULOS), "módulos")
