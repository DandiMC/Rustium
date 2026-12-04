# 0.27 SURVIVAL TEST: lo que se portó y de dónde sale

Jar: `%APPDATA%\.minecraft\versions\c0.27_st\c0.27_st.jar`, descompilado con CFR.
Todo lo de abajo está leído del jar; donde el port decide algo distinto se dice.

## 1. Bloques nuevos (ids del jar)

La primera medición hablaba de «seis tiles» (`level/tile/o`…`t`), pero cuatro de esas clases son
renombres de bloques que 0.25 ya tiene: `o` es el líquido en flujo (ids 9/11), `q` el césped (id 2),
`r` la flor, `s` la esponja y `t` el brote. Lo nuevo de 0.27 son los ids 42–48:

| id | bloque | clase | texturas (arriba / lados / abajo) | dureza |
|---|---|---|---|---|
| 42 | hierro | `d(42,39)` | 23 / 39 / 55 | 3,0 s (60 ticks) |
| 43 | losa doble | `p(43,true)` | 6 / 5 / 6 | 2,0 s (40) |
| 44 | losa | `p(44,false)` | 6 / 5 / 6 | 2,0 s (40) |
| 45 | ladrillos | `a(45,7)` | 7 / 7 / 7 | 2,0 s (40) |
| 46 | TNT | `j(46,8)` | 9 / 8 / 10 | 0 (sin `a(...)`: se rompe al primer golpe) |
| 47 | librería | `m(47,35)` | 4 / 35 / 4 | 1,5 s (30) |
| 48 | adoquín con musgo | `a(48,36)` | 36 / 36 / 36 | 1,0 s (20) |

El 41 (oro) ya existía en 0.25, pero allí era un cubo de una sola textura; en 0.27 pasa a `d` con
arriba 24 y abajo 56. El port conserva el oro de 0.25 y no lo cambia.

## 2. La losa

- `p` no redefine `render`: la forma sale de la caja que fija el constructor,
  `a(0,0,0, 1,0.5,1)`, y `Tile.render` dibuja el cubo con esos límites (`ag..al`, aquí
  `f5..f10`) y recorta la UV de los lados con `ah`/`ak`. No es una losa de altura completa con
  textura aplastada: la cara lateral enseña **la mitad inferior del tile**.
- La losa doble (43) es un cubo entero; la de media altura (44) es la única con `an = false`.
  `c()` y `a()` devuelven `an`: la de media altura se choca pero **no bloquea la luz**.
- Apilado (`p.a`): si se pone una losa de media altura donde ya hay otra (o sobre otra), pasa a
  losa doble y no se coloca un bloque encima.
- En el port: `tiles::altura` da 1,0/0,5, `Nivel::cubes` recorta la caja de colisión y
  `mesh::construir_filtrado` escala la altura del cubo y la V de los lados, con el culling por
  alturas (un cubo junto a una losa deja ver su mitad).

## 3. La TNT

- El bloque es `j`, id 46. `Tile.destroy` (la variante con `ParticleEngine`) crea un `PrimedTnt`
  en el centro: **golpear la TNT la enciende**. El bloque desaparece y no suelta objeto.
- `PrimedTnt` (item/PrimedTnt.class): caja de 0,98 (`heightOffset` 0,49), `life = 40` ticks,
  gravedad 0,04, roce 0,98 y en el suelo 0,7 horizontal con `yd *= -0,5`. Cada tick suelta una
  `SmokeParticle` en `y+0,6`.
- Al llegar a cero: `Level.explode(null, x, y, z, 4)`. Es la misma explosión del creeper (radio 4,
  daño `(1-d/4)·15+1`, 30 % de drop) más **100 `TerrainParticle` con la textura de TNT**. El port
  reutiliza su `explotar` y añade esas 100 partículas.
- `Level.explode` llama a `Tile.f` de cada bloque roto; en `j` eso crea otra `PrimedTnt`: por eso
  la TNT **encadena**. El port lo hace en el bucle de bloques de `explotar` y suma las nuevas al
  vector tras el tick (si no, se perdían).
- `PrimedTnt.render` dibuja el cubo texturado y después lo repite sin textura con blending aditivo
  (`GL_SRC_ALPHA, GL_ONE`) y alfa 0,4; 0,6 con `life <= 16`; 0,9 con `life <= 2`. El port tiene un
  segundo pase propio (`TNT_ALPHA_SHADER`) con esos mismos valores, y el cubo base sigue siendo el
  texturado.

## 4. Estado en el port

- `tiles.rs`: 42, 43, 44, 45, 46, 47 y 48 con texturas, durezas, nombres y `pintable_027`.
- `mesh.rs`: losas a media altura y culling por altura; `level.rs`: caja de 0,5.
- `tnt.rs`: entidad con la física del jar, la mecha y el cubo.
- `juego.rs`: encendido al romper, tick/render, explosión con 100 partículas y cadena y apilado de
  losas. El jar no tiene inventario, así que el port no abre ninguna paleta con B.
- `classic027` arranca con el atlas de `c0.27_st` y el título `0.27   SURVIVAL TEST`.

La araña ya está: `Spider` mide 1,4×0,9, usa `heightOffset` 0,72 y el modelo `d/j` (cabeza 8³,
cuerpo 10×8×12 y ocho patas de 16×2×2 en `mob/spider.png`); `JumpAttackAI` corre a 0,56 y, si
tiene objetivo, salta con el avance de 0,6 y `yd=0,5` del jar. Da 105 puntos al morir.

La lluvia ya está: `a/d.d(float)` recorre 11×11 columnas, dibuja dos quads cruzados por columna con
UV de `rain.png` y alfa `(1 - (d/5)²)·0,7`; F5 la alterna como la tecla 63 del jar, y cada tick
lanza 50 `WaterDropParticle` en ±4 bloques. Las partículas nuevas también: `SmokeParticle` sale de
cada tick de la TNT y cambia de tile 7→0 en `particles.png`; `WaterDropParticle` usa el tile 16 y
cae 0,06 por tick; `TerrainParticle` lleva el color 0,6 y la gravedad del tile (la TNT, 0). El renderer tiene un pase alfa para `particles.png` y otro para `rain.png`, separados del atlas de
bloques. El jar de 0.27 no tiene inventario; el port ya no abre ninguna paleta con B.

## 5. Cielo y nubes

- `Level.java:78-86`: `skyColor` por defecto `0x99CCFF`, `cloudColor` `0xFFFFFF` y
  `fogColor` `0xFFFFFF`.
- `l.java:509-544`: el color de niebla se mezcla hacia `skyColor` con
  `f6 = 1 - (1 / (4 - distancia))^0.25` y ese mismo valor va a `glClearColor`. Es la misma fórmula
  que 0.24/0.25 y el port la reproduce en `juego.rs`.
- `a/g.java:196-231`: nubes con `clouds.png`, plano a `depth + 2` (66 con el mundo de altura 64),
  celdas de 512, UV `x / 2048` y desplazamiento `(frames + parcial) * 0.03 / 2048`, color
  `cloudColor` sin teñir (el tinte gris es solo con fancy graphics). Después pinta el plano de
  cielo con `skyColor` a `depth + 10`.
- Port: `render.rs` dibuja el plano de nubes a `alto + 2` con la misma textura, el mismo
  desplazamiento y `shade = 1.0`. La condición de las nubes no incluía `es_supervivencia`, así que
  0.26 y 0.27 se quedaban sin ellas; ya está corregido con `hay_nubes`. El plano de cielo también
  se dibuja a `alto + 10` con `0x99CCFF` (un texel de color, porque el jar lo pinta sin textura);
  el `glClearColor` sigue siendo la mezcla de niebla y la niebla del quad lo iguala en el
  horizonte.
