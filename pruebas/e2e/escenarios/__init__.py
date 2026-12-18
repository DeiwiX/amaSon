"""Escenarios de la batería. Cada fichero `sNN_*.py` se importa en orden y registra los suyos.

Para añadir una sección: crea `sNN_nombre.py` con funciones decoradas con `@escenario` (ver
`README.md` y cualquier fichero existente como plantilla). No hace falta tocar nada más.
"""

import importlib
import pkgutil

for _m in sorted(m.name for m in pkgutil.iter_modules(__path__) if m.name.startswith("s")):
    importlib.import_module(f"{__name__}.{_m}")
