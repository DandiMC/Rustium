# -*- coding: utf-8 -*-
"""Genera los iconos de la barra de tareas de cada build de Rustium.

El dibujo es siempre el mismo: la pastilla rosa del logo (`assets/logo_256.png`)
con la R blanca, pero el relleno de la pastilla pasa a ser un trozo del
`terrain.png` real del jar de esa version, escalado sin suavizado. La R y la
silueta se sacan del propio logo, asi que el icono no inventa nada: la letra es
la misma y la textura sale del jar.

Uso:
    python tools/iconos_version.py                 # todas las builds
    python tools/iconos_version.py 0.30-s 0.27     # solo esas
    python tools/iconos_version.py --lista         # que haria, sin escribir

Los jars se buscan en `%APPDATA%/.minecraft/versions`, luego en `versions/` del
repo y por ultimo en `tmp/audita` y `tmp/compare` si alguien dejo ahi el atlas.
Una build sin jar propio cae en el atlas de la build mas cercana de su era
(columna `prestado`), igual que hace `render::id_de_jar` con los mundos.
"""

from __future__ import annotations

import argparse
import io
import os
import re
import sys
import warnings
import zipfile
from pathlib import Path

# Pillow avisa de getdata(); se sigue usando porque get_flattened_data no esta
# en todas las versiones que hay instaladas.
warnings.filterwarnings("ignore", category=DeprecationWarning)

from PIL import Image, ImageChops, ImageFilter

RAIZ = Path(__file__).resolve().parent.parent
ASSETS = RAIZ / "assets"
SALIDA = ASSETS / "iconos_version"
LOGO = ASSETS / "logo_256.png"

# Colores del logo, medidos sobre el PNG original.
ROSA = (255, 61, 146)
ROSA_CLARO = (255, 96, 170)
BLANCO = (255, 247, 251)
SOMBRA = (46, 6, 28)

# ---------------------------------------------------------------------------
# Que textura lleva cada era.
#
# `tile` es el indice dentro del atlas de 16x16 tiles (256x256 px). La tabla
# sigue `legacy::tiles::textura_en_atlas`:
#   0 hierba arriba | 1 piedra | 2 tierra | 3 hierba lateral | 16 adoquin
#   20 corteza | 22 hojas | 37 obsidiana | 40 oro | 48 esponja | 64 tela roja
#   18 arena | 8 TNT lateral
#
# `prestado` es la build de la que se copia el atlas cuando la build no tiene
# jar propio (las `recon` de `src/versiones.rs`).
# ---------------------------------------------------------------------------
# Solo dos estilos de fondo, con la misma R:
#   - preclasicas (rd-* y mc-*): hierba antigua (tile 0, hierba de arriba)
#   - clasicas y posteriores: adoquin antiguo (tile 16)
# `prestado` es la build de la que se copia el atlas cuando la build no tiene
# jar propio (las `recon` de `src/versiones.rs`).
HIERBA = 0
ADOQUIN = 16
ERAS = {
    # Preclasicas: hierba antigua.
    "rd-131655": (HIERBA, "rd-132211"),
    "rd-132211": (HIERBA, None),
    "rd-132328": (HIERBA, None),
    "rd-20090515": (HIERBA, None),
    "rd-160052": (HIERBA, None),
    "rd-161348": (HIERBA, None),
    "mc-161607": (HIERBA, "rd-161348"),
    "mc-161616": (HIERBA, "rd-161348"),
    "mc-161625": (HIERBA, "rd-161348"),
    "mc-161648": (HIERBA, "rd-161348"),
    # Classic y posteriores: adoquin antiguo.
    "c0.0.3a": (ADOQUIN, "c0.0.11a"),
    "c0.0.9a": (ADOQUIN, "c0.0.11a"),
    "c0.0.10a": (ADOQUIN, "c0.0.11a"),
    "c0.0.11a": (ADOQUIN, None),
    "c0.0.12a": (ADOQUIN, "c0.0.12a_03"),
    "c0.0.12a_01": (ADOQUIN, "c0.0.12a_03"),
    "c0.0.12a_02": (ADOQUIN, "c0.0.12a_03"),
    "c0.0.12a_03": (ADOQUIN, None),
    "c0.0.13a": (ADOQUIN, "c0.0.13a_03"),
    "c0.0.13a_03": (ADOQUIN, None),
    "c0.0.14a": (ADOQUIN, "c0.0.14a_08"),
    "c0.0.14a_08": (ADOQUIN, None),
    "c0.0.15a": (ADOQUIN, "c0.0.15a-05311904"),
    "c0.0.15a_01": (ADOQUIN, "c0.0.15a-05311904"),
    "c0.0.15a_02": (ADOQUIN, "c0.0.15a-05311904"),
    "c0.0.16a": (ADOQUIN, "c0.0.16a_02"),
    "c0.0.16a_02": (ADOQUIN, None),
    "c0.0.17a": (ADOQUIN, "c0.0.17a"),
    "c0.0.18a": (ADOQUIN, "c0.0.18a_02"),
    "c0.0.18a_02": (ADOQUIN, None),
    "c0.0.19a": (ADOQUIN, "c0.0.19a_06"),
    "c0.0.19a_06": (ADOQUIN, None),
    "c0.0.20a": (ADOQUIN, "c0.0.20a_02"),
    "c0.0.20a_02": (ADOQUIN, None),
    "c0.0.21a": (ADOQUIN, "c0.0.21a"),
    "c0.0.22a": (ADOQUIN, "c0.0.22a"),
    "c0.0.23a": (ADOQUIN, "c0.0.23a"),
    "0.24_SURVIVAL_TEST": (ADOQUIN, "0.24_SURVIVAL_TEST"),
    "0.25_SURVIVAL_TEST": (ADOQUIN, None),
    "0.26_SURVIVAL_TEST": (ADOQUIN, "0.27_SURVIVAL_TEST"),
    "0.27_SURVIVAL_TEST": (ADOQUIN, None),
    "0.28_01": (ADOQUIN, None),
    "0.29": (ADOQUIN, None),
    "0.29_01": (ADOQUIN, None),
    "0.29_02": (ADOQUIN, None),
    "0.30-c": (ADOQUIN, None),
    "0.30-s": (ADOQUIN, None),
    "0.30_01c": (ADOQUIN, None),
}

# Mismas carpetas que `render::id_de_jar`: varias builds se archivaron con otro
# nombre en `.minecraft/versions`.
CARPETA = {
    "0.24_SURVIVAL_TEST": "c0.24_st_03",
    "0.25_SURVIVAL_TEST": "c0.25_05_st",
    "0.26_SURVIVAL_TEST": "c0.27_st",
    "0.27_SURVIVAL_TEST": "c0.27_st",
    "c0.0.12a": "c0.0.12a-dev",
    "c0.0.12a_03": "c0.0.12a_03-200018",
    "0.28_01": "c0.28_01",
    "0.29": "c0.29",
    "0.29_01": "c0.29_01",
    "0.29_02": "c0.29_02",
    "0.30-c": "c0.30-c-1900",
    "0.30-s": "c0.30-s-1858",
    "0.30_01c": "c0.30_01c",
    "c0.0.15a": "c0.0.15a-05311904",
    "c0.0.15a_01": "c0.0.15a-05311904",
    "c0.0.15a_02": "c0.0.15a-05311904",
    "c0.0.16a": "c0.0.16a_02-081047",
    "c0.0.16a_02": "c0.0.16a_02-081047",
    "c0.0.17a": "c0.0.17a-2014",
    "c0.0.18a": "c0.0.18a_02",
    "c0.0.19a": "c0.0.19a_04",
    "c0.0.19a_06": "c0.0.19a_06-0137",
    "c0.0.20a": "c0.0.20a_01",
    "c0.0.20a_02": "c0.0.20a_02",
    "c0.0.21a": "c0.0.21a_01",
    "c0.0.22a": "c0.0.22a_05",
    "c0.0.23a": "c0.0.23a_01",
}

TAMANOS = (256, 48, 32)


def carpeta_de(build: str) -> str:
    return CARPETA.get(build, build)


def raices_de_jars() -> list[Path]:
    """Sitios donde puede estar el jar de una build, en orden de preferencia."""
    raices = []
    appdata = os.environ.get("APPDATA")
    if appdata:
        raices.append(Path(appdata) / ".minecraft" / "versions")
    raices.append(RAIZ / "versions")
    return [r for r in raices if r.is_dir()]


def abrir_jar(build: str) -> zipfile.ZipFile | None:
    carpeta = carpeta_de(build)
    for raiz in raices_de_jars():
        jar = raiz / carpeta / f"{carpeta}.jar"
        if jar.is_file():
            return zipfile.ZipFile(jar)
    return None


def atlas_de(build: str) -> tuple[Image.Image, str] | None:
    """Devuelve el terrain.png de la build y de donde salio."""
    vistos = set()
    actual = build
    while actual and actual not in vistos:
        vistos.add(actual)
        jar = abrir_jar(actual)
        if jar is not None:
            with jar:
                if "terrain.png" in jar.namelist():
                    imagen = Image.open(io.BytesIO(jar.read("terrain.png"))).convert("RGBA")
                    return imagen, actual
        prestado = ERAS.get(actual, (None, None))[1]
        actual = prestado
    return None


def tile(atlas: Image.Image, indice: int) -> Image.Image:
    x = (indice % 16) * 16
    y = (indice // 16) * 16
    return atlas.crop((x, y, x + 16, y + 16))


def es_vacio(t: Image.Image) -> bool:
    """Los tiles que no existen en un atlas viejo van pintados de magenta."""
    px = list(t.convert("RGB").getdata())
    return all(abs(r - 201) < 6 and abs(g - 119) < 6 and abs(b - 239) < 6 for r, g, b in px)


def mascara_r() -> Image.Image:
    """Canal de la R blanca del logo, a resolucion nativa (131x131)."""
    logo = Image.open(LOGO).convert("RGBA")
    verde = logo.getchannel("G")
    # El verde separa blanco (247) de rosa (61-96). Rampa lineal = bordes suaves.
    mascara = verde.point(lambda v: max(0, min(255, round((v - 110) * 255 / 137))))
    # Fuera de la pastilla los pixeles transparentes guardan RGB claro: se
    # recorta con el alfa del logo para que no entre el filo de la esquina.
    mascara = ImageChops.multiply(mascara, logo.getchannel("A"))
    caja = mascara.point(lambda v: 255 if v > 128 else 0).getbbox()
    return mascara.crop(caja)


def silueta() -> Image.Image:
    """Forma de la pastilla: el alfa del logo, sin tocar."""
    return Image.open(LOGO).convert("RGBA").getchannel("A")


def opacar(t: Image.Image) -> Image.Image:
    """Rellena los huecos del tile (las hojas traen alfa) con su color medio."""
    if t.getchannel("A").getextrema()[0] == 255:
        return t
    solidos = [p for p in t.getdata() if p[3] > 200]
    if not solidos:
        return t
    n = len(solidos)
    relleno = (
        round(sum(p[0] for p in solidos) / n * 0.45),
        round(sum(p[1] for p in solidos) / n * 0.45),
        round(sum(p[2] for p in solidos) / n * 0.45),
        255,
    )
    fondo_lleno = Image.new("RGBA", t.size, relleno)
    return Image.alpha_composite(fondo_lleno, t)


def fondo(t: Image.Image, lado: int) -> Image.Image:
    """Textura escalada sin suavizado, repetida para que no se estire."""
    t = opacar(t)
    veces = max(1, lado // 128)
    paso = lado // veces
    lienzo = Image.new("RGBA", (lado, lado))
    grande = t.resize((paso, paso), Image.NEAREST)
    for i in range(veces):
        for j in range(veces):
            lienzo.paste(grande, (i * paso, j * paso))

    # Luminancia media del tile: se lleva el fondo a un tono donde la R blanca
    # corte bien, sin lavar la textura.
    muestra = lienzo.convert("L").resize((1, 1), Image.BOX).getpixel((0, 0))
    if muestra < 40:
        # Obsidiana y demas tiles casi negros: se levantan para que se lea la textura.
        factor = max(1.0, min(1.9, 112.0 / max(1, muestra)))
    else:
        # El resto se oscurece hasta ~98 de luminancia; nunca se aclara de mas
        # para que la R blanca siga siendo lo mas claro del icono.
        factor = max(0.50, min(1.0, 98.0 / max(1, muestra)))
    pixeles = [
        (
            min(255, round(r * factor)),
            min(255, round(g * factor)),
            min(255, round(b * factor)),
            255,
        )
        for r, g, b, _ in lienzo.getdata()
    ]
    lienzo.putdata(pixeles)

    # Sombra inferior suave: asienta la textura y deja la R en el centro.
    degradado = Image.new("L", (1, lado))
    for y in range(lado):
        degradado.putpixel((0, y), round(58 * (y / max(1, lado - 1)) ** 1.6))
    negro = Image.new("RGBA", (lado, lado), (0, 0, 0, 255))
    negro.putalpha(degradado.resize((lado, lado)))
    return Image.alpha_composite(lienzo, negro)


def componer(t: Image.Image, lado: int) -> Image.Image:
    base = fondo(t, lado)

    # La R ocupa el 51 % del lado y va un pelin arriba a la izquierda, como en
    # el logo original (centro 118,115 sobre 256).
    r = mascara_r()
    alto = max(6, round(lado * r.height / 256))
    ancho = max(6, round(lado * r.width / 256))
    letra = r.resize((ancho, alto), Image.LANCZOS)
    x = round(lado * (118 / 256) - ancho / 2)
    y = round(lado * (115 / 256) - alto / 2)

    def pegar(imagen: Image.Image, dx: int, dy: int, color: tuple[int, int, int]) -> None:
        capa = Image.new("RGBA", base.size, color + (0,))
        alfa = Image.new("L", base.size, 0)
        alfa.paste(imagen, (x + dx, y + dy))
        capa.putalpha(alfa)
        base.alpha_composite(capa)

    # Sombra proyectada, luego filo rosa (marca) y encima la R blanca.
    difuso = letra.filter(ImageFilter.GaussianBlur(max(0.8, lado / 190)))
    pegar(difuso, max(1, lado // 96), max(1, lado // 72), SOMBRA)
    filo = letra.filter(ImageFilter.MaxFilter(3 if lado >= 48 else 1))
    pegar(filo, 0, 0, ROSA)
    pegar(letra, 0, 0, BLANCO)

    # Marco rosa por dentro de la silueta: deja la pastilla del logo como
    # marca y la textura como relleno.
    alfa = silueta().resize((lado, lado), Image.LANCZOS)
    ancho = max(2, round(lado * 0.035))
    interior = Image.new("L", (lado, lado), 0)
    esc = (lado - 2 * ancho) / lado
    encogida = silueta().resize((max(1, round(lado * esc)),) * 2, Image.LANCZOS)
    interior.paste(encogida, (ancho, ancho))
    aro = ImageChops.multiply(alfa, ImageChops.invert(interior))
    marco = Image.new("RGBA", (lado, lado), ROSA + (0,))
    marco.putalpha(aro)

    # Recorte final con la silueta del logo: mismas esquinas, mismo borde.
    salida = Image.new("RGBA", (lado, lado), (0, 0, 0, 0))
    salida = Image.alpha_composite(salida, base)
    salida = Image.alpha_composite(salida, marco)
    salida.putalpha(ImageChops.multiply(salida.getchannel("A"), alfa))
    return salida


def builds_del_repo() -> list[str]:
    texto = (RAIZ / "src" / "versiones.rs").read_text(encoding="utf-8", errors="replace")
    return re.findall(r'b\("([^"]+)"', texto)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Iconos por version de Rustium")
    parser.add_argument("builds", nargs="*", help="ids a generar (por defecto, todos)")
    parser.add_argument("--lista", action="store_true", help="solo ensena el plan")
    args = parser.parse_args(argv)

    todas = builds_del_repo()
    elegidas = args.builds or todas
    desconocidas = [b for b in elegidas if b not in ERAS]
    if desconocidas:
        print("sin textura asignada:", ", ".join(desconocidas), file=sys.stderr)
        return 2

    SALIDA.mkdir(parents=True, exist_ok=True)
    cache: dict[str, tuple[Image.Image, str]] = {}
    hechos = 0
    hechos_ico = 0

    for build in elegidas:
        indice, prestado = ERAS[build]
        clave = build
        if clave not in cache:
            atlas = atlas_de(build)
            if atlas is None and prestado:
                atlas = atlas_de(prestado)
            if atlas is None:
                print(f"{build}: no hay jar con terrain.png", file=sys.stderr)
                continue
            cache[clave] = atlas
        atlas, origen = cache[clave]

        t = tile(atlas, indice)
        if es_vacio(t):
            # El atlas de esa build todavia no tiene el tile: se cae al que usa
            # la build prestada y, si tampoco, a piedra.
            alterno = ERAS.get(prestado or "", (1, None))[0]
            t = tile(atlas, alterno)
            if es_vacio(t):
                t = tile(atlas, 1)

        for lado in TAMANOS:
            icono = componer(t, lado)
            nombre = f"{build}.png" if lado == 256 else f"{build}_{lado}.png"
            if not args.lista:
                icono.save(SALIDA / nombre, optimize=True)
            hechos += 1
        # Un .ico por build (256/48/32) para accesos directos e instalador.
        if not args.lista:
            componer(t, 256).save(
                SALIDA / f"{build}.ico",
                format="ICO",
                sizes=[(256, 256), (48, 48), (32, 32)],
            )
            hechos_ico += 1
        print(f"{build:22s} tile {indice:2d}  atlas {origen}")

    print(
        f"\n{hechos} PNG y {hechos_ico} ICO en {SALIDA.relative_to(RAIZ)}"
        + (" (simulado)" if args.lista else "")
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
