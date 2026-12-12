# Auditoría por versiones — era E (Indev / Late Classic, 0.28–0.30)

Alcance: `0.28_01`, `0.29`, `0.29_01`, `0.29_02`, `0.30-c`, `0.30-s` y
`0.30_01c`. Jars disponibles: los siete (`c0.28_01`, `c0.29`, `c0.29_01`,
`c0.29_02`, `c0.30-c-1900`, `c0.30-s-1858`, `c0.30_01c`), descompilados en
`tmp/audita/srcE-*`. No falta ningún jar de la franja.

Lo abierto de las eras A–D no se repite: se enlaza a `docs/AUDITORIA-era-a.md`
… `-era-d.md`, y al análisis previo `docs/ANALISIS_TARDIA.md`.

## Tabla de hallazgos

| build | qué falla | evidencia | tipo | gravedad | estado |
|---|---|---|---|---|---|
| 0.28_01, 0.29, 0.29_01, 0.29_02, 0.30-c, 0.30_01c | La barra rápida creativa arrancaba con los ids 1–9 (piedra, césped, tierra, adoquín, tablones, arbusto, bedrock, agua, lava). El jar toma los **nueve primeros de su lista `a`**: piedra, adoquín, ladrillos, tierra, tablones, tronco, hojas, cristal y losa de media altura. | `tmp/audita/srcE-c0.28_01/com/mojang/minecraft/d/a.java:22-28` y la lista en `com/mojang/minecraft/a.java:20-60`; port `src/legacy/juego.rs:851-865` | bug | media | arreglado |
| 0.28_01–0.30_01c | Romper un bloque no suena. El jar reproduce `step.` + `SoundType` con volumen `(v+1)/2` y tono `p*0.8` al destruir (y las partículas 4x4x4). | `tmp/audita/srcE-c0.28_01/.../d/b.java:36-46`; `d/c.java:32-40` en `c0.30-s-1858`; port `src/legacy/juego.rs:4612-4636` | bug | media | arreglado (sin volumen/tono propios) |
| 0.28_01–0.30_01c | Orden y contenido de la paleta de "Select block": el jar lista 43 bloques en un orden fijo (piedra, adoquín, ladrillos, tierra, tablones, tronco, hojas, cristal, losa, musgo, arbusto, flores, setas, arena, grava, esponja, telas, menas, hierro, oro, libros, TNT, obsidiana) y **no** incluye césped, bedrock, agua ni lava. El port usa 44 en otro orden (piedra, césped, tierra, adoquín…). | `srcE-c0.28_01/.../a.java:20-60`; registro con ids en `level/tile/a.java:430-660`; port `src/legacy/juego.rs:779-846` | paridad | media | anotado (decisión) |
| 0.28_01–0.30_01c | Ritmo de los líquidos: el jar programa cada celda con retraso **14 ticks** (agua) y **30** (lava) antes de volver a moverse, y la forma sube a 0,9. El port mueve el agua cada tick y la lava cada 3, sin cola por celda. | `srcE-c0.28_01/.../level/tile/i.java:20-33` (ab=14, 30) y `o.java:8-20`; `i.java:30-34` (alto 1,0−0,1); port `src/legacy/level.rs:1252-1298` | paridad | media | anotado (decisión, afecta a todas las eras) |
| 0.28_01–0.30_01c | Generación: el jar usa el generador de Indev (isla, cuevas, suelo por capas y tipos de mundo); el port genera con `new_clasico_024` (el de 0.24/0.25) y solo añade obsidiana. | `srcE-c0.28_01/.../level/b/a.java` (generador); port `src/legacy/juego.rs:1636-1639` | paridad | alta | anotado (decisión) |
| 0.28_01–0.30_01c | Guardado: el jar escribe versión 2 (objeto `Level` serializado) y lee v1 y v2; el port escribe v1 y no lee v2. | `srcE-c0.28_01/.../level/a.java:59,185-188`; port `src/legacy/level.rs:1423-1470` | paridad | media | anotado (ver eras B, C y D) |
| 0.28_01–0.30_01c | El bloque bajo el ratón no se agranda 1,6× ni lleva el resaltado exacto del jar en "Select block"; el port sí pinta un marco. | `srcE-c0.28_01/.../e/d.java:20-60`; port `src/render.rs:5189-5230` | paridad | baja | anotado |
| 0.28_01–0.30_01c | Ventana fija 854x480; el jar es un applet y toma el canvas. | `srcE-c0.28_01/.../MinecraftApplet.java`; port `preparar_tardio` | paridad | baja | anotado (ver era B) |
| 0.28_01–0.30_01c | El port añade navegación con flechas y Enter en "Select block"; el jar solo usa el ratón y las teclas 1–9 para la barra. | `srcE-c0.28_01/.../e/d.java:62-70`; port `src/legacy/juego.rs:2840-2860` | mejora | baja | anotado (se conserva) |
| 0.24, 0.25 | El mismo hueco de sonido/partículas de romper existe en la era D: el jar de 0.25 reproduce `step.` y 64 partículas al destruir; el port solo pinta partículas desde 0.28. | `tmp/audita/srcD-c0.25_05_st/.../e/a.java:33-40`; port `src/legacy/juego.rs:4612-4620` | paridad | media | anotado (fuera de esta era) |

## Comprobado sin hallazgo

- **"Select block" (0.28–0.30).** Panel de 240x150 desde y=30, título centrado
  en y=40, rejilla de **9 columnas** con paso 24 y centros en
  `(ancho/2−108+col*24, alto/2−60+fila*24)`, cubos isométricos con escala 10 y
  la misma cadena de matrices, sin desplazamiento (`e/d.java:15-60`). El port
  usa 9 columnas, 5 filas y esos mismos centros (`src/render.rs:1095-1124`,
  `2280-2310`). Captura oculta de 0.28: panel, título, 5 filas y barra.
- **Clic en "Select block".** El jar copia el bloque a la casilla activa y
  cierra la pantalla (`e/d.java:62-70`); el port hace lo mismo
  (`inventario_sel`, `elegir_del_inventario`).
- **Romper y poner.** Creativo 0.28–0.30: clic izquierdo borra al instante y
  clic derecho coloca si la caja está libre (`d/b.b`, `l.b(0)`/`l.b(1)`); el
  port ya rompe al instante en `es_tardia` y coloca con el derecho. 0.30-s
  mantiene la minería por dureza y el alcance 4, y el port la usa por
  `es_supervivencia`.
- **Partículas al romper.** El jar llama a `Tile.a(Level,x,y,z,ParticleEngine)`
  (4x4x4, 64 partículas) desde `GameMode.b`; el port ya las emite en las builds
  que no son de supervivencia, o sea en toda la era E.
- **HUD y corazones.** 0.28–0.30 creativo: `GameMode.b()` devuelve false, sin
  corazones, puntuación ni flechas; solo versión y barra (`d/a.java:30-32`). El
  port oculta corazones y puntuación en `es_tardia`. 0.30-s pinta corazones,
  `Score:` y `Arrows:` y el port los dibuja desde `gui/icons.png`.
- **Brújula.** No existe en ninguno de los siete jars: la brújula llega después
  de esta franja.
- **Bloques.** 0.28 añade obsidiana (id 49, textura 37, dureza 10 s); el port la
  tiene. 0.29 y 0.29_01/0.29_02 no añaden bloques. 0.30 no añade ninguno más.
- **Modo de arranque.** 0.28/0.29/0.30-c/0.30_01c arrancan en creativo
  (`creativeMode = true`, `growTrees = false` en 0.29+); 0.30-s en supervivencia
  con TNT ×10 en la casilla 8. El port expone el modo de cada jar.
- **Oveja y spawner.** Solo en 0.30-s: `nextInt(6)` con oveja, 16 % periódico,
  tope 320; la oveja pasta 60 ticks, suelta 1–3 lanas al esquilarla y 1–3 setas
  al morir. Comprobado en el jar y en el port.
- **GrowTrees.** 0.29+ apaga el crecimiento de árboles en creativo y el port lo
  reproduce (`usar_crecimiento_arboles(false)`).
- **Estabilidad.** `cargo test --lib` 132 en verde; los siete bins compilan;
  humo oculto de 0.28 y 0.30-s con `SMOKE OK` y captura guardada.

## Resumen

- Hallazgos: 11. Por tipo: 2 bug, 8 paridad, 1 mejora. Por gravedad: 1 alta,
  6 media, 4 baja.
- Arreglados: (1) la barra rápida creativa con los nueve primeros bloques de la
  lista del jar; (2) el sonido de romper bloque en 0.28–0.30 con
  `step.<SoundType>`. Prueba: test de la barra actualizado a la lista del jar,
  `cargo test --lib` en verde y captura oculta de 0.28 donde se ven las casillas
  adoquín, ladrillos, losa y cristal.
- Anotado: orden y contenido de la paleta de "Select block", ritmo de 14/30
  ticks de los líquidos, generador de Indev, guardado v2, resaltado 1,6×,
  ventana fija, navegación extra del port y el sonido/partículas de romper de
  0.24/0.25.
- Decisiones para Dani: (1) reordenar la paleta de "Select block" al orden del
  jar (toca las 16 telas y quita césped, bedrock, agua y lava); (2) ritmo de
  líquidos por celda (14/30 ticks) en todas las eras; (3) portar el generador
  de Indev con isla y tipos de mundo; (4) leer el `level.dat` v2; (5) agrandar
  1,6× el bloque bajo el ratón. Siguen abiertas las 7 de la era C y las 4 de la
  era D.
