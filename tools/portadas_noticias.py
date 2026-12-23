"""Portadas verticales de las Novedades del launcher (una por release).

Genera, para cada tag de GitHub (v0.1.0 ... v0.5.7), una tarjeta 360x480 con
material real del repo: la captura del juego o del launcher que toca a esa
version, el icono de su build y su etiqueta. Escribe:

  assets/portadas_noticias/<tag>.png
  src/portadas_noticias.rs   (tabla tag -> bytes PNG para include_bytes!)

Uso: python tools/portadas_noticias.py
"""

import hashlib
import pathlib
import struct

from PIL import Image, ImageDraw, ImageFilter, ImageFont

RAIZ = pathlib.Path(__file__).resolve().parent.parent
COVERS = RAIZ / "assets/covers"
ICONOS = RAIZ / "assets/iconos_version"
NEWS = RAIZ / "assets"
SHOTS = RAIZ / "docs/screenshots"
LOGO = RAIZ / "assets/logo_256.png"
FUENTES = RAIZ / "assets/fonts"
SALIDA = RAIZ / "assets/portadas_noticias"
TABLA_RS = RAIZ / "src/portadas_noticias.rs"

ANCHO, ALTO = 360, 480

# tag: (fuente, badge, etiqueta)
#   fuente: ("cover", id) | ("news", nombre) | ("cap", fichero) |
#           ("special", "logo" | "iconos" | "instalador" | "actualizar")
#   badge: nombre en assets/iconos_version (sin .png) o "logo"
MAPA = {
    "v0.5.8": (("cap", "launcher-home-0.5.8.png"), "logo", "Ajustes y arreglos"),
    "v0.5.7": (("cap", "launcher-importar-0.5.7.png"), "logo", "Importar JAR"),
    "v0.5.6": (("cap", "launcher-skins-0.5.7.png"), "logo", "Skins 64×64"),
    "v0.5.4": (("cover", "classic030c"), "0.30-c", "Jar y launcher"),
    "v0.5.3": (("cover", "classic030s"), "0.30-s", "Jar de Descargas"),
    "v0.5.2": (("cover", "classic03001c"), "0.30_01c", "Bloques que sueltan"),
    "v0.5.1": (("cap", "launcher-servidor-0.5.7.png"), "logo", "Servidor en red"),
    "v0.5.0": (("cap", "launcher-multi-0.5.7.png"), "logo", "Multijugador"),
    "v0.4.14": (("cover", "classic02902"), "0.29_02", "Paridad 0.28–0.30"),
    "v0.4.13": (("cap", "launcher-instancias-0.5.7.png"), "logo", "Página de instancias"),
    "v0.4.12": (("cap", "launcher-alta-0.5.7.png"), "logo", "Alta con scroll"),
    "v0.4.11": (("cover", "classic022a"), "c0.0.22a", "R y M del jar"),
    "v0.4.10": (("cover", "classic021a"), "c0.0.21a", "F, Y, G y Enter"),
    "v0.4.9": (("cover", "classic012a"), "c0.0.12a", "48 builds careadas"),
    "v0.4.8": (("cover", "classic026"), "0.26_SURVIVAL_TEST", "0.26 reconstruida"),
    "v0.4.7": (("cover", "classic029"), "0.29", "0.27–0.30 contra el jar"),
    "v0.4.6": (("cover", "classic025"), "0.25_SURVIVAL_TEST", "0.25 más cerca"),
    "v0.4.5": (("cap", "launcher-play-0.4.5.png"), "logo", "Página de Play"),
    "v0.4.4": (("cap", "launcher-news-0.4.5.png"), "logo", "Raíl del launcher"),
    "v0.4.3": (("cover", "classic012a02"), "c0.0.12a_02", "Arreglo republicado"),
    "v0.4.2": (("special", "iconos"), "logo", "40 binarios"),
    "v0.4.1": (("news", "game"), "0.27_SURVIVAL_TEST", "Lluvia y partículas"),
    "v0.4.0": (("cover", "classic027"), "0.27_SURVIVAL_TEST", "Araña, losas y TNT"),
    "v0.3.19": (("cover", "rd160052"), "rd-160052", "Interfaz original"),
    "v0.3.18": (("cover", "classic024"), "0.24_SURVIVAL_TEST", "Mundos del jar"),
    "v0.3.17": (("news", "044"), "0.24_SURVIVAL_TEST", "Aparición y barra"),
    "v0.3.16": (("news", "039"), "0.25_SURVIVAL_TEST", "Agua, iconos y drops"),
    "v0.3.15": (("cap", "survival025.png"), "0.25_SURVIVAL_TEST", "Como el jar"),
    "v0.3.14": (("cap", "launcher-mundos-0.5.7.png"), "logo", "Fidelidad y borrar"),
    "v0.3.13": (("news", "042"), "c0.0.20a", "Títulos sin la c"),
    "v0.3.12": (("news", "040"), "0.25_SURVIVAL_TEST", "HUD y flores en manchas"),
    "v0.3.11": (("news", "038"), "0.24_SURVIVAL_TEST", "Flores desde 0.24"),
    "v0.3.10": (("news", "first"), "rd-132211", "Preclásicas fuera de beta"),
    "v0.3.9": (("news", "alpha"), "mc-161648", "Aviso experimental"),
    "v0.3.8": (("news", "043"), "0.25_SURVIVAL_TEST", "Creeper y cerdo"),
    "v0.3.7": (("cover", "classic023a"), "c0.0.23a", "Inventario y opciones"),
    "v0.3.6": (("cover", "classic020a"), "c0.0.20a", "Cristal y esponja"),
    "v0.3.5": (("cover", "classic018a"), "c0.0.18a", "Comandos y chat"),
    "v0.3.4": (("cover", "classic015a"), "c0.0.15a", "Niebla blanca"),
    "v0.3.3": (("cover", "classic014a"), "c0.0.14a", "Arena, menas y árboles"),
    "v0.3.2": (("news", "inobtenibles"), "c0.0.12a_03", "Adiós inobtenibles"),
    "v0.3.1": (("cover", "classic013a03"), "c0.0.13a_03", "Agua y lava del jar"),
    "v0.3.0": (("cover", "classic012a01"), "c0.0.12a_01", "Agua y lava"),
    "v0.2.6": (("cap", "launcher-worlds-0.4.5.png"), "logo", "Mundos más seguros"),
    "v0.2.5": (("news", "toast"), "logo", "Captura en tu idioma"),
    "v0.2.4": (("cap", "launcher-capturas-0.5.7.png"), "logo", "Textos y novedades"),
    "v0.2.3": (("news", "classic003a"), "c0.0.3a", "Capturas reales"),
    "v0.2.2": (("news", "shots"), "logo", "La captura se celebra"),
    "v0.2.1": (("cover", "mc161648"), "mc-161648", "Alphas privadas"),
    "v0.2.0": (("news", "020"), "logo", "Nuevo launcher"),
    "v0.1.16": (("news", "classic_hit"), "c0.0.23a", "Selección de 2009"),
    "v0.1.15": (("news", "worlds"), "logo", "Tus mundos"),
    "v0.1.14": (("cover", "rd131655"), "rd-131655", "Cave game"),
    "v0.1.13": (("cap", "zombies-0.1.13.png"), "rd-20090515", "Zombis arreglados"),
    "v0.1.12": (("cap", "launcher-home-0.5.7.png"), "logo", "Rendimiento real"),
    "v0.1.11": (("news", "bush"), "rd-161348", "El arbusto, bien"),
    "v0.1.10": (("news", "walk"), "rd-160052", "El mundo a 20 Hz"),
    "v0.1.9": (("news", "upright"), "rd-160052", "Novedades con imágenes"),
    "v0.1.8": (("cover", "rd161348"), "rd-161348", "Zombi y arbusto"),
    "v0.1.7": (("cover", "rd132328"), "rd-132328", "Cámara original"),
    "v0.1.6": (("news", "zombies"), "rd-20090515", "Zombis que bailan"),
    "v0.1.5": (("cover", "rd20090515"), "rd-20090515", "Arbusto como el original"),
    "v0.1.4": (("news", "cave"), "rd-132211", "Cinco preclásicas"),
    "v0.1.3": (("special", "actualizar"), "logo", "Aviso de actualización"),
    "v0.1.2": (("special", "instalador"), "logo", "Instalador sin idioma"),
    "v0.1.1": (("special", "logo"), "logo", "Licencia y atribución"),
    "v0.1.0": (("cover", "rubydung-rs"), "rd-132211", "Primera versión"),
}

# Recorte de las capturas del launcher: zona util sin la cabecera ni la barra
# inferior, que llevan escrito el numero de version.
CORTES = {
    "launcher-importar-0.5.7.png": (82, 52, 900, 412),
    "launcher-skins-0.5.7.png": (82, 52, 900, 412),
    "launcher-servidor-0.5.7.png": (82, 52, 900, 412),
    "launcher-multi-0.5.7.png": (82, 52, 900, 412),
    "launcher-instancias-0.5.7.png": (82, 52, 900, 412),
    "launcher-alta-0.5.7.png": (82, 52, 900, 412),
    "launcher-mundos-0.5.7.png": (82, 52, 900, 412),
    "launcher-capturas-0.5.7.png": (82, 52, 900, 412),
    "launcher-home-0.5.7.png": (82, 52, 900, 412),
    "launcher-home-0.5.8.png": (128, 64, 1400, 700),
    "launcher-play-0.4.5.png": (360, 0, 1400, 730),
    "launcher-news-0.4.5.png": (360, 0, 1400, 730),
    "launcher-worlds-0.4.5.png": (360, 0, 1400, 730),
}

# Color de acento por epoca (arriba del degradado).
ACENTOS = {
    "0.5": (176, 38, 124),
    "0.4": (196, 46, 96),
    "0.3": (178, 82, 34),
    "0.2": (92, 52, 168),
    "0.1": (26, 122, 116),
}


def fuente(nombre, tam):
    return ImageFont.truetype(str(FUENTES / nombre), tam)


def leer_rgb(ruta):
    b = ruta.read_bytes()
    w, h = struct.unpack("<II", b[:8])
    return Image.frombytes("RGB", (w, h), b[8 : 8 + w * h * 3])


def portada_fuente(fuente_t):
    tipo, nombre = fuente_t
    if tipo == "cover":
        return Image.open(COVERS / f"{nombre}.png").convert("RGB")
    if tipo == "news":
        return leer_rgb(NEWS / f"news_{nombre}.rgb")
    if tipo == "cap":
        return Image.open(SHOTS / nombre).convert("RGB")
    return None


def icono_badge(badge):
    if badge == "logo":
        return Image.open(LOGO).convert("RGBA")
    return Image.open(ICONOS / f"{badge}.png").convert("RGBA")


def recorte_cover(im, w, h):
    """Rellena w x h sin deformar: escala y recorta por el centro."""
    e = max(w / im.width, h / im.height)
    nw, nh = round(im.width * e), round(im.height * e)
    im = im.resize((nw, nh), Image.LANCZOS)
    x = (nw - w) // 2
    y = (nh - h) // 2
    return im.crop((x, y, x + w, y + h))


def recorte_cap(im, nombre, w, h):
    """Recorta la zona util del launcher y la encaja entera sobre un fondo
    desenfocado, para que no se pierda nada de la pagina."""
    if nombre in CORTES:
        im = im.crop(CORTES[nombre])
    fondo = recorte_cover(im, w, h).filter(ImageFilter.GaussianBlur(12))
    fondo = Image.eval(fondo, lambda v: round(v * 0.40))
    e = min(w / im.width, h / im.height)
    nw, nh = round(im.width * e), round(im.height * e)
    fg = im.resize((nw, nh), Image.LANCZOS)
    fondo.paste(fg, ((w - nw) // 2, (h - nh) // 2))
    return fondo


def esquinas(im, radio):
    mask = Image.new("L", im.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, im.width - 1, im.height - 1), radio, fill=255)
    salida = Image.new("RGBA", im.size, (0, 0, 0, 0))
    salida.paste(im, (0, 0), mask)
    return salida


def degradado(arriba, abajo, w, h):
    im = Image.new("RGB", (w, h))
    px = im.load()
    for y in range(h):
        t = y / (h - 1)
        c = tuple(round(arriba[i] + (abajo[i] - arriba[i]) * t) for i in range(3))
        for x in range(w):
            px[x, y] = c
    return im


def envuelve(texto, fnt, ancho):
    lineas, actual = [], ""
    for palabra in texto.split():
        prueba = (actual + " " + palabra).strip()
        if fnt.getlength(prueba) <= ancho or not actual:
            actual = prueba
        else:
            lineas.append(actual)
            actual = palabra
    if actual:
        lineas.append(actual)
    return lineas


# Portadas de estilo nuevo: imagen real a todo el ancho en la franja que
# recorta la carta de Novedades (0.13..0.505), sin logo ni palabra Rustium.
# Debajo solo la version y la fecha.
CARTAS_NUEVAS = {"v0.5.8"}
FECHAS = {"v0.5.8": "21/12/2026"}


def compone_carta(tag, fuente_t):
    base = ACENTOS.get("0.5", (176, 38, 124))
    fondo_arriba = tuple(round(c * 0.42 + v * 0.16) for c, v in zip(base, (16, 12, 20)))
    im = degradado(fondo_arriba, (15, 11, 17), ANCHO, ALTO).convert("RGBA")
    y0 = round(ALTO * 0.13)
    alto_img = round(ALTO * 0.505) - y0
    visual = portada_fuente(fuente_t)
    if visual is not None:
        if fuente_t[0] == "cap" and fuente_t[1] in CORTES:
            visual = visual.crop(CORTES[fuente_t[1]])
        im.paste(recorte_cover(visual, ANCHO, alto_img), (0, y0))
    d = ImageDraw.Draw(im)
    f_v = fuente("LilitaOne-Regular.ttf", 34)
    f_f = fuente("VarelaRound-Regular.ttf", 15)
    d.text((24, 286), tag.lstrip("v"), font=f_v, fill=(255, 255, 255, 255))
    d.text((24, 330), FECHAS.get(tag, ""), font=f_f, fill=(200, 188, 202, 255))
    return im.convert("RGB")


def compone(tag, fuente_t, badge, etiqueta):
    serie = ".".join(tag.lstrip("v").split(".")[:2])
    base = ACENTOS.get(serie, (120, 40, 100))
    semilla = int(hashlib.md5(tag.encode()).hexdigest()[:4], 16)
    matiz = ((semilla % 33) - 16) / 100.0
    acento = tuple(
        max(0, min(255, round(c * (1 + matiz) + (12 if i == 0 else 0)))) for i, c in enumerate(base)
    )
    fondo_arriba = tuple(round(c * 0.42 + v * 0.16) for c, v in zip(acento, (16, 12, 20)))
    fondo_abajo = (15, 11, 17)
    im = degradado(fondo_arriba, fondo_abajo, ANCHO, ALTO).convert("RGBA")

    # Halo suave del acento arriba a la derecha y marca de agua del icono.
    halo = Image.new("RGBA", (ANCHO, ALTO), (0, 0, 0, 0))
    hd = ImageDraw.Draw(halo)
    for r, a in ((150, 26), (105, 24), (64, 22)):
        hd.ellipse((300 - r, 40 - r, 300 + r, 40 + r), fill=acento + (a,))
    marca = icono_badge(badge).resize((250, 250), Image.LANCZOS)
    alfa = marca.getchannel("A").point(lambda v: round(v * 0.10))
    marca.putalpha(alfa)
    halo.alpha_composite(marca, (170, 250))
    im = Image.alpha_composite(im, halo)

    d = ImageDraw.Draw(im)
    logo = Image.open(LOGO).convert("RGBA").resize((28, 28), Image.LANCZOS)
    im.alpha_composite(logo, (16, 15))
    f_marca = fuente("LilitaOne-Regular.ttf", 13)
    txt = "RUSTIUM"
    d.text((ANCHO - 16 - f_marca.getlength(txt), 22), txt, font=f_marca, fill=(255, 255, 255, 110))

    # Imagen principal 328x228.
    x0, y0, iw, ih = 16, 56, ANCHO - 32, 228
    visual = portada_fuente(fuente_t)
    if visual is not None:
        if fuente_t[0] == "cap":
            visual = recorte_cap(visual, fuente_t[1], iw, ih)
        else:
            visual = recorte_cover(visual, iw, ih)
        tarjeta = esquinas(visual, 14)
        im.alpha_composite(tarjeta, (x0, y0))
        d.rounded_rectangle((x0, y0, x0 + iw - 1, y0 + ih - 1), 14, outline=(255, 255, 255, 44), width=1)
    else:
        tipo, nombre = fuente_t
        caja = (x0, y0, x0 + iw - 1, y0 + ih - 1)
        d.rounded_rectangle(caja, 14, fill=(24, 16, 26, 255), outline=(255, 255, 255, 36), width=1)
        if nombre == "iconos":
            ids = sorted(p.name for p in ICONOS.glob("*.png") if not p.stem.endswith(("_32", "_48")))
            cols, lado, hueco = 8, 30, 5
            total_w = cols * lado + (cols - 1) * hueco
            ox = x0 + (iw - total_w) // 2
            oy = y0 + 9
            for i, n in enumerate(ids[:48]):
                ic = Image.open(ICONOS / n).convert("RGBA").resize((lado, lado), Image.LANCZOS)
                cx = ox + (i % cols) * (lado + hueco)
                cy = oy + (i // cols) * (lado + hueco)
                im.alpha_composite(ic, (cx, cy))
        else:
            grande = Image.open(LOGO).convert("RGBA").resize((132, 132), Image.LANCZOS)
            im.alpha_composite(grande, (x0 + (iw - 132) // 2, y0 + 22))
            f_b = fuente("LilitaOne-Regular.ttf", 20)
            if nombre == "instalador":
                pie = "Instalador Windows x64"
            elif nombre == "actualizar":
                pie = "SHA-256 y aviso nuevo"
            else:
                pie = "Launcher y primer port"
            w_pie = f_b.getlength(pie)
            d.text((x0 + (iw - w_pie) / 2, y0 + ih - 44), pie, font=f_b, fill=(255, 255, 255, 225))
            if nombre == "actualizar":
                # Flecha de descarga dibujada.
                cx, cy = x0 + iw - 52, y0 + 44
                d.ellipse((cx - 22, cy - 22, cx + 22, cy + 22), fill=acento + (255,))
                d.line((cx, cy - 11, cx, cy + 6), fill=(255, 255, 255, 255), width=4)
                d.polygon([(cx - 9, cy + 2), (cx + 9, cy + 2), (cx, cy + 12)], fill=(255, 255, 255, 255))

    # Insignia del icono de la build.
    bx, by, bs = 16, 302, 86
    d.rounded_rectangle((bx, by, bx + bs - 1, by + bs - 1), 20, fill=(28, 20, 30, 255), outline=acento + (190,), width=2)
    ic = icono_badge(badge).resize((66, 66), Image.LANCZOS)
    im.alpha_composite(ic, (bx + (bs - 66) // 2, by + (bs - 66) // 2))

    # Etiqueta grande, en 2 lineas como mucho.
    f_e = fuente("LilitaOne-Regular.ttf", 27)
    tx, ty, ancho_t = 116, 306, ANCHO - 116 - 14
    lineas = envuelve(etiqueta, f_e, ancho_t)[:2]
    for i, linea in enumerate(lineas):
        d.text((tx, ty + i * 31), linea, font=f_e, fill=(255, 255, 255, 255))
    return im.convert("RGB")


def main():
    SALIDA.mkdir(parents=True, exist_ok=True)
    usadas = {}
    for tag, (fuente_t, _badge, _et) in MAPA.items():
        if fuente_t[0] in ("cover", "news", "cap"):
            clave = (fuente_t[0], fuente_t[1])
            if clave in usadas:
                raise SystemExit(f"fuente repetida {clave}: {usadas[clave]} y {tag}")
            usadas[clave] = tag
    total = 0
    lineas_rs = [
        "//! Portadas verticales de las Novedades: una por release de GitHub.",
        "//!",
        "//! Las genera `tools/portadas_noticias.py` a partir de material del repo",
        "//! (capturas, portadas de build, iconos de version y capturas del launcher).",
        "",
        "/// Byte PNG de la portada de una release, si la tiene.",
        "pub fn portada(tag: &str) -> Option<(&'static str, &'static [u8])> {",
        "    Some(match tag {",
    ]
    for tag in sorted(MAPA, key=lambda t: [int(p) for p in t.lstrip("v").split(".")], reverse=True):
        fuente_t, badge, etiqueta = MAPA[tag]
        if tag in CARTAS_NUEVAS:
            im = compone_carta(tag, fuente_t)
        else:
            im = compone(tag, fuente_t, badge, etiqueta)
        ruta = SALIDA / f"{tag}.png"
        im.save(ruta, optimize=True)
        total += ruta.stat().st_size
        lineas_rs.append(
            f'        "{tag}" => ("portada-{tag}", include_bytes!("../assets/portadas_noticias/{tag}.png")),'
        )
    lineas_rs += ["        _ => return None,", "    })", "}", ""]
    TABLA_RS.write_text("\n".join(lineas_rs), encoding="utf-8")
    print(f"{len(MAPA)} portadas, {total / 1024:.0f} KB en total")


if __name__ == "__main__":
    main()
