"""Datos ficticios (RF-06): documentos con letra válida, direcciones de Málaga y fechas.

Todo lo que crea la batería lleva el prefijo de la ejecución (`E2E` + fecha y hora) para que se
reconozca y se pueda borrar. Los correos internos usan @amason.es (lo exige el servidor para las
cuentas de empleados); los de clientes y externos, el dominio reservado `example.com`.
"""

from __future__ import annotations

import datetime as dt
import random

LETRAS_DNI = "TRWAGMYFPDXBNJZSQVHLCKE"
HOY = dt.date.today()

# Calles reales de Málaga con códigos postales de las zonas MLG-* sembradas por `reparto`.
CALLES_MALAGA = [
    ("Calle Mármoles 41", "29007"), ("Avenida de la Aurora 12", "29002"),
    ("Calle Victoria 23", "29012"), ("Calle Cómpeta 7", "29004"),
    ("Paseo de los Tilos 18", "29006"), ("Avenida Europa 77", "29003"),
    ("Calle Teatinos 21", "29010"), ("Avenida Juan Sebastián Elcano 140", "29017"),
]


class Generador:
    """Valores únicos por ejecución, repetibles con la misma semilla."""

    def __init__(self, semilla: int):
        self.azar = random.Random(semilla)
        self.base = semilla % 10_000_000
        self.n = 0

    def siguiente(self) -> int:
        self.n += 1
        return self.n

    def dni(self) -> str:
        numero = (self.base * 7 + self.siguiente() * 7919) % 100_000_000
        return f"{numero:08d}{LETRAS_DNI[numero % 23]}"

    def cif(self, letra: str = "B") -> str:
        cuerpo = (self.base * 3 + self.siguiente() * 104729) % 10_000_000
        digitos = f"{cuerpo:07d}"
        pares = sum(int(d) for d in digitos[1::2])
        impares = sum(sum(divmod(int(d) * 2, 10)) for d in digitos[0::2])
        control = (10 - (pares + impares) % 10) % 10
        return f"{letra}{digitos}{control}"

    def telefono(self) -> str:
        return f"6{self.azar.randint(10_000_000, 99_999_999)}"

    def matricula(self) -> str:
        letras = "BCDFGHJKLMNPRSTVWXYZ"
        return f"{self.azar.randint(0, 9999):04d}{''.join(self.azar.choice(letras) for _ in range(3))}"

    def direccion(self, i: int | None = None, linea2: str | None = None) -> dict:
        calle, cp = CALLES_MALAGA[(self.siguiente() if i is None else i) % len(CALLES_MALAGA)]
        return {"linea1": calle, "linea2": linea2, "codigo_postal": cp, "localidad": "Málaga",
                "provincia": "Málaga", "pais": "ES"}


def dia(desplazamiento: int = 0) -> str:
    return (HOY + dt.timedelta(days=desplazamiento)).isoformat()


def momento(desplazamiento_dias: int = 0, hora: int = 9) -> str:
    return f"{(HOY + dt.timedelta(days=desplazamiento_dias)).isoformat()}T{hora:02d}:00:00Z"


def importe(centimos: int, moneda: str = "EUR") -> dict:
    return {"centimos": centimos, "moneda": moneda}


# Ficheros pequeños que se suben a la gestión documental y a RR. HH.
CSV_PRUEBA = "articulo;unidades\nE2E;3\n".encode("utf-8")
PDF_MINIMO = (b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]"
              b"/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]>>endobj\n"
              b"trailer<</Root 1 0 R>>\n%%EOF\n")
PNG_1X1 = bytes.fromhex("89504e470d0a1a0a0000000d4948445200000001000000010806000000"
                        "1f15c4890000000d49444154789c6360f8cfc0f01f0005000201a5"
                        "a4b8d10000000049454e44ae426082")
