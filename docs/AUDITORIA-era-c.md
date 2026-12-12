# Auditoría por versiones — era C (clásico tardío)

Alcance: `c0.0.19a`, `c0.0.19a_06`, `c0.0.20a`, `c0.0.20a_02`, `c0.0.21a`,
`c0.0.21a_01`, `c0.0.22a`, `c0.0.23a`. Jars disponibles: `c0.0.19a_04`,
`c0.0.19a_06-0137`, `c0.0.20a_01`, `c0.0.20a_02`, `c0.0.21a-2008`,
`c0.0.21a_01`, `c0.0.22a_05` y `c0.0.23a_01`. Descompilados en
`tmp/audita/srcC-*`.

Lo abierto de las eras A y B no se repite: se enlaza a
`docs/AUDITORIA-era-a.md` y `docs/AUDITORIA-era-b.md`.

## Tabla de hallazgos

| build | qué falla | evidencia | tipo | gravedad | estado |
|---|---|---|---|---|---|
| 0.0.22a, 0.0.23a | Los pasos no suenan aunque el jugador ande: `actualizar_pasos` salía con `!es_supervivencia(version)` y estas dos builds no son de supervivencia, pero el jar ya trae `walkDist` y `step.` + `SoundType` desde 0.0.22a. Con la puerta en `es_022a` suenan 0.22a, 0.23a y también 0.24/0.25, que ya sonaban. | `tmp/audita/srcC-c0.0.22a_05/com/mojang/minecraft/Entity.java:178-184` (`"step." + this.SoundType.name`), `level/tile/Tile$SoundType.java`; port `src/legacy/juego.rs:3455-3470` | bug | media | arreglado |
| 0.0.19a–0.0.23a | Niebla bajo el agua: el jar usa azul oscuro (0,02 / 0,02 / 0,2) en las ocho builds; el port usa índigo (0,18 / 0,08 / 0,42) desde 0.0.16a_02. El dato de la wiki está marcado "verify". Es el punto 5 de la era B, que ahora queda confirmado en toda la era C. | `srcC-c0.0.19a_04/.../d.java:731-734`; `srcC-c0.0.20a_01/.../d.java:742-744`; `srcC-c0.0.21a_01/.../d.java:755-757`; `srcC-c0.0.22a_05/.../h.java:453-455`; `srcC-c0.0.23a_01/.../k.java:500-502`; port `src/legacy/juego.rs:7140-7161` | paridad | media | anotado (decisión) |
| 0.0.19a–0.0.23a | Guardado: el jar escribe versión 2 con serialización Java de todo el `Level` (bloques, nombre, creador, fecha y spawn); el port escribe versión 1 solo con bloques y metadatos, no guarda el spawn y no puede leer un `level.dat` v2 hecho por el jar. Mismo punto que la era B, ahora en las ocho builds. | `srcC-c0.0.19a_04/.../level/a.java`; `srcC-c0.0.23a_01/.../level/a.java` (`GZIPOutputStream` + `ObjectOutputStream`, p. ej. `srcC-c0.0.22a_05/.../level/a.java:214-217`); port `src/legacy/level.rs:1423-1470` | paridad | media | anotado (ver era B) |
| 0.0.20a–0.0.23a | Ids al guardar y leer: el port usa ids propios (cristal 17, esponja 18, oro 19, telas 20–35) y `id_a_java`/`id_desde_java` solo traducen hasta las hojas. En el jar 0.20a esos números son tronco (17), hojas (18), esponja (19), cristal (20), telas (21–36), dienteleón/rosa/setas (37–40) y oro (41). Un `level.dat` v1 guardado por el port y abierto en el jar sale con bloques cambiados (y al revés, el port lee 19 como oro en vez de esponja). El ida y vuelta interno del port sí se conserva porque deja pasar esos números tal cual. | `tmp/audita/srcC-c0.0.20a_01/.../level/a/a.java:401-603` (registro 1–41); port `src/legacy/tiles.rs:195-215`, `src/legacy/level.rs:1330-1371` | paridad | media | anotado (decisión) |
| 0.0.20a–0.0.23a | Pantalla "Select block": el jar pinta una rejilla de **8 columnas** (32 bloques), título "Select block" en (centro, 40), iconos de 24 px con escala 1,6 en el bloque bajo el ratón y, en 0.20a, un velo a pantalla completa; en 0.21a y siguientes, un panel de 240x150 desde y=30 con un solo resaltado. El port abre una rejilla genérica de 9x4 con velo negro en las seis builds y no pinta el título. | `srcC-c0.0.20a_01/.../b/d.java:22-30` (velo y rejilla); `srcC-c0.0.21a_01/.../b/d.java:29-40` (panel); `srcC-c0.0.22a_05/.../level/a/a/d.java`; port `src/legacy/juego.rs:2884-2890`, `src/render.rs:5189-5230` | paridad | media | anotado (decisión) |
| 0.0.20a–0.0.23a | Orden de la paleta del "Select block": el jar lista piedra, adoquín, tierra, tablones, tronco, hojas, arbusto, dienteleón, rosa, setas, arena, grava, cristal, esponja, oro y las 16 telas; el port usa piedra, césped, tierra, adoquín, tablones, arena, grava, tronco, hojas, cristal, esponja, oro, telas, plantas y menas. | `srcC-c0.0.20a_01/.../a.java:20-52` (lista `a`), `player/c.java:11-15`; `srcC-c0.0.22a_05/.../a.java:20-52`; port `src/legacy/juego.rs:782-800` (`paleta_020`) | paridad | baja | anotado (decisión) |
| 0.0.22a, 0.0.23a | Ritmo de la lava: el jar la retrasa 5 y el programador corre cada 5 ticks; el port pone `lava_cada = 3`. Es el punto del ritmo de líquidos de la era B, confirmado aquí. | `srcC-c0.0.22a_05/.../level/tile/f.java:152` (retraso 5) y `Level.java:320` (pase cada 5); `srcC-c0.0.19a_04/.../level/a/k.java:156`, `Level.java:314`; port `src/legacy/level.rs:204-216` | paridad | baja | anotado (ver era B) |
| 0.0.19a–0.0.23a | Altura 0,9 de agua y lava: las clases de líquido de la era C (`level/a/e.java` en 0.19a, `level/tile/h.java` en 0.22a) no traen ninguna constante de altura nueva; el punto sigue tal como se documentó en la era A/B y abarca también estas builds. | `srcC-c0.0.19a_04/.../level/a/e.java:12-15`; `srcC-c0.0.22a_05/.../level/tile/h.java:12-15`; port `src/legacy/tiles.rs:398` | paridad | baja | anotado (ver era A) |
| 0.0.22a, 0.0.23a | Música ambiental: el jar sortea "calm" cada 300–1200 s y reproduce un OGG que **no va en el jar**: los recursos se descargan de `minecraft.net/resources/` a la carpeta `resources/`. El port no tiene el archivo ni el sorteo. | `srcC-c0.0.22a_05/.../h.java:744`; `srcC-c0.0.23a_01/.../k.java:787`; descarga en `srcC-c0.0.22a_05/.../c.java:70` | mejora | baja | anotado (decisión) |
| 0.0.19a, 0.0.22a, 0.0.23a | Sin jar de la build base (solo `_04`/`_06`, `_05` y `_01`): no verificable; el port les da el mundo y el HUD de la subvariante que sí existe. | `%APPDATA%\.minecraft\versions`; `src/bin/classic019a.rs`, `classic022a.rs`, `classic023a.rs` | paridad | baja | anotado (no verificable) |
| 0.0.19a–0.0.23a | Ventana 854x480 fija en el port; el jar es applet y usa el canvas. Sigue abierto igual que en la era B. | `srcC-c0.0.19a_04/.../d.java:237`; port `preparar_014` | paridad | baja | anotado (ver era B) |

## Comprobado sin hallazgo

- **Barra rápida 0.0.19a.** El jar la saca del array `com.mojang.minecraft.a.a`
  (`a.java:7`): piedra, tierra, esponja, tablones, arbusto, tronco, hojas,
  cristal, grava. `hotbar_019()` tiene ese mismo orden. Geometría: barra
  182x22 en `(ancho/2-91, alto-22)` con UV (0,0), marco 24x22 en
  `(ancho/2-92+casilla*20, alto-23)` con UV (0,22), iconos en
  `(ancho/2-90+casilla*20, alto-16)` con escala 10, `translate(1, 0.5, 0)`,
  `rotate(-30, X)`, `rotate(45, Y)`, `translate(-1.5, 0.5, 0.5)` y
  `scale(-1,-1,-1)` (`srcC-c0.0.19a_04/.../b/a.java:44-78`); el port usa lo
  mismo (`src/render.rs:2194-2220`, `5187-5204`).
- **Barra rápida 0.0.20a–0.0.23a.** El inventario del jugador arranca con los
  nueve primeros bloques de la lista `a`: piedra, adoquín, tierra, tablones,
  tronco, hojas, arbusto, dienteleón, rosa (`player/c.java:11-15` y
  `a.java:20-30`); `hotbar_020()` coincide.
- **HUD de la era C.** Sin corazones, sin burbujas y sin salud: el jar solo
  pinta versión en (2,2), frase de FPS en (2,12), chat, cruz y barra. El port
  deja `hud_corazones`/`hud_aire` en -1 fuera de supervivencia
  (`src/legacy/juego.rs:2613-2632`). Texto: "0.0.19a_04" en las builds base
  (`b/a.java:81`), que es lo que muestra `titulo_hud`.
- **Cielo y nubes.** Cielo (0,5 / 0,8 / 1,0) y plano de cielo a
  `depth+10`; nubes a `depth+2` con `clouds.png`, UV 1/2048 y avance 0,03
  (`srcC-c0.0.19a_04/.../a/g.java:204-233` y `:229`); el port usa esos
  valores y el `clouds.png` del jar (`src/render.rs:4867-4902`).
- **Niebla y luz.** Misma densidad 0,1 en agua y 2,0 en lava (modo EXP2
  `glFogi(2917, 2048)`), y luz 0,4/0,4/0,9 en agua y 0,4/0,3/0,3 en lava
  (`srcC-c0.0.19a_04/.../d.java:939-950`); el port usa 0,1 y
  `fog_lava()` para el resto. Lo único que difiere es el color (fila 2).
- **Bloques y texturas nuevas.** 0.0.19a: esponja (id 19, textura 48) y
  cristal (id 20, textura 49). 0.0.20a: telas 21–36 (texturas 64–79),
  dienteleón 37 (13), rosa 38 (12), seta marrón 39 (29), seta roja 40 (28) y
  oro 41 (40) (`srcC-c0.0.20a_01/.../level/a/a.java:496-605`). El port carga
  el `terrain.png` del jar de cada build y sus texturas coinciden
  (`src/legacy/tiles.rs:195-215`, `src/render.rs:2650-2700`).
- **Plantas.** Dienteleón y rosa son `h` (planta, dos planos cruzados) en
  0.0.20a; el port las dibuja como dos planos y las saca del atlas de la
  build.
- **Mobs.** En toda la era C no hay IA de mobs: `character/Zombie.java` es el
  modelo humanoide que usan los jugadores de red (`NetworkPlayer`), y la tecla
  G en 0.19a–0.23a añade un zombi suelto con tope 256 entidades
  (`srcC-c0.0.20a_01/.../d.java:665`, `srcC-c0.0.22a_05/.../h.java:1004`). El
  port mantiene G con el mismo tope para `c0.0.*` y el modelo humanoide; en
  las capturas de humo los diez zombis son del arnés, no del juego.
- **Sonido de pasos por material.** `step.` + `grass/cloth/gravel/stone/metal/
  wood` con tono aleatorio (`level/tile/Tile$SoundType.java:38`); `tiles::sonido`
  devuelve esos mismos nombres y los OGG se descargan aparte, no van en el jar.
- **Estabilidad.** `cargo test --lib` y las builds de la era compilan; capturas
  ocultas en carpetas limpias (`tmp/audita/w/c_*`).

## Resumen

- Hallazgos: 11. Por tipo: 1 bug, 9 paridad, 1 mejora. Por gravedad: 4 media,
  7 baja.
- Arreglado: el sonido de pasos de 0.0.22a y 0.0.23a (`actualizar_pasos` usa
  `es_022a`, que mantiene 0.24/0.25 y añade las dos builds del jar). En el humo
  oculto con `RD_SMOKE_CAMINA` y `RD_SMOKE_PASOS` salen 5 pasos en 0.0.22a y 4
  en 0.0.23a; 0.0.21a sigue con 0, como el jar.
- Anotado: niebla índigo, guardado v2, ids al guardar, pantalla y orden del
  "Select block", ritmo de la lava, altura 0,9, música ambiental, builds sin
  jar y ventana fija.
- Decisiones para Dani: (1) quitar el índigo bajo el agua en toda la familia
  0.0.16a_02–0.0.23a (el jar manda); (2) leer/escribir el `level.dat` v2 y
  guardar el spawn; (3) unificar los ids del port con los del jar desde
  0.0.19a (esponja/cristal/telas/oro) para que los mundos se abran en ambos;
  (4) rehacer la pantalla "Select block" de 0.0.20a–0.0.23a como el jar
  (8 columnas, título y orden de la lista); (5) ritmo de la lava; (6) altura
  0,9; (7) si se quiere la música "calm", conseguir el OGG de
  `minecraft.net/resources/`.
