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
| `0.27_SURVIVAL_TEST` | `c0.27_st` | portado (losas, TNT, araña, lluvia, partículas y alfa) |
| `0.28` | `c0.28_01` | portado (creativo, obsidiana y "Select block") |
| `0.29` / `0.29_01` / `0.29_02` | `c0.29*` | portados (0.28 con `growTrees` off; los reuploads solo cambian la red) |
| `0.30` (creative y survival) | `c0.30-c-1900`, `c0.30-s-1858`, `c0.30_01c` | portados: creativo 0.30-c/0.30_01c y Survival 0.30-s con ovejas y spawner |

No hay jars instalados de `0.0.4a`–`0.0.8a` ni de `c0.0.26`: esas versiones no se pueden carear
contra su código, así que no se tocan sin una fuente primaria.

## 3. Delta medido 0.25 → 0.27

Comparando los dos jars clase a clase, la 0.27 añade:

- **Mobs:** `mob/Spider.class`, `mob/ai/JumpAttackAI.class` y el modelo `d/l` (araña).
- **Entidades:** `item/PrimedTnt.class` (TNT encendida).
- **Bloques nuevos (ids del jar):** 42 bloque de hierro, 43/44 losas, 45 ladrillos, 46 TNT, 47
  librería y 48 adoquín con musgo. El 41 (oro) ya existía en 0.25, aunque allí era un cubo de una
  sola textura y aquí pasa a `d` con arriba 24 y abajo 56.
- **Partículas:** `particles.png`, `SmokeParticle`, `TerrainParticle`, `WaterDropParticle`.
- **Assets:** `mob/spider.png` y `rain.png`.
- **Se pierde:** `item/Sign` y `item/b`, que la 0.25 sí tiene.

**Corrección de la primera medición:** las seis clases `level/tile/o`…`t` no son seis bloques
nuevos. `o` es el líquido en flujo (ids 9/11), `p` la losa, `q` el césped que sustituye a `k`/`c`
(id 2), `r` la flor, `s` la esponja y `t` el brote: cuatro de ellas son clases renombradas de
bloques que la 0.25 ya tiene (y el port ya dibuja desde 0.0.20a). Lo nuevo de verdad son los ids
42–48, la losa como única forma nueva y la TNT (id 46, texturas 8/9/10) con su entidad.

Estado del port: los siete ids (42–48) están en `tiles.rs`; las losas tienen caja de 0,5 en malla y
colisión y se apilan; la TNT enciende al golpe, arde 40 ticks, explota con radio 4 y encadena; y
`classic027` arranca con la paleta de pruebas (B) y ya trae la araña (`Spider`/`JumpAttackAI`,
modelo `d/j` y `mob/spider.png`). Ya están las partículas nuevas, `rain.png` y el parpadeo alfa de la
TNT. Detalle y líneas en `docs/ANALISIS_0.27.md`. Todo se puede leer del jar, sin inventar valores.

## 4. Orden propuesto

1. **0.27_ST** primero: es la base de las demás y su delta está medido arriba. Los cubos nuevos
   ya están; siguen las losas, la TNT, la araña y las partículas.
2. **0.28**, **0.29** y **0.30** ya están portados: las creativas (0.28_01, 0.29*, 0.30-c y
   0.30_01c) y el Survival de 0.30-s con su spawner y sus ovejas. No queda ninguna build de la
   familia Late Classic sin port.
3. Cada paso: descompilar el jar, comparar clase a clase con la versión anterior, portar solo lo que
   cambie y añadir el bin, la entrada del launcher y la fila del README. Sin recortes ni añadidos.
