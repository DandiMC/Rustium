#!/usr/bin/env python3
"""Audita los assets de un jar de cliente moderno (26.x) sin abrir el juego.

Cuenta lo que un motor tendria que consumir: blockstates y sus variantes,
modelos y sus texturas, texturas de bloque con su tamano, y los paquetes de
datos. Se ejecuta sobre el jar instalado y saca un informe en Markdown.

Uso:
    python auditar_263.py "C:/.../.minecraft/versions/26.3/26.3.jar"
"""
import io
import json
import struct
import sys
import zipfile
from collections import Counter


def png_size(blob):
    if len(blob) < 24 or blob[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    w, h = struct.unpack(">II", blob[16:24])
    return w, h


def main(path):
    z = zipfile.ZipFile(path)
    names = z.namelist()

    def read_json(name):
        try:
            return json.loads(z.read(name))
        except Exception:
            return None

    blockstates = [n for n in names if n.startswith("assets/minecraft/blockstates/") and n.endswith(".json")]
    variants = 0
    multipart = 0
    for n in blockstates:
        data = read_json(n)
        if not isinstance(data, dict):
            continue
        if "multipart" in data:
            multipart += 1
            variants += len(data["multipart"])
        else:
            for key, value in data.get("variants", {}).items():
                variants += len(value) if isinstance(value, list) else 1

    models = [n for n in names if n.startswith("assets/minecraft/models/") and n.endswith(".json")]
    textures_in_models = set()
    parents = 0
    for n in models:
        data = read_json(n)
        if isinstance(data, dict):
            if "parent" in data:
                parents += 1
            for ref in (data.get("textures") or {}).values():
                if isinstance(ref, str):
                    textures_in_models.add(ref)

    block_pngs = [n for n in names if n.startswith("assets/minecraft/textures/block/") and n.endswith(".png")]
    sizes = Counter()
    for n in block_pngs:
        s = png_size(z.read(n))
        if s:
            sizes[s] += 1

    item_pngs = [n for n in names if n.startswith("assets/minecraft/textures/item/") and n.endswith(".png")]
    lang = read_json("assets/minecraft/lang/en_us.json") or {}
    tags = [n for n in names if n.startswith("data/minecraft/tags/block/") and n.endswith(".json")]
    loot = [n for n in names if n.startswith("data/minecraft/loot_table") and n.endswith(".json")]
    recipes = [n for n in names if n.startswith("data/minecraft/recipe") and n.endswith(".json")]
    version = read_json("version.json") or {}

    print(f"# Auditoria de assets: {path}")
    print()
    print(f"- id del jar: `{version.get('id', '?')}`, nombre: {version.get('name', '?')}")
    print(f"- blockstates: **{len(blockstates)}** archivos, **{variants}** variantes ({multipart} con multipart)")
    print(f"- modelos de bloque: **{len(models)}** ({parents} declaran `parent`)")
    print(f"- texturas referenciadas por modelos: **{len(textures_in_models)}**")
    print(f"- texturas de bloque: **{len(block_pngs)}**; tamanos: {dict(sizes)}")
    print(f"- texturas de item: **{len(item_pngs)}**")
    print(f"- claves de idioma (en_us): **{len(lang)}**")
    print(f"- tags de bloque: **{len(tags)}**; loot tables: **{len(loot)}**; recetas: **{len(recipes)}**")
    print()
    print("| Paquete | Archivos |")
    print("|---|---|")
    for prefix in ["assets/minecraft/blockstates/", "assets/minecraft/models/", "assets/minecraft/textures/",
                   "assets/minecraft/shaders/", "data/minecraft/"]:
        print(f"| `{prefix}` | {sum(1 for n in names if n.startswith(prefix))} |")
    print()
    print(f"Total de entradas en el jar: **{len(names)}**")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print(__doc__)
        raise SystemExit(2)
    main(sys.argv[1])
