# Auditoría por versiones — era A (pre-clásico y clásico temprano)

Alcance: `rd-132211`, `rd-132328`, `rd-160052`, `rd-161348`, `mc-161607/616/625/648`
y el clásico temprano hasta `0.0.14a_08` (`c0.0.3a`, `c0.0.9a`, `c0.0.10a`,
`c0.0.11a`, `c0.0.12a` + `_01/_02/_03`, `c0.0.13a` dev, `c0.0.13a_03`,
`c0.0.14a`, `c0.0.14a_08`).

Método: evidencia sacada del jar instalado (descompilado con
`analisis/herramientas/cfr.jar` a `tmp/audita/src11|src12|src13|src14|src25`),
de minecraft.wiki, y del código del port. Nada a ojo: cada fila lleva
clase:línea, enlace o captura. Las capturas salieron con el arnés oculto
(`RD_SMOKE=1 RD_SMOKE_OCULTO=1 … RD_SMOKE_CAPTURA=1`) desde una carpeta limpia
por build, porque el motor lee `level.dat` del cwd igual que el jar.

## Tabla de hallazgos

| build | qué falla | evidencia | tipo | gravedad | estado |
|---|---|---|---|---|---|
| 0.0.12a, _01, _02, _03, 0.0.13a, 0.0.13a_03, 0.0.14a, 0.0.14a_08 | El borde del mundo no era sólido: el jugador podía salir del mapa y caer por el borde. El jar devuelve `true` (sólido) en `Level.isSolidTile` fuera del mundo. Solo 0.24/0.25 activaban `muro_invisible`. | `tmp/audita/src12/com/mojang/minecraft/a/g.java:307` (`a(int,int,int)` → `return true` fuera de rango); wiki Java Edition Classic 0.0.12a ("The player can no longer pass the edge of the map"); port `src/legacy/level.rs` `new_clasico_012_con`/`new_clasico_013a03`/`new_013a_dev`/`new_clasico_014_con` (antes sin `muro_invisible`) | bug | alta | arreglado |
| 0.0.12a_03, 0.0.13a_03 (y con ello 0.0.14a/0.0.14a_08) | El terreno no es 1:1 con el jar: la cota del port usa `dh/8 + d/3` y mar fijo en `SEA_LEVEL`, y los lagos de lava son un añadido propio; el jar mezcla los mapas de ruido 1/0/2/4 y usa `(max-128)/8 + depth/2 - 1`, inundando desde los bordes hasta la cota del agua. | `tmp/audita/src12/com/mojang/minecraft/a/g.java:63-160` frente a `src/legacy/level.rs:330-398`; el propio port lo documenta como aproximación | paridad | media | anotado |
| 0.0.12a_03, 0.0.13a_03, 0.0.14a, 0.0.14a_08 | El agua y la lava se dibujan con la cara superior a 1,0; el jar las deja a 0,9 (`a(0, -0.1, 0, 1, 0.9, 1)`). | `tmp/audita/src14/com/mojang/minecraft/level/a/i.java:27`; port `src/legacy/tiles.rs:398` (`altura` → 1.0) usado en `src/legacy/mesh.rs:181` | paridad | baja | anotado |
| 0.0.12a_03, 0.0.13a_03 | Tamaño de ventana 854x480 fijo en el port; el jar es applet y pinta al tamaño del canvas, que no queda en el jar (necesita el HTML original). | `tmp/audita/src13/com/mojang/minecraft/a/b.java` (`getWidth`/`getHeight`); `src/bin/classic012a03.rs`, `classic013a03.rs` | paridad | baja | anotado (no verificable) |
| 0.0.12a_01, 0.0.12a_02 | Builds reconstruidas: mismo motor y mundo que 0.0.12a, solo cambia el texto de versión. La wiki les da cambios de spawn de mobs y de rendimiento que no dejan rastro en el port. | wiki Java Edition Classic 0.0.12a; `src/bin/classic012a01.rs`, `classic012a02.rs` | paridad | baja | anotado |
| mc-161607, mc-161616, mc-161625, mc-161648 | Sin jar: no verificables. El port no dibuja HUD ni versión, y usa las texturas de 0.0.11a aunque 161625 las cambió. | no hay jar en `%APPDATA%\.minecraft\versions`; wiki Java Edition Alpha v1.0.0 / private alpha; `src/bin/mc1616*.rs` | paridad | baja | anotado (no verificable) |
| c0.0.3a | Sin jar: no se puede comprobar el HUD ni el glifo de la esquina; la wiki sí confirma 640x480, modo construir y el velo del bloque elegido. | wiki Java Edition Classic 0.0.3a; `src/bin/classic003a.rs` | paridad | baja | anotado (no verificable) |
| c0.0.9a, c0.0.10a | Sin jar: fps + chunk updates, velo blanco del bloque elegido y 640x480 verificados solo por wiki; el port los implementa. | wiki Java Edition Classic 0.0.9a y 0.0.10a; `src/bin/classic009a.rs`, `classic010a.rs` | paridad | baja | anotado (no verificable) |
| rd-132211, rd-132328 | Sin capturas PNG: el arnés de imagen vive en `src/legacy/rubydung.rs`, que esta fuera de alcance. Solo hay log de humo correcto. | log en `tmp/audita/logs/`; `src/legacy/rubydung.rs` (no tocar) | mejora | baja | anotado |
| rd-160052, rd-161348 | Sin hallazgos: sombreado 1,0/0,8/0,6 y HUD comprobados; el sombreado raro de rd-160052 se deja igual a propósito porque imita al jar. | `src/legacy/tiles.rs:446` (`factor_cara`); `src/bin/rd160052.rs` | — | — | verificado |

## Comprobado sin hallazgo

- **Agua y lava (tiles)**: índice 13 hasta 0.0.19a y 14 desde 0.0.20a ya estaban
  bien; 0.0.14a_08 usa `u = 14` y lava 30 (`tmp/audita/src14/.../level/a/i.java:20-24`).
- **Sombreado**: arriba 1,0 > frontal 0,8 > lateral 0,6 en `factor_cara`
  (`src/legacy/tiles.rs:446`), igual que `Tile` del jar.
- **Glifo del bloque elegido**: el velo blanco en modo pintar existe y usa el
  texel blanco del atlas (`src/render.rs:2443`, `src/legacy/juego.rs:6970`).
- **HUD 0.0.11a**: versión en (2,2) y fps en (2,12) del jar, mundo 256x256x64,
  salto 0,5, gravedad 0,08, roce 0,91/0,98, suelo 0,7, Escape suelta el ratón,
  Enter guarda, atasco de brillo 1,0/0,8/0,6. Todo igual en el port.
- **Guardado y carga**: `level.dat` crudo con gzip y solo bloques en 0.0.11a y
  0.0.12a_03 (`tmp/audita/src11/.../level/Level.java:46-76`,
  `tmp/audita/src12/.../a/g.java:167-180`); cabecera con MAGIC 656127880,
  versión 1, nombre, autor, fecha y medidas en 0.0.13a_03
  (`tmp/audita/src13/.../a/a.java:128-200`). El port
  (`MAGIC_LEVEL`/`VERSION_LEVEL`, `src/legacy/level.rs:45-47`) coincide.
- **Títulos y versiones**: 0.0.12a_03, 0.0.13a_03 y 0.0.14a_08 coinciden con el
  texto que muestra el port (`titulo_hud`, `src/legacy/juego.rs:693`).
- **0.0.14a_08**: copa en cruz, niebla blanca y sombras en agua/lava, como
  documenta la wiki.
- **Controles**: lista de teclas del jar de 0.0.14a_08 (piedra, tierra, adoquín,
  tablones, arbusto, tronco, hojas, arena, grava) y F/N/R/Y/M/G presentes en el
  port.
- **Estabilidad**: humo de toda la era con rc=0, sin panics ni errores en
  consola (`tmp/audita/logs/`).

## Nota de método

El motor carga `level.dat` del directorio de trabajo igual que el jar. Para
capturas hay que usar una carpeta limpia por build; si se corre desde la raíz
del repo aparece el mundo plano de pruebas y parece que todas las builds
generan lo mismo (falsa alarma ya descartada). También queda en pie que el humo
no imprime mensajes de error del render: la comprobación visual es la captura.

## Resumen

- Hallazgos: 10. Por tipo: 1 bug, 7 paridad, 2 mejora (los "no verificable"
  cuentan como paridad). Por gravedad: 1 alta, 1 media, 8 baja.
- Arreglado: el borde sólido del mundo desde 0.0.12a (test
  `el_borde_del_mundo_es_solido_desde_la_012a`).
- Anotado: terreno aproximado de 0.0.12a–0.0.14a, altura 0,9 de los líquidos,
  tamaño de canvas 0.0.12a_03/0.0.13a_03, builds reconstruidas 0.0.12a_01/_02,
  y todo lo que no tiene jar (mc-1616xx, 0.0.3a, 0.0.9a, 0.0.10a, capturas de
  RubyDung).
- Decisiones para Dani: si merece la pena portar el generador exacto de
  0.0.12a_03/0.0.13a_03, si se baja la altura del agua/lava a 0,9, y si se
  consiguen jars o el HTML original para cerrar los "no verificable".
