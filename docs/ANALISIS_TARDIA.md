# 0.28–0.30 (Late Classic): lo que se portó y de dónde sale

**Fecha:** 03-12-2026. **Referencia:** los jars instalados en
`%APPDATA%\.minecraft\versions` (`c0.28_01`, `c0.29`, `c0.29_01`, `c0.29_02`,
`c0.30-c-1900`, `c0.30-s-1858` y `c0.30_01c`), descompilados con CFR en
`tmp/c0_28_01/`, `tmp/c0_29/`, `tmp/c0_29_01/`, `tmp/c0_29_02/`,
`tmp/c0_30_c_1900/`, `tmp/c0_30_s_1858/` y `tmp/c0_30_01c/`.

## 1. Qué es esta familia

0.28 y 0.29 son **Late Classic**: el jar que se publica arranca en **creativo**.
El modo Survival existe en el código pero está desactivado; la wiki recuerda que
se podía activar editando `Minecraft.class`. Por eso el port los abre en
creativo, que es lo que hacía el juego que la gente descargaba, y no inventa un
modo supervivencia que el cliente no ofrecía.

La 0.28_01 es la release; 0.29 y sus dos reuploads (`0.29_01`, `0.29_02`) son
las mismas piezas con arreglos de red. La 0.30 sí trae una variante Survival
explícita (`0.30-s`) y un reupload creativo (`0.30_01c`); el port cubre las tres.

## 2. 0.28_01: el delta real

- **Obsidiana (id 49).** `level/tile/a.java`: `new k(49, 37)` con dureza 10 s
  (200 ticks) y textura 37. Es el único bloque nuevo de la familia; 0.27 no lo
  tiene. El port lo añade como `tiles::OBSIDIANA` y a la paleta.
- **Modo creativo.** `d/a.java` activa `level.creativeMode`, borra las entidades
  que no son de creativo y deja la barra con los nueve primeros bloques del
  registro (`d/a.a(Player)`), una unidad de cada uno. `d/a.b()` devuelve false:
  no hay corazones, puntuación ni flechas en el HUD.
- **Controles.** `l.b(0)` (clic izquierdo) llama a `GameMode.a(x,y,z)`, que en
  creativo borra el bloque al instante; `l.b(1)` (derecho) coloca el bloque
  elegido si la caja está libre. No hay alternancia de modo como en 0.0.11a.
- **Alcance 5** (`d/c.d()` devuelve 4 en Survival, pero el creativo no lo baja).
- **Pantalla "Select block"** (`e/d.java`): una rejilla de todos los bloques,
  abierta con la tecla que el jar llama `B`; al hacer clic, el bloque pasa a la
  casilla elegida.
- **Oveja.** `mob/Sheep.java` existe con modelo propio (`a/a`), lana (`a/d`,
  `mob/sheep_fur.png`), pastoreo de 60 ticks que convierte césped en tierra y
  recorta lana (`mob/sheep.png`). Pero **solo se genera en Survival**: el
  `level/b.a` de 0.28 construye los cinco tipos y, por un fallo, añade siempre
  una oveja; ese spawner únicamente corre desde `d/c` (SurvivalMode). En el
  creativo que publica el jar no aparece ninguna.
- **Texturas.** El `terrain.png` de 0.28 cambia las telas grises, la TNT y el
  agua/lava; el port las lee del jar, no las redibuja.

## 3. 0.29: el delta real

- **`growTrees`.** `d/a.a(Level)` pone `level.growTrees = false` y `d/b` lo pone
  a true en supervivencia. `level/tile/r.a` sale antes de comprobar apoyo y luz
  cuando está desactivado: en creativo el arbusto ya no se seca. El port lo
  reproduce con `tiles::usar_crecimiento_arboles(false)` para 0.29–0.30 creativo.
- **Red.** Los ángulos de jugadores se corrigen con `+128` y se añade un paquete
  nuevo. El port no tiene multijugador, así que no hay nada que portar ahí.
- **Título y HUD:** `Minecraft 0.29` y `0.29`; 0.28_01 dice `0.28_01`.

## 4. 0.29_01 y 0.29_02

Solo cambian el protocolo: lluvia conmutable en creativo multijugador, nombres
de jugadores, construir a través de jugadores (0.29_01) y el arreglo de la
desconexión del servidor (0.29_02). En solitario el mundo, los bloques y los
controles son los de 0.29.

## 5. 0.30: creativa y Survival

- **Tres jars, dos modos.** `0.30-c-1900` es el creativo; `0.30-s-1858` es el
  Survival, con spawner, ovejas y TNT; `0.30_01c` es un reupload creativo. El
  port los expone como `0.30-c`, `0.30-s` y `0.30_01c`.
- **Creativo (`d/a`).** Igual que 0.29: `creativeMode = true`, `growTrees =
  false` y borra las entidades que no son de creativo. La paleta sigue siendo
  la de 44 bloques (0.27 + obsidiana).
- **Survival (`d/c`).** Alcance 4, minería por dureza, seta marrón cura 5 y la
  roja quita 3; la barra arranca con los nueve primeros bloques y **TNT ×10 en
  la casilla 8** (`d/c.b(Player)`; el id 46 del jar es el 46 del port).
- **Spawner (`level/b.a`).** Elige con `nextInt(6)` entre zombi, esqueleto,
  cerdo, creeper, araña y **oveja**. Descarta el intento con un 20 % si el
  bloque es sólido, líquido o hay luz, y coloca el mob con la caja libre. La
  primera pasada hace `ancho*alto*fondo/800` intentos (unos 5242 en el mundo
  del port); la periódica, `volumen/64/64/64` (16) con un 16 % por tick y tope
  de 320 mobs.
- **Oveja (`mob/Sheep.java`).** Modelo de 1,4×1,72 con cabeza, cuerpo, cuatro
  patas y una capa de lana (`mob/sheep_fur.png`, UV 0/0, 28/8 y 0/16). `hurt`
  con jugador y `hasFur` suelta 1–3 lanas blancas **sin hacer daño**; `die` da
  10 puntos y 1–3 setas marrones. `Sheep$1` pasta 60 ticks (césped → tierra,
  20 % de recuperar lana) y mueve la cabeza `y += graze*8`, `z -= graze`.
- **Texturas.** 0.30 usa el atlas 014 del port (`c0.30-s-1858/terrain.png`) y
  añade `mob/sheep.png` y `mob/sheep_fur.png` a la tira de pieles.

## 6. Decisiones del port

- **Modo:** los siete bins arrancan en el modo que publica su jar (creativo en
  0.28/0.29/0.30-c/0.30_01c, Survival en 0.30-s). La barra empieza
  con piedra, césped, tierra, adoquín, tablones, arbusto, bedrock, agua y lava
  (ids 1–9), como `d/a.a(Player)`.
- **Pantalla de selección:** se reutiliza la rejilla del port (9 columnas × 5
  filas, 45 casillas para 44 bloques). El jar dibuja cubos isométricos en su
  propia pantalla; la rejilla no es píxel a píxel, y por eso las builds llevan
  BETA.
- **Sin ovejas en creativo:** 0.28/0.29 y 0.30-c no las generan, como el jar;
  solo aparecen en 0.30-s, que es donde el spawner del jar las incluye.
- **Sin guardado propio:** 0.28/0.29/0.30 creativo no escriben `level.dat` en
  el port; el jar tampoco guarda el nivel en creativo de un jugador.

## 7. Verificación

- `cargo test --bin classic025`, `--bin classic027` y `--bin classic028`: 106
  pruebas en verde en cada uno, incluidas `la_familia_tardia_es_028_a_030_creativo`,
  `la_030_s_arranca_con_tnt_y_spawner`, `la_oveja_tiene_lana_y_el_modelo_del_jar`,
  `esquilar_una_oveja_suelta_lana_y_no_hace_dano` y `las_hojas_dibujan_las_caras_entre_ellas`.
  El spawner de 0.25/0.27 ya no es una corona de seis mobs: usa el `maybeSpawnMobs`
  del jar limpio, incluido el 16 % periódico y los `nextInt(1)`.
- `cargo check --bins` (target `x86_64-pc-windows-gnu`, el linker del repo) y
  `cargo check --bin rustium`, sin errores.
- **Captura oculta del arnés** (`RD_SMOKE_OVEJA=2`, sin ventana visible): se ven
  la oveja con lana y la esquilada delante de la cámara, con el HUD y la TNT ×10
  de 0.30-s. Otra captura sin escena forzada confirma que el spawner inicial
  coloca mobs (un esqueleto en la primera prueba). No se ha jugado a mano ni se
  han probado interacciones con teclado/ratón en esta pasada.
