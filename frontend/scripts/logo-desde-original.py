"""Genera las copias del logotipo a partir del original (src-tauri/logo-original.png).

Uso, desde frontend/ (necesita Pillow: pip install pillow):
    python scripts/logo-desde-original.py
    npx tauri icon src-tauri/icono.png -o src-tauri/icons

- public/marca/logo.png (128 px): versión compacta para la interfaz (30-45 px en pantalla). Recorta el
  margen naranja y engrosa un poco el trazo marino para que se lea pequeño.
- public/favicon.ico: la misma versión compacta, con esquinas redondeadas.
- src-tauri/icono.png (1024 px): el logotipo entero con esquinas redondeadas, fuente de los iconos de
  escritorio y Android que genera `tauri icon`. Después, deja `icons/android/values/ic_launcher_background.xml`
  en #FF9C55 y borra los ficheros que `tauri icon` añade y no se usan (Square*, StoreLogo, icns, ios, 64x64).

[PROVISIONAL] RF-139, RN-27: cuando el servidor sirva `/contenidos`, la imagen de la interfaz será
`comun.logotipo` en la base de datos; los iconos de las aplicaciones siguen yendo dentro del instalable.
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

RAIZ = Path(__file__).resolve().parent.parent
MARINO = (0x12, 0x2A, 0x4F)


def redondear(im: Image.Image, radio: int) -> Image.Image:
    mascara = Image.new('L', im.size, 0)
    ImageDraw.Draw(mascara).rounded_rectangle([0, 0, im.size[0] - 1, im.size[1] - 1], radio, fill=255)
    salida = im.convert('RGBA')
    salida.putalpha(mascara)
    return salida


def main() -> None:
    original = Image.open(RAIZ / 'src-tauri/logo-original.png').convert('RGB')
    escala = original.size[0] / 2048

    # Versión compacta: sin el margen naranja y con el trazo algo más grueso.
    corte = original.crop(tuple(round(v * escala) for v in (330, 330, 1718, 1718)))
    trazo = corte.convert('L').point(lambda v: 255 if v < 110 else 0)
    trazo = trazo.filter(ImageFilter.MaxFilter(19)).filter(ImageFilter.GaussianBlur(2))
    compacto = Image.composite(Image.new('RGB', corte.size, MARINO), corte, trazo)
    compacto.resize((128, 128), Image.LANCZOS).save(RAIZ / 'public/marca/logo.png', optimize=True)
    redondear(compacto.resize((256, 256), Image.LANCZOS), 40).save(
        RAIZ / 'public/favicon.ico', sizes=[(16, 16), (32, 32), (48, 48), (64, 64)])

    # Logotipo entero para los iconos de las aplicaciones.
    redondear(original.resize((1024, 1024), Image.LANCZOS), 220).save(RAIZ / 'src-tauri/icono.png')


if __name__ == '__main__':
    main()
