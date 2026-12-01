# Classic restantes: inventario y siguiente paso

**Fecha:** 01-12-2026. **Fuente:** los jars instalados en `%APPDATA%\.minecraft\versions` y el
código de `src/legacy/juego.rs`.

## 1. Lo que ya está

El motor cubre `c0.0.3a` y de `c0.0.9a` a `c0.0.25_SURVIVAL_TEST`, más las seis preclásicas
(`rd-131655` … `rd-161348`) y las cuatro alpha privadas de 1.6. Las Classic marcadas **REC** se
reconstruyeron desde la wiki porque su jar nunca se archivó.

## 2. Lo que falta, con jar original disponible

| Versión | Jar instalado | Estado |
|---|---|---|
| `0.27_SURVIVAL_TEST` | `c0.27_st` | sin port |
| `0.28` | `c0.28_01` | sin port |
| `0.29` / `0.29_01` / `0.29_02` | `c0.29*` | sin port |
| `0.30` (creative y survival) | `c0.30-c-1900`, `c0.30-s-1858`, `c0.30_01c` | sin port |

No hay jars instalados de `0.0.4a`–`0.0.8a` ni de `c0.0.26`: esas versiones no se pueden carear
contra su código, así que no se tocan sin una fuente primaria.

## 3. Delta medido 0.25 → 0.27

Comparando los dos jars clase a clase, la 0.27 añade:

- **Mobs:** `mob/Spider.class`, `mob/ai/JumpAttackAI.class` y el modelo `d/l` (araña).
- **Entidades:** `item/PrimedTnt.class` (TNT encendida).
- **Bloques nuevos:** `level/tile/o` … `level/tile/t` (seis clases) y sus texturas en el atlas.
- **Partículas:** `particles.png`, `SmokeParticle`, `TerrainParticle`, `WaterDropParticle`.
- **Assets:** `mob/spider.png` y `rain.png`.
- **Se pierde:** `item/Sign` y `item/b`, que la 0.25 sí tiene.

Ese delta es la lista de trabajo para la 0.27: ids y durezas de los seis tiles, modelo y piel de la
araña, `JumpAttackAI` (salto y ataque), TNT con su mecha y explosión, y las tres partículas nuevas.
Todo se puede leer del jar, sin inventar valores.

## 4. Orden propuesto

1. **0.27_ST** primero: es la base de las demás y su delta está medido arriba.
2. **0.28**, luego **0.29** (y sus dos builds) y por último **0.30** en sus dos modos.
3. Cada paso: descompilar el jar, comparar clase a clase con la versión anterior, portar solo lo que
   cambie y añadir el bin, la entrada del launcher y la fila del README. Sin recortes ni añadidos.
