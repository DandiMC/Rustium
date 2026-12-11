# Rustium: verificación y corrección (28-11-2026)

Esta pasada responde a una duda concreta: **¿las flores de 0.0.20a existieron o las inventó el port?** y, alrededor, comprueba build por build qué se puede carear contra un original y qué no. Los fallos que aparecieron se corrigieron el mismo día; donde dice "corregido" hay código y una captura que lo respalda.

No es una comparación fotograma a fotograma de las 39 builds. De las 39, solo **8 conservan jar**, **2 tienen build de desarrollo**, **1 solo vídeo** y **28 son reconstrucciones** cuya referencia es la Minecraft Wiki.

## 1. Las flores: sí existieron

**No son un invento.** `0.0.20a` (20 de junio de 2009) añadió rosas y dientes de león junto a las 16 telas, el bloque de oro, las setas y el inventario. La propia wiki recoge los registros de IRC del mismo día: `FLOWERS :D`, `pretty flowers`.

- https://minecraft.wiki/w/Java_Edition_Classic_0.0.20a
- https://minecraft.wiki/w/Flower
- https://minecraft.wiki/w/Dandelion

La wiki documenta además que las flores **decayeran a oscuras**, que se llamaban internamente `flowerYellow` (diente de león) y `flowerRed` (rosa), y que en `0.0.24` dejaron de decaer.

### Qué era inventado y qué se ha corregido

1. **El dibujo de las flores: corregido.** El jar `c0.0.20a_01` sí se conserva y su `terrain.png` trae la rosa (tile 12), el diente de león (13), la seta roja (28) y la marrón (29) con píxeles reales de Mojang. El port **los pintaba a mano encima** del atlas importado: `parchear_atlas_019` se ejecutaba siempre para 0.0.19a–0.25 y sobrescribía cristal, esponja, oro, las dieciséis telas, las cuatro plantas y las flechas con su propio pixel art. Se ha borrado esa función y de paso el atlas `survival` paralelo: ahora esos tiles salen tal cual del `terrain.png` del jar (oro 40, esponja 48, cristal 49, telas 64–79, rosa 12, diente de león 13, setas 28/29) y el mapeo de ids es el índice real del atlas. Careo píxel a píxel de los 42 tiles que usa cada versión: idénticos al jar en `c0.0.19a_04`, `c0.0.19a_06`, `c0.0.20a_01`, `c0.0.21a_01`, `c0.0.23a_01`, `c0.24_st_03` y `c0.25_05_st`.

   La única textura que no vive en el `terrain.png` es la flecha: 0.24/0.25 la traen en `item/arrows.png` y ahora se copia de ahí la silueta de 16×5 px (filas 0–4 la del jugador, 10–14 la del esqueleto, tal como las dibuja `Arrow.render$2a8c5a`) a los tiles 87/88 del atlas. El quad de la partícula usa solo esas cinco filas y mide 0.9 × 0.281 bloques, la misma proporción que el arma del original (`glScalef(0.05625)` sobre 16 unidades).

2. **La generación natural: corregido.** El port sembraba flores y setas al crear el mundo desde `0.0.20a`, y lo heredaba en `0.0.21a`–`0.0.23a`. La wiki sitúa la generación natural en **`0.24`**. Ahora `new_clasico_020` no siembra y `new_clasico_024` es quien siembra, con `plantas_no_decauen = true`. En `0.0.20a`–`0.0.23a` las flores se colocan desde el inventario, no aparecen solas.

3. **Las reglas de apoyo: corregido.** La wiki dice que las flores se podían poner sobre cualquier bloque, incluso lava, encima de otra flor, y que flotaban al romper el bloque de abajo. El port las destruía si no tenían hierba o tierra. Ahora las flores no exigen apoyo: solo se marchitan a oscuras hasta `0.0.24`.

4. **Las setas: corregido.** Antes de `0.0.24` exigen tierra o hierba; desde `0.0.24` exigen piedra, adoquín o grava y dejan de marchitarse a oscuras. La siembra en cuevas también empieza en `0.0.24`, y usa la misma regla de apoyo (`soporte_seta`) que el tick: no deja setas sobre tierra que el tick vaya a borrar.

5. **Las pieles de los mobs: corregido.** Los jars `c0.24_st_03` y `c0.25_05_st` traen `mob/zombie.png`, `mob/skeleton.png`, `mob/creeper.png` y `mob/pig.png`, todas de 64×32, pero el port cargaba **solo** `char.png` y se la ponía a los cuatro tipos: zombi, esqueleto, creeper y cerdo salían con la cara y la camiseta de Steve. Ahora `legacy/juego.rs` empaqueta las cinco pieles en una tira horizontal de 320×32 (`char.png`, `mob/zombie.png`, `mob/skeleton.png`, `mob/creeper.png`, `mob/pig.png`) y cada tipo suma su trozo de 64 px a la `u` del modelo (`Zombie::piel`, con `entity::fijar_ancho_piel`), así que las UV siguen siendo las del original y la textura se muestrea con `GL_NEAREST`, sin repintar nada. Si el jar no trae la de un mob, ese tipo repite a Steve. El cuerpo del cerdo además usaba el trozo (16,16), que en `pig.png` es de otro modelo: ahora es la caja 10×16×8 en (28,8) girada 90° sobre x, como en el original, y se ve el lomo rosado con las patas. Captura de careo con los seis mobs en fila (0.25): zombi verde, esqueleto, creeper y cerdo, cada uno con su piel del jar.

6. **El movimiento de los mobs: corregido a medias.** El port aplicaba a `0.24`/`0.25` un "25 % más rápidos" multiplicando `xd` y `zd`, pero en esta entrega `zd` es la **vertical** (la `yd` del original): el ×1.25 reponía justo lo que la gravedad quitaba, así que los mobs se quedaban suspendidos y subían al saltar, y se los veía volar dando vueltas. Ahora el refuerzo solo toca `xd`/`yd` (horizontal) y solo con `e.on_ground`. Además los mobs aparecían a la altura del jugador (`z + 2.0`) y se los veía caer del cielo girando durante los primeros segundos: ahora se crean sobre la superficie de su columna (`altura_superficie`), tanto al empezar como al reaparecer. Medido con el arnés (900 fotogramas, semilla fija) antes y después: antes tres de seis mobs iban con `zd` positivo y hasta 2,7 bloques sobre el suelo; después el máximo es ~1,2 bloques, que es el vértice del salto vanilla, y ninguno gana altura.

   **Estado:** ese `Fisica::ZOMBI_LEGACY` ya se sustituyó por `BasicAI`/`Mob.travel` del jar: salto
   `yd = 0.42` al 1 %, roce de suelo 0,6, giro `yRotA = (rand-0.5)*60` al 4 % con decaimiento 0,9 y
   sin refuerzo de velocidad (`BasicAI.java:63-69,86-90`). Solo queda en las builds preclásicas. El
   careo completo está en `docs/ANALISIS_0.25.md`, apartado 2.

## 2. El alcance de construcción: corregido

`docs/COMPARACION.md` decía "alcance 256". El código tenía `let alcance = if es_021a { 256.0 } else { 200.0 }`, pero ese número nunca se alcanzaba: el raycast salía en cuanto la posición abandonaba `player.bbox().grown(3, 3, 3)`, así que el alcance efectivo eran unos **3 bloques**.

Ahora hay una función explícita, `alcance_construccion`:

| Builds | Alcance |
|---|---|
| Hasta `0.0.20a` | 3 bloques |
| `0.0.21a`–`0.0.23a` | **5 bloques** (lo que documenta la wiki) |
| `0.24` y `0.25` | **4 bloques** (la wiki dice que baja 1) |

- https://minecraft.wiki/w/Java_Edition_Classic_0.0.21a
- https://minecraft.wiki/w/Java_Edition_Classic_0.24_SURVIVAL_TEST

## 3. Las seis tarjetas de Novedades

| Tarjeta | Build | Qué enseña | Veredicto |
|---|---|---|---|
| 0.3.3 | `c0.0.14a` | costa, arena, árboles | Coherente con la wiki; generador aproximado. |
| 0.3.4 | `c0.0.15a` | árbol plano | **Texturas prestadas:** se usa el atlas de `0.0.14a`. |
| 0.3.5 | `c0.0.17a` | colinas | Coherente con el terreno heredado; sin referencia visual. |
| 0.3.6 | `c0.0.20a` | isla, barra rápida | **Regenerada sin flores naturales** tras el arreglo; el texto no habla de flores. |
| 0.3.7 | `c0.0.23a` | isla, barra rápida | **Regenerada sin flores naturales**; el menú sigue siendo propio. |
| 0.3.8 | `0.25` | salud, puntuación, flores | Correcto: `0.24` ya genera flores naturalmente. |

Las capturas nuevas se hicieron con `RD_POS=128,128,64 RD_ROT=0,-25 RD_FIJA=1`, ventana oculta y las mismas banderas del arnés (sin techo, nubes ni zombis).

## 4. Las 39 builds

**Base:** JAR = se conserva el jar; DEV = build de desarrollo; VÍDEO = solo vídeo; REC = reconstruida desde la wiki.

| Build | Base | Qué documenta la wiki | Qué hace el port | Estado |
|---|---|---|---|---|
| `rd-131655` | VÍDEO | Cave game: 256×64×256, hierba, roca, cuevas, sin colocar bloques | Reconstruido desde el vídeo | Sin referencia: no hay jar |
| `rd-132211` | JAR | Mundo plano, colocar/romper, velo del bloque apuntado | Motor del port con el jar | **1:1** (careo byte a byte) |
| `rd-132328` | JAR | Primer mob (zombi) | Mundo 1:1; zombi de cubos | **1:1 salvo el mob** |
| `rd-20090515` | JAR | Partículas, tierra/madera, cruz, cubo del HUD, colinas | Motor del port con el jar | **1:1** (careo byte a byte) |
| `rd-160052` | JAR | Partículas al romper | Mismo jar que 20090515 | **1:1** |
| `rd-161348` | JAR | Mismo jar; cruz más gruesa, ventana | Hereda mundo y HUD | **1:1 en mundo/HUD**; cambios de UI sin carear |
| `mc-161607` | REC | Escape suelta el ratón, 1024×768 | Solo se simula el cambio | Sin referencia |
| `mc-161616` | REC | Y invierte el eje del ratón | Solo se simula | Sin referencia |
| `mc-161625` | REC | Arreglo de texturas y del invertido | Se usan texturas de `0.0.11a` | Sin referencia |
| `mc-161648` | REC | Arreglo del retardo del ratón | Solo se simula | Sin referencia |
| `c0.0.3a` | REC | Cuevas bajo tierra | Generador aproximado | Sin referencia |
| `c0.0.9a` | REC | Modo construcción, 640×480, contador | Reconstruido sobre `0.0.11a` | Sin referencia |
| `c0.0.10a` | REC | Escape solo suelta el ratón | Cambio simulado | Sin referencia |
| `c0.0.11a` | JAR | Primera Classic conservada; NoiseMap, cuevas, HUD | Es la base del motor del port | Parcial: el jar no se ejecuta |
| `c0.0.12a` | REC | Océano, islas, lagos de lava, bedrock, nadar | Generador aproximado | Parcial; lava plana sin jar de `0.13a_03` |
| `c0.0.12a_01` | REC | Reinicio de mobs al crear nivel | Cosmético | Parcial |
| `c0.0.12a_02` | REC | Rendimiento | Mismo `0.0.12a` | Parcial |
| `c0.0.12a_03` | JAR | Guardado y rendimiento | Motor compartido | Parcial |
| `c0.0.13a` | DEV | 854×480, mundo 32×512×64, menú de pausa | Build de desarrollo | Parcial: no es la release perdida |
| `c0.0.13a_03` | JAR | Sin lagos de lava sobre el mar | Agua/lava del jar | Parcial |
| `c0.0.14a` | REC | Arena, grava, menas, árboles, nubes, niebla | Generador aproximado | Parcial |
| `c0.0.14a_08` | DEV | Copa en cruz, niebla blanca, sombras | Parcial | Parcial |
| `c0.0.15a` | REC | Test multijugador, grava bajo el agua, roble pequeño | Sin multijugador | Parcial; **atlas de `0.0.14a`** |
| `c0.0.15a_01` | REC | Interpolación de cliente | No simulada | Parcial |
| `c0.0.15a_02` | REC | Animaciones corregidas | Solo animación local | Parcial |
| `c0.0.16a` | REC | Chat, `/broadcast`, `/kick` | Comandos adaptados a un jugador | Parcial |
| `c0.0.16a_02` | REC | Niebla índigo bajo el agua | Implementada | Parcial |
| `c0.0.17a` | REC | Tab con jugadores, registro de chat | Solo jugador local | Parcial |
| `c0.0.18a` | REC | `/teleport` | Variante por coordenadas | Parcial |
| `c0.0.18a_02` | REC | Caracteres `\`, `\|`, `@`, `$` | Implementados | Parcial |
| `c0.0.19a` | REC | Cristal, esponja, oro, barra rápida, líquidos animados | Tiles dibujados por el port | Parcial |
| `c0.0.19a_06` | REC | Corrección del temporizador | Implementada | Parcial |
| `c0.0.20a` | REC | Inventario, 16 telas, flores, setas, oro, bedrock | Flores y setas colocables; **no las siembra**; sprites del port | Parcial; sprites no originales |
| `c0.0.20a_02` | REC | Transparencia del agua | Implementada | Parcial |
| `c0.0.21a` | REC | Inventario gris, andar con él abierto, auto-clic, alcance 5 | Alcance 5 | Parcial; UI propia |
| `c0.0.22a` | REC | Sonidos Ogg, música de C418, lava más lenta | Sonidos sintetizados; sin música | Parcial |
| `c0.0.23a` | REC | Opciones, controles, menú de pausa | Menú propio; sin flores naturales | Parcial |
| `0.24_SURVIVAL_TEST` | REC | Salud, flechas, mobs, drops, cuevas, flores/setas naturales | Siembra plantas y no decaen a oscuras | Parcial; familia simplificada; texturas de `c0.24_st_03` |
| `0.25_SURVIVAL_TEST` | REC | Guardado, puntuación arriba a la derecha, flechas tras 1 s | Implementado | Parcial; texturas de `c0.25_05_st` |

Las dos Survival Test se publicaron en el launcher de Mojang con otro id: `c0.24_st_03` y `c0.25_05_st`. El launcher reconoce ambos ids para el punto verde y el juego carga su `terrain.png` sin recolocar nada: los índices del port para flores, setas, telas y flechas son los del atlas real, y comprobado con el jar de 0.25 (256×256) coinciden píxel a píxel.

## 5. Lo que no se puede verificar

- **28 builds no tienen jar.** Su referencia es la wiki y, como mucho, una captura o un vídeo. Decir que "se ven igual" sería mentir: se puede decir que implementan lo documentado, no que coincidan píxel a píxel.
- **`rd-131655` no tiene jar.** Su mundo se reconstruyó desde el vídeo.
- **Las builds sin jar no tienen textura original.** `0.0.15a`–`0.0.18a` usan su propio `terrain.png` cuando el jar está instalado y, si no, el de `c0.0.14a_08` prestado; las reconstruidas sin jar alguno caen en `generate_atlas`, que sí es una textura de reemplazo del port (declarada como tal en el código).
- **Mundos de otra versión en 0.0.11a–0.0.13a.** Si se abre en una versión antigua un mundo guardado por 0.0.14a o posterior, sus bloques nuevos (arena, grava, menas, tronco, hojas, flores y setas) no existen en el atlas de esa versión. El port los copia de `c0.0.14a_08` y `c0.0.20a_01` cuando esos jars están instalados; sin ellos, esos bloques siguen sin textura. No se ha comprobado contra el jar original, porque esa mezcla no era posible en 2009.
- **Flechas de 0.26–0.30-s.** Hasta 0.4.9 solo 0.24 y 0.25 copiaban `item/arrows.png`; en 0.26, 0.27 y 0.30-s la flecha usaba un tile vacío. Ahora se copia también en esas tres builds, con el jar de cada una.
- **La comparación visual de las 39 no se ha hecho.** Esta pasada es documental + código + capturas puntuales; no es un A/B de 39 fotogramas.
- No se ha ejecutado el jar original de las Classic: el motor que corre es el del port.

## 6. Cómo se ha comprobado

```bash
# Ficha de las 39 builds desde la wiki (API de minecraft.wiki)
python tmp/wiki/fetch_versions.py

# Tests del binario que comparte level/tiles/juego
cargo +stable-x86_64-pc-windows-gnu test \
  --target x86_64-pc-windows-gnu --bin classic025
# 51 passed

# Captura de 0.0.20a tras el arreglo (sin flores naturales)
cd tmp/ver/020aw
RD_SMOKE=1 RD_SMOKE_OCULTO=1 RD_SMOKE_CAPTURA=1 RD_SMOKE_SIZE=960x540 \
RD_SEED_FIJO=1 RD_SMOKE_SIN_TECHO=1 RD_SMOKE_SIN_NUBES=1 \
RD_SMOKE_SIN_ZOMBIS=1 RD_POS=128,128,64 RD_ROT=0,-25 RD_FIJA=1 \
../../../target/x86_64-pc-windows-gnu/pequeno/classic020a.exe

# La misma captura con 0.24: la isla vuelve a tener flores
```

Código corregido:

- `src/legacy/level.rs`, `new_clasico_020` (sin siembra), `new_clasico_024` (siembra desde 0.24) y `soporte_seta` (regla compartida con el tick).
- `src/legacy/tiles.rs`, `tick`: flores sin apoyo; setas con tierra/hierba hasta 0.24 y piedra/adoquín/grava desde 0.24.
- `src/legacy/juego.rs`, `alcance_construccion` y `raycast`: 3 / 5 / 4 bloques.
- `assets/news_036.rgb` y `assets/news_037.rgb`: capturas nuevas sin flores naturales.

## 7. Pasada 0.3.12

- `src/render.rs`: corazones de 9×9 en `y=208`, barra de 182×22 en `y=218`, iconos dentro de las casillas, panel oliva de `gui.png` y `Arrows:` en `centro+8`.
- `src/legacy/juego.rs`: títulos exactos del jar (`0.0.20a_01`, `0.0.21a_01`, `0.0.23a_01`, `0.24_SURVIVAL_TEST_03`, `0.25_05   SURVIVAL TEST`), sin fps/chunks en 0.23a/0.24/0.25.
- `src/legacy/level.rs`: flores en manchas `w*h/3000` con 10 ramas de 5 pasos.
- `src/legacy/tiles.rs`: rosa 12, diente de león 13, seta roja 28 y seta marrón 29 desde el `terrain.png` de 0.24/0.25.
- Capturas nuevas: `assets/news_039.rgb` (HUD de 0.25), `news_040.rgb` (flores en 0.24) y `news_041.rgb` (título de 0.23a).
- Tests: 51 pasan. La mano en primera persona de 0.24/0.25 sigue sin dibujarse y queda documentada en `COMPARACION.md`.

## 8. Pasada 0.3.13

- `src/legacy/juego.rs`: `titulo_hud` quita el prefijo `c` de todas las Classic y resuelve los sufijos de los reuploads (`0.0.19a_04`, `0.0.20a_01`, `0.0.20a_02`, `0.0.21a_01`, `0.0.22a_05`, `0.0.23a_01`).
- Comprobado en captura: 0.0.17a muestra `0.0.17a`, no `c0.0.17a`; 0.0.19a muestra `0.0.19a_04`, no `c0.0.19a`.
- `assets/news_042.rgb`: captura de la tarjeta 0.3.13.

## 9. Careo con la wiki, build por build (9-12-2026)

Esta pasada recorre las **48 builds del port** una por una contra su ficha de la Minecraft Wiki: texto
de *Additions / Changes / Removals / Fixes* y la imagen de la ficha. No hay captura fotograma a
fotograma: se compara lo que la wiki **documenta** con lo que el codigo **hace**.

**Como se hizo.** Las 48 fichas se descargaron por la API de minecraft.wiki a `tmp/wiki/<build>.wiki`
(`tmp/` esta en `.gitignore`); el resumen por build lo escribe `tmp/wiki/extract.py` en
`tmp/wiki/resumen.txt`. Las 31 builds con imagen de ficha se bajaron a `tmp/wiki/img/` y se miraron en
un contact sheet (`tmp/wiki/contact.png`). El contraste de comportamiento se hizo en
`src/legacy/juego.rs`, `src/legacy/tiles.rs`, `src/legacy/level.rs`, `src/render.rs` y `src/bin/*.rs`.
Ninguna build se ejecuto en esta pasada.

### 9.1 Lo que la wiki confirma

| Familia | Lo que dice la wiki | Estado en el port |
|---|---|---|
| `rd-131655` (Cave game tech test) | 256x64x256, hierba y roca, cuevas, no se rompe ni se coloca, R reaparece en Y=74 | Reconstruido; el codigo de `src/bin/rd131655.rs` hace exactamente eso |
| `rd-132211` | Mundo plano Y=0..43, limite de altura 64, izquierdo coloca, derecho rompe, velo en la cara apuntada, guarda con Enter | Portado; es lo que hace `src/main.rs` |
| `rd-132328` | Solo añade el mob humano | Portado; el zombi de cubos es lo unico reconstruido (ya documentado) |
| `rd-20090515` | Adoquin, tierra, tablones, teclas 1-4, preview arriba a la derecha, 10 mobs, G suelta mobs, colinas | Portado; pantalla completa y sapling corregidos (9.5) |
| `rd-160052` | Va **despues** de `rd-20090515`; anade 64 particulas al romper | Portado (64 particulas, `particula.rs`) |
| `rd-161348` | Sapling con la tecla 6, ventana otra vez, particulas de cara al jugador, cruz mas gruesa, preview girado | Portado; cruz y preview corregidos (9.5, aproximados) |
| `c0.0.3a` | Solo cuevas bajo tierra | Portado |
| `c0.0.9a` | El derecho alterna poner/romper, velo blanco en las seis caras, 640x480 | Portado |
| `c0.0.12a` | Oceano sin borde, islas, lagos de lava, bedrock, nadar, niebla naranja bajo la lava | Portado; F recorta la distancia de dibujado y N genera un nivel (9.5) |
| `c0.0.13a` | 854x480, Escape abre pausa, mantener R ya no cicla | Portado; contorno negro anadido (9.5) |
| `c0.0.14a` | Arboles, nubes, niebla lineal, tecla central copia el bloque, repetir cada 0,25 s, nueve bloques | Portado; R reaparece en el spawn fijo (9.5) |
| `c0.0.14a_08` | Copa en cruz, niebla blanca, sombras en agua y lava | Portado |
| `c0.0.15a` (MP1) | Grava solo bajo el agua, lava mas brillante y lenta, texturas y arbol nuevos | Portado |
| `c0.0.18a_02` | Acepta `\`, `\|`, `@` y `$`, y la `I` ya no parece una `l` | El juego acepta los cuatro (la `I` no se ha comprobado) |
| `c0.0.19a` | Cristal, esponja, oro, barra rapida, liquido animado, tope de 100 fps | Portado |
| `c0.0.21a` | Inventario gris, andar con el abierto, alcance 5 | Portado |
| `0.24_SURVIVAL_TEST` | 20 de vida, flechas, ahogo con burbujas, puntuacion al morir 100/100/250/10, sin caja blanca, cielo #99CCFF | Portado; daño por caida del jugador anadido (9.5) |
| `0.25_SURVIVAL TEST` | Guardado, puntuacion arriba a la derecha, flechas que dañan tras 1 s, no golpear a traves de paredes | Portado |
| `0.27_SURVIVAL TEST` | Brazo a un golpe por segundo, 80/120/200/105, arreglo de la araña con lluvia | Portado |
| `0.28`-`0.30` | Creativo otra vez, alcance 5, copiar bloque, guardado local, ovejas | Portado; spawner de ovejas anadido (9.5) |

### 9.2 Diferencias encontradas

**Estado (9-12-2026):** los puntos 1 a 11 ya estan corregidos en el codigo; el detalle de cada
arreglo esta en el apartado 9.5. Los puntos 12 y 13 siguen abiertos porque piden multijugador o
builds que no existen, no un cambio de codigo.

1. **`rd-20090515` sin pantalla completa.** La wiki le da "Fullscreen mode" y a `rd-161348` "windowed mode
   again". El port solo pone pantalla completa a `rd-160052` (`src/legacy/juego.rs:4076`), asi que
   `rd-20090515` abre en ventana. **Y sobra el sapling:** la wiki lo data en `rd-161348`, pero el port
   deja plantar el arbusto con la tecla 6 tambien en `rd-20090515` (`juego.rs:158`).
2. **`rd-160052` sin la tecla G.** El codigo trata `rd-160052` como el build *anterior* a
   `rd-20090515` (`juego.rs:4460`: "rd-160052, el build anterior, no la tiene") y le quita la G. La wiki
   ordena al reves: `rd-20090515` (15 may, 22:25) → `rd-160052` (15 may, 22:42) → `rd-161348`. La G
   nace en `rd-20090515` y sigue en `rd-160052`.
3. **`rd-161348` con la cruz y el preview de `rd-20090515`.** La wiki da a `rd-161348` una cruz mas
   gruesa y el preview de la esquina girado; el port reparte la cruz de 17 px a `rd-160052` y deja a
   `rd-161348` igual que `rd-20090515` (`juego.rs:4152`, `render.rs:1368`). No se ha careado pixel a
   pixel con un jar: el port dice que `rd-161348` es el mismo jar que `rd-20090515` y la wiki explica
   por que (en el launcher, pedir `rd-20090515` descarga `rd-161348`). Queda como diferencia **abierta**.
4. **`c0.0.11a`.** La wiki avisa de que el `c0.0.11a` del launcher es en realidad una build de
   desarrollo de `0.0.12a`, y de que el cliente original no se conserva
   (https://minecraft.wiki/w/Java_Edition_Classic_0.0.11a). Todo lo que se caree contra ese jar es
   `0.0.12a`, no `0.0.11a`. `docs/COMPARACION.md` no lo dice.
5. **`c0.0.12a` sin F ni N.** La wiki le da dos teclas: F cicla cuatro distancias de dibujado y N genera
   un nivel nuevo. En el port la distancia solo se toca en el menu de opciones de `0.27`-`0.30`
   (`juego.rs:3880`) y para generar un nivel hace falta el menu de pausa; en `0.0.12a` no hay ninguna
   de las dos. Corregido: ver 9.5.
6. **`c0.0.13a` sin el contorno negro.** La wiki anade "a thin black block selection outline" y el
   fallo que trae (el velo blanco desaparece al pegarse al bloque). No hay contorno en `src/render.rs`:
   solo se dibuja el velo blanco.
7. **`c0.0.14a` sin la R.** La wiki: "el jugador reaparece siempre en el mismo sitio al pulsar R". El
   codigo solo atiende la R en `0.0.13a` (`juego.rs:4415`, `es_13a`), donde la R ya solo hace de
   pulsacion suelta.
8. **`0.24` sin daño por caida.** La wiki lo documenta para jugadores y mobs: mas de 3 bloques y 1 de
   daño por bloque extra. Busqueda de `dano_por_caida` / `fallDistance` en `src/`: cero resultados. Las
   unicas fuentes de daño del jugador son mobs, flechas, TNT y ahogo (`juego.rs:2440`).
9. **`0.26` sin lluvia.** La wiki la estrena en `0.26` ("Added splash, rain and smoke. Created by
   pressing F5"). En el port la lluvia esta atada a `es_027_o_030_s` (`juego.rs:458`), que deja fuera
   `0.26`: el dibujo (`juego.rs:3084`) y las gotas (`juego.rs:3139`) no se ejecutan. `docs/COMPARACION.md`
   ya la anunciaba en la fila de `0.26`.
10. **`0.26` y el gradiente.** La wiki quita el tinte de los menus y de la pantalla de muerte en `0.26`.
    El port dibuja el mismo velo de muerte en `0.24`-`0.30` (`juego.rs:1911`), sin excepcion para `0.26`.
11. **Creativo `0.28`-`0.30` sin mobs.** La wiki: en creativo "solo aparecen ovejas". El port no tiene
    spawner para la rama creativa: la oveja solo existe en `0.30-s`.
12. **Comandos y multijugador.** Ya estaba escrito y la wiki lo confirma: `0.0.16a` estrena `/op`,
    `/deop`, `/ban`, `/unban`, `/banip`, `/kick` y `/broadcast`; el port solo tiene dos, adaptados a un
    jugador. `0.0.18a` estrena `/teleport <nombre>` y las pieles de pago; el port inventa
    `/teleport <x> <y> <z>` y no tiene pieles. `0.0.22a` estrena cuatro temas de C418 y el tope de 200
    fps: el port sintetiza los efectos y no tiene musica (ya documentado en `COMPARACION.md`).
13. **`0.0.15a` son ocho tests.** La wiki lista `0.0.15a` (Multiplayer Test 1) hasta el 8, y aparte
    `0.0.15a_01` y `_02`. El port publica tres builds de esa familia; los tests 3 a 8 no existen como
    build propia (el arreglo de animaciones del test 3 si esta en `_02`).

### 9.3 Lo que no se puede comprobar

- **Las 31 imagenes de ficha** se miraron como referencia visual, no como prueba pixel a pixel: casi
  todas son capturas de jugadores, no del juego recien abierto.
- **Las builds `REC`** siguen sin jar: la wiki dice que implementan lo documentado, no que coincidan.
- **El orden `rd-160052`/`rd-20090515`** sale de la fecha de la wiki; el port afirma lo contrario por el
  sha1 de los jars del launcher. No se ha abierto ningun jar en esta pasada.
- **Nada se ha ejecutado en pantalla**: los puntos 1 a 11 eran lectura de codigo contra la ficha de
  la wiki. Tras corregirlos, `cargo check` y los 15 tests de la libreria pasan, pero no se ha abierto
  ninguna build ni se ha mirado el resultado.

### 9.4 Como reproducir

```bash
python tmp/wiki/fetch_versions.py   # 48 fichas -> tmp/wiki/<build>.wiki
python tmp/wiki/extract.py          # resumen por build -> tmp/wiki/resumen.txt
python tmp/wiki/imgs.py             # 31 imagenes de ficha -> tmp/wiki/img/
python tmp/wiki/sheet.py            # contact sheet -> tmp/wiki/contact.png
```

### 9.5 Correcciones aplicadas (9-12-2026)

| # | Arreglo | Donde |
|---|---|---|
| 1 | `rd-20090515` abre a pantalla completa; el sapling queda solo en `rd-161348` | `juego.rs` (`matches!(version, "rd-20090515" \| "rd-160052")`, `bloque_para_tecla`) |
| 2 | La G funciona en `rd-160052` | `juego.rs`, rama de la tecla G |
| 3 | `rd-161348`: cruz de 2 px y preview espejado | `render.rs` (`cruz_quads_gruesa`, `voltear_hud_x`, `hud_rd161348`) |
| 4 | Aviso de que el `c0.0.11a` del launcher es `0.0.12a` | `COMPARACION.md` |
| 5 | `c0.0.12a`: F cicla cuatro distancias y N genera un nivel | `juego.rs` (`distancia_dibujo_012a`, `nombre_distancia_012a`, rama de teclas de caracter) y `render.rs` (plano lejano `far`) |
| 6 | `c0.0.13a`: contorno negro del bloque apuntado | `render.rs` (`outline_vertices`, `contorno_seleccion`) |
| 7 | `c0.0.14a`: R reaparece en el spawn fijo | `juego.rs` (`reinicio_presionado`, `nacer_en`) |
| 8 | `0.24`: daño por caida del jugador (1 por bloque pasado de 3) | `juego.rs` (`actualizar_caida`) |
| 9 | `0.26` con lluvia (F5, quads y gotas) | `juego.rs` (`hay_lluvia`) |
| 10 | `0.26` con el velo de muerte sin gradiente | `render.rs` (`hud_velo_plano`) |
| 11 | Creativo `0.28`-`0.30`: solo ovejas | `juego.rs` (`spawn_ovejas`, `intentar_spawn_ovejas`) |
| 12 | Tecla 6 = arbusto en `c0.0.11a` y hasta `c0.0.13a_03`; la paleta de nueve teclas de `0.0.14a` pasa a ser 1 piedra, 2 tierra, 3 adoquin, 4 tablones, 5 arbusto, 6 tronco, 7 hojas, 8 arena y 9 grava | `juego.rs` (`bloque_para_tecla`); sale del bytecode de `c0.0.12a-dev`, `c0.0.13a_03`, `c0.0.14a_08`, `c0.0.15a`, `0.0.16a_02`, `0.0.17a` y `0.0.18a_02` |

Limites de estas correcciones, que el port no resuelve:

- La cruz y el preview de `rd-161348` son una aproximacion: no hay jar original con el que carear.
- El contorno de `0.0.13a` usa aristas de 2 cm dibujadas con quads; no es `GL_LINES`.
- El daño por caida ya se aplica a los mobs de 0.24/0.25 (`tick_survival`): `Entity.move`
  acumula `fallDistance` y `Mob.causeFallDamage` quita `ceil(caida - 3)`. El jugador sigue con su
  formula. Test: `un_mob_que_cae_se_hace_dano_al_aterrizar`.
- La F de `0.0.12a` ya se ve: el plano lejano de la camara pasa de 512 a 160/96/48 bloques y la
  niebla lineal del pase iluminado termina en ese mismo borde, asi que el terreno se difumina y
  desaparece en vez de cortarse a lo bruto. Se probo antes a descartar chunks enteros y se quito:
  los bordes de chunk no tienen caras y quedaban agujeros y manchas oscuras. Los numeros de los
  tres cortes son valores del port; del jar solo consta que hay cuatro pasos FAR, NORMAL, SHORT y
  TINY. La malla no se toca: el terreno lejano se sigue dibujando, pero queda fuera del plano
  lejano. Bajo agua o lava manda la niebla del liquido.
- Las ovejas del creativo usan la colocacion del spawner de 0.30; no se ha comprobado contra el jar
  de 0.28/0.29.

## 10. Careo con los jars Classic (10-12-2026)

Se descompilaron con CFR los jars instalados de `c0.0.12a_03`, `c0.0.13a_03`, `c0.0.14a_08`,
`c0.0.15a`, `c0.0.16a_02`, `c0.0.17a`, `c0.0.18a_02`, `c0.0.19a_06`, `c0.0.20a_01`,
`c0.0.23a_01`, `c0.24_st_03`, `c0.25_05_st` y `c0.27_st`, y se leyo su bloque de teclas
(`Keyboard.getEventKey()`).

### Teclas que el port no tenia

| Tecla | Jar | Que hace | Builds |
|---|---|---|---|
| `F` | 33 | Distancia de dibujado, cuatro pasos | 0.12a-0.23a |
| `Y` | 21 | Invierte el eje del raton | 0.11a-0.23a (y Survival 0.24/0.25/0.30-s) |
| `G` | 34 | Suelta un zombi (maximo 256; con el chat cerrado desde 0.16a) | 0.11a-0.23a |
| `Enter` | 28 | Fija el punto de aparicion y reaparece ahi | 0.14a-0.23a |

Antes de 0.14a, `Enter` guarda el nivel (`0.13a_03` llama a `d()`, que escribe `level.dat`). En
0.24, 0.25 y 0.27 el jar no tiene `F`, `G` ni `Enter`: el port ya no se los da.

### Correcciones

- `distancia_dibujo_012a`: los cuatro pasos salen ahora del jar (`f3 = 256 / (1 << paso)`):
  256, 128, 64 y 32 bloques. Antes eran 0/160/96/48, valores del port.
- `tiene_f_distancia`, `tiene_eje_y`, `tiene_g_zombi` y `enter_fija_spawn` en `src/legacy/juego.rs`.
- `F` y `Enter` dejan de ser exclusivos de 0.12a y de guardar el nivel.

### Comprobado

- `cargo test --bin classic012a`: 117 pasan (el test de la `F` se actualizo a los valores del jar).
- Humo de `classic013a` y `classic018a`: `SMOKE OK`.
- No se ejecutaron los jars originales: se leyo su bytecode. Las teclas no se probaron a mano en
  pantalla.

## Cuatro grupos de bugs (diciembre 2026)

### 1. El launcher siempre abria rd-132328

`instance_options` creaba el borrador del dialogo desde `before` en cada frame, asi que el
desplegable de version y el nombre volvian a su valor guardado antes de pulsar Guardar. Ahora
el borrador (`InstanceDraft`) vive en la ventana y se rellena al final de cada frame.

### 2. Texturas e iconos de 0.0.20a_01

El atlas cargado era ya el `terrain.png` real del jar (`c0.0.20a_02`, diff 0 con PIL). El fallo
estaba en `hud_textura`, que usaba los indices del atlas moderno: cristal 64 (tela roja),
esponja 65 (naranja), oro 66 y telas 67+. Corregido a los tiles reales del atlas de 0.20a:
esponja 48, cristal 49, oro 40, telas 64-79.

Barra de 0.0.20a_01 segun la wiki (pre-loaded items, 0.0.20a-0.0.23a_01): piedra, adoquin,
tierra, tablones, tronco, hojas, arbusto, diente de leon y rosa. Nueva `hotbar_020()`; 0.19a
conserva la suya (sin adoquin, con esponja).

### 3. Interfaz del launcher

- El nombre del selector de perfil se corta con `recorta()` antes de la flecha (34 px).
- Nombre obligatorio: sin nombre no se entra (se abre el dialogo) y no se crea ni se guarda.
- Limites: 3-20 caracteres, letras (con acentos), numeros, espacio, guion y guion bajo.
- Filtro de nombres ofensivos, por palabra completa y sin acentos (`circulo` no es `culo`).
- Novedades: la pestana lee las releases de GitHub (`api.github.com/repos/DandiMC/Rustium`).
  Sin red conserva el historial local.

### 4. rd-160052 y mc-161607...mc-161648

- rd-160052: el jar descompilado (`Tile.render`) da 1.0 en y±1, 0.8 en z±1 y 0.6 en x±1, y
  `drawGui` no tiene el `glScalef(-1,-1,1)` que llego en rd-20090515. El cubo se ve "desde
  abajo" porque solo se dibujan las caras 0, 2 y 4. El port ya hace lo mismo: no se toco.
  La wiki documenta el glitch de dibujado de esa version, no un orden de sombreado distinto.
- mc-161607...mc-161648: la wiki no tiene capturas ni mencion de HUD para esas builds. Las
  capturas del port no muestran bloque en la esquina (el cubo solo se dibuja con
  `mostrar_version`). No se invento HUD: queda como no verificable.

## Regresiones de 0.4.10 (diciembre 2026)

### R en 0.24 Survival Test

`teclas_tactiles()` (la fila de botones de arriba, nueva en 0.4.10) daba R cuando
`es_familia_014(version)`, y esa funcion incluye `0.24_SURVIVAL_TEST` y `0.25_SURVIVAL_TEST`.
El teclado tenia el mismo fallo: R ponia `reinicio_presionado` (reaparecer).

Jar `c0.24_st_03`, `com/mojang/minecraft/j.java`: los binds son Forward W, Left A, Back S,
Right D, Jump SPACE, Build B, Chat T, Toggle fog F, Save location ENTER y Load location R.
R existe, pero es "Load location", no reaparecer, y el puerto no la usa. 0.24 tampoco tiene
M (su Options solo cambia el sonido) ni Y.

Arreglo: `tiene_r_reinicio()` (0.13a y 0.14a-0.23a, nunca Survival) y `tiene_mute_m()`
(0.0.22a y 0.0.23a). `tiene_eje_y()` ya no incluye Survival: la Y se queda donde la tiene el
jar (mc-161616 y c0.0.x hasta 0.23a).

### Eje vertical

`mirar_raton()` queda como funcion aparte y con test: raton abajo mira abajo
(`fwd.y = sin(x_rot)`), igual que `Entity.turn` del jar (`xRot -= dy`). El toque nuevo de
0.4.10 usa la misma resta. Lo unico que 0.4.10 metio en 0.24 era la Y, que cambiaba el eje
sin avisar; ya no esta.

Comprobado: `cargo test --bin classic024` (120 pasan) y captura del arnes con RD_TACTIL, en la
que 0.24 muestra TAB, F3 e II (antes R, M, TAB, F3 e II).

## Movil (diciembre 2026)

Probado con `adb` en un OnePlus CPH2637 (2400x1080 en horizontal).

### UI cortada

La ventana de Android dice 1080x2400 (vertical) aunque el lienzo es 2400x1080: el sistema gira
el buffer. La GUI se calculaba con `inner_size()`, asi que la barra rapida y el marcador salian
cortados por arriba y por abajo, y los botones tactiles no estaban donde se dibujaban.
Arreglo: `render()` toma el tamaño del swapchain (`frame.texture.size()`) y lo copia a
`config`; el toque y los botones usan `config`, no `inner_size()`.

### Mundo de piedra

Todas las builds guardaban su `level.dat` en el mismo directorio de trabajo. Los ids de bloque
cambian entre versiones, asi que cargar el mundo de otra build pintaba otro bloque en cada
numero. Arreglo: `launcher::arrancar` cambia a `files/mundos/<build>` antes de arrancar el
motor, un mundo por build.

### Contador de jugadores y base de datos

Ya existia: el launcher del PC usa el proyecto de Supabase del repo (`ping` y
`players_online`). Faltaba en el movil porque `ureq` no entraba en el APK. Ahora `src/online.rs`
hace la misma consulta, la feature `movil` incluye `ureq` y el manifiesto pide INTERNET. El menu
ensena "N jugando ahora" bajo la version y refresca cada minuto.

Comprobado en el telefono: el menu muestra "2 jugando ahora"; la 0.30-s entra con la barra
rapida y el marcador completos, y el boton II abre el menu de pausa.

### Desfase del menu de pausa

Tocar "Load level..." marcaba "Save level...". Los botones del jar (pausa y muerte) se buscan
con `raton_gui()`, que lee `self.raton`. En Android no hay raton: solo cambia con
`CursorMoved`, que llega despues del toque. El clic sintetico del dedo se probaba entonces con
la posicion del toque *anterior*, un boton mas arriba.
Arreglo: `clic_en()` pone `self.raton` en el punto del dedo antes de lanzar el clic sintetico.
Tambien `tocar_pantalla()` mide la barra y el inventario con `r.config` (el lienzo) y no con
`inner_size()` (vertical en Android).

Comprobado en horizontal: Options, Load level, Generate new level, Normal y Back to game
responden al primer toque. En vertical los mismos botones responden igual.

### Vertical: lo que hace el jar

Descompilado con CFR (`analisis/herramientas/cfr.jar`) de `c0.30-s-1858.jar` y
`c0.24_st_03.jar`.

No hay clase `ScaledResolution` en ninguna de las dos builds. La escala esta a mano, dos veces
por build:

- 0.30-s, `com/mojang/minecraft/i.java:31-32` y `l.java:184-185`:
  `n2 = this.b * 240 / this.b.c` (ancho de pantalla * 240 / alto) y
  `n3 = this.b.c * 240 / this.b.c` (siempre 240). Luego `glOrtho(0, n2, n3, 0, 100, 300)`.
  `l.java` pasa esos dos numeros a la GUI (`o2.a(this, n2, n3)`).
- 0.24, `com/mojang/minecraft/h.java:30-31` y `k.java:184-185`: la misma formula, letras
  cambiadas.
- Botones de la pausa, 0.30-s `e/n.java:15-19`: `x = ancho/2 - 100`, `y = alto/4 + n`, y el
  tamano por defecto de `e/e.java:12-13`: 200x20.

Asi que la GUI es **siempre 240 unidades de alto** y `ancho*240/alto` de ancho. En un lienzo
vertical de 1080x2400 eso da 108x240: un boton de 200 no cabe y la barra rapida (182 unidades
centrada en 54) tambien se sale. El original no tenia ventana vertical: no se podia jugar asi.
El port ya usaba esa misma formula, asi que la GUI no se toca.

Arreglo: el juego se queda en horizontal
(`mobile/Cargo.toml`, `activity.orientation = "sensorLandscape"`). Asi el lienzo nunca es mas
alto que ancho y la regla del jar da un resultado jugable.

Comprobado con el telefono forzado en vertical (`user_rotation 0`, sensores apagados): la app
sigue en 2400x1080, el menu y la pausa salen enteros, Load level y Back to game responden al
primer toque, y la barra rapida, los corazones y el marcador quedan dentro de la pantalla.

## Opciones por build en el launcher (11-12-2026)

Los cuatro extras de una instancia (`F3 coordenadas`, `F2 capturas`,
`F11 pantalla completa` y `autorepetición de G`) y la piel propia ya no se
enseñan siempre: cada build ofrece solo los que esa build usa de verdad. La
lista se calcula en `GameVersion::supports_*` (`src/bin/rustium.rs`) y se aplica
en los dos diálogos (`instance_options` y `new_instance_page`), al cargar
`instances.txt` y en `start_game`, así que una opción apagada no viaja al juego.

### Lo que dice el jar

Se descompiló con CFR (`analisis/herramientas/cfr.jar`) la clase del bucle
principal de cada jar y se leyó su bloque de teclas
(`Keyboard.getEventKey() == N`, constantes de LWJGL):

| Jar | Teclas que lee |
|---|---|
| `c0.0.11a` | 1, 2, 3, 4, 5, 7, 21 (`Y`), 28 (`Enter`) |
| `c0.0.12a_03` | las de arriba más 34 (`G`) y 49 (`N`) |
| `c0.0.13a_03` | más 19 (`R`) |
| `c0.0.14a_08` | 1, 19, 21, 28, 34 |
| `c0.0.19a_06` | más 33 (`F`) |
| `c0.0.23a_01` | las teclas pasan por los binds de `Options` |
| `c0.24_st_03`, `c0.25_05_st`, `c0.27_st` | 1, 15 (`Tab`) y el ratón; ni `G`, ni `Y`, ni `Enter` |
| `c0.28_01`, `c0.29`, `c0.30-s-1858`, `c0.30_01c` | 1, 15, 63 (`F5`) y el ratón |

**Ninguno de esos 13 jars liga `F2` (60), `F3` (61) ni `F11` (87).** Las
capturas, las coordenadas y la pantalla completa son extras del port, no teclas
de 2009, así que su disponibilidad no puede salir del jar: sale de las rutas del
motor que los dibujan o los atienden.

### De dónde sale cada opción

| Opción | Se ofrece cuando | Fuente |
|---|---|---|
| `F3 coordenadas` | La build pinta su número de versión en el HUD o, en RubyDung, el contador de F3 | `juego.rs`, bloque del HUD: exige `hud_visible && mostrar_version`; `mostrar_version` es `false` en `mc-161607`-`mc-161648` y `c0.0.3a` (`preparar_reconstruida`). `rd-131655` no tiene F3 (`cavegame.rs`: "El original no tenia F3 ni pausa") |
| `F2 capturas` | Siempre menos en el tech test | El bucle clásico copia el cuadro con `RD_F2_SHOTS` (`juego.rs`, `pedir_captura`) y RubyDung en `app.rs`; `cavegame.rs` no tiene captura |
| `F11 pantalla completa` | Siempre menos en el tech test | `juego.rs` alterna `window.set_fullscreen` con `RD_F11_FULLSCREEN`; `rd-131655` fija su ventana |
| `Autorepetición de G` | Solo donde `G` hace algo | `tiene_g_zombi` en `juego.rs` (`c0.0.11a`-`0.23a`, tecla 34 del jar) y el motor legacy (`rd-20090515`, `rd-160052`, la wiki da la `G` en `rd-20090515` y sigue en `rd-160052`). Los jars Survival no leen `G`; `0.26`/`0.27` mueven la `G` ellos mismos y `0.28`-`0.30` no la ligan |
| `Piel propia` | Solo donde el port dibuja el brazo del jugador | `RD_SKIN` entra en la tira de pieles de `juego.rs` y el brazo se dibuja solo con `es_supervivencia` (`0.24`, `0.25`, `0.26`, `0.27` y `0.30-s`). En las demás no hay nada que vestir: RubyDung usa el `char.png` del jar para sus zombis |

### Comprobado

- `cargo test --bin rustium las_opciones_extra_siguen_a_la_build` recorre los
  cinco casos (pre-clásicas, tech test, Classic con jar, Survival y creativo
  0.28-0.30).
- Capturas del launcher: la lista de instancias, el panel de opciones con el
  marco del launcher y la página de alta.
- No se han abierto los jars originales para jugar: el contraste es bytecode y
  código del port.

## Pieles alternativas de mobs (opción de instancia, 11-12-2026)

Hay un modo opcional que cambia la piel de algunos mobs. Se enciende por
instancia en el launcher (última casilla de extras, "Mobs con otra piel") y
llega al juego como `RD_MOBS_ALT=1`. Apagado no cambia nada: la tira de pieles
sale del jar como siempre.

**Recurso:** `assets/skins/alt.png`, un PNG 64x64 RGBA empaquetado en el
binario con `include_bytes!` desde `src/legacy/juego.rs`. No se descarga ni se
lee de disco.

**Builds que lo ofrecen:** `0.24_SURVIVAL_TEST`, `0.25_SURVIVAL_TEST`,
`0.26_SURVIVAL_TEST`, `0.27_SURVIVAL_TEST` y `0.30-s`, que son las que pintan
zombi, esqueleto y creeper con la tira de pieles (`es_supervivencia`). La araña
solo existe en `0.27` y `0.30-s`. Las preclásicas usan el motor RubyDung (otra
ruta de piel) y el creativo `0.28`-`0.30` no tiene esos mobs, así que la casilla
no aparece y el valor se fuerza a `false` al cargar, al guardar y al arrancar.

**Humanoide (zombi y esqueleto).** Se copian las regiones del formato 64x32 que
entiende el modelo del jar, leyéndolas de la piel 64x64:

| Parte | Región en la tira (UV del jar) | Origen en la piel |
|---|---|---|
| Cabeza | `0,0` 32x16 | `0,0` 32x16 |
| Cuerpo | `16,16` 24x16 | `16,16` 24x16 |
| Brazo | `40,16` 16x16 | `40,16` 16x16 |
| Pierna | `0,16` 16x16 | `0,16` 16x16 |

La izquierda reusa las UV de la derecha, como en el formato clásico. Solo se
copian los píxeles con alfa ≥ 8; donde la piel está transparente se queda el
píxel del mob. Por eso el zombi conserva su ropa verde si la piel no trae esa
zona, y la pierde donde la piel sí pinta.

**Cara sola (creeper y araña).** Los 8x8 frontales de la cabeza de la piel
(`8,8`) se copian tal cual al marco de la cara de cada mob, que también mide
8x8: nada de reescalado, nada fuera del marco. El cuerpo, las patas y la forma
no se tocan.

| Mob | Cabeza (UV del jar) | Cara frontal | Destino |
|---|---|---|---|
| Creeper | `0,0` (d/c) | `8,8` | `8,8` |
| Araña | `32,4` (d/j) | `16,12` de la UV de cabeza | `40,12` |

**Comprobado:** `cargo test --bin rustium` (16 pasan; la casilla solo aparece en
las cinco builds) y `cargo build`. En pantalla, con la captura del arnés
(`RD_SMOKE=1 RD_SMOKE_FOTO=1 RD_SMOKE_CAPTURA=1 RD_SMOKE_FRAMES=40 RD_FIJA=1`):

- `0.27`: zombi y esqueleto con la cara pálida, el traje negro y la corbata
  roja de la piel; el creeper del centro solo cambia la cara (cuerpo verde y
  forma iguales).
- `0.27` con `RD_SMOKE_ARANA=1`: la araña conserva cuerpo y patas y muestra la
  cara de la piel en el marco frontal de la cabeza.
- `0.30-s` (con y sin `RD_MOBS_ALT`): el creeper pasa de su cara verde y negra
  a la de la piel; el cerdo no cambia.
- La casilla "Mobs con otra piel" se vio en el alta de instancia con
  `0.24_SURVIVAL_TEST`, desmarcada, junto al resto de extras.

## Casillas 1-9 en 0.28-0.30 y pila de 99 (11-12-2026)

**Casillas.** `l.java` de 0.28, 0.29 y 0.30c recorre las teclas 1-9 fuera del
bloque `if (this.o == null)`, asi que `inventory.selected = i4` cambia de
casilla tambien con una pantalla abierta (Select block incluida). El port solo
lo hacia en 0.0.19a y 0.24/0.25. Ahora las tres ramas llaman a
`elegir_casilla(n)`: en juego, en el inventario de 0.0.21a-0.0.23a y en el
Select block de 0.28-0.30.

**Pila.** `Inventory.addResource` de 0.24, 0.25, 0.28, 0.29 y 0.30c devuelve
`false` cuando `count[slot] >= 99`, y `Item.playerTouch` solo borra el objeto
si devuelve `true`. El port lo borraba igualmente, asi que el contador se
quedaba en 99 y el objeto desaparecia. Ahora `recoger_items` llama primero a
`inv_add` y solo marca el objeto como recogido si entra. El 99 es el limite
real del jar: no se sube.

**Comprobado:** `cargo test --lib` (122 pasan, con
`tests_casillas_y_pila::*`) y `cargo build --bin classic030c`.

## Aspecto de la barra rapida (10-12-2026)

**Fuente.** Bytecode descompilado con `analisis/herramientas/cfr.jar`: `b/a.java`
(0.19a y 0.20a), `c/m.java` (0.23a), `c/l.java` (0.25 y 0.27), `e/m.java`
(0.30c) y el bucle de dibujo de `l.java`.

**Lo que hace el jar, por grupos.**

- **Pre-clasico (0.0.11a-0.0.18a):** no hay barra. El port tampoco la dibuja
  (`hotbar` vacia).
- **0.0.19a-0.0.23a:** `gui.png` en la raiz del jar (256x64 en 0.19a y 0.20a,
  256x256 en 0.23a). Barra: blit `(0,0,182,22)` en `(c/2-91, d-22)`. Marco de
  la casilla elegida: blit `(0,22,24,22)` en `(c/2-91-1+sel*20, d-23)`, un
  pixel por encima. Nueve casillas de 20 px. Iconos solo si `slot > 0`, con
  `translate(c/2-90+i*20, d-16, -50)`, `scale 10`, `translate(1,0.5,0)`,
  `rotate(-30,X)`, `rotate(45,Y)`, `translate(-1.5,0.5,0.5)`,
  `scale(-1,-1,-1)` y el bloque en `(0,-2,0)`. Sin contadores. Casilla vacia:
  solo el fondo de `gui.png`.
- **0.24/0.25 y 0.27:** `gui/gui.png`, el mismo par de blits y la misma cadena.
  Iconos con animacion pop (`popTime`) y contador si `count > 1` en
  `(x+19-ancho, y+6)`. 0.27 anade corazones, aire, cruz y Score.
- **0.28-0.30c:** igual barra y marco; contadores con la misma formula (en
  creativo `count = 1`, asi que no se ve ninguno); cruz de `gui/icons.png`
  `(0,0,16,16)` en `(f/2-7, g/2-7)`.

**Barra con pantalla abierta.** En 0.20a-0.23a el HUD se dibuja despues de la
pantalla (`super.b(f2); this.I.a();` en `d.java`), asi que la barra se ve sobre
el inventario. En 0.25, 0.27 y 0.30c el HUD se dibuja siempre (`l.java` llama a
`w.a(...)` sin condicion) y la pantalla se pinta despues, encima: la barra queda
detras del velo o debajo del panel de Select block.

**Lo que hacia el port (y ya no).**

- 0.19a-0.23a: panel plano inventado (`[0.13,0.125,0.02,0.73]`) con nueve
  cuadros de borde y cubos a escala 0.66 en `(sw/2+(i-4)*20, sh-12)`. No era
  el jar.
- Solo buscaba `gui/gui.png`: no veia el `gui.png` de la raiz.
- 0.28-0.30c: ocultaba la barra con Select block abierto.

**Arreglos.** `hud_gui_img` prueba `gui/gui.png` y luego `gui.png`; campo nuevo
`hud_barra_jar` (0.19a-0.23a y supervivencia) para fondo, marco e iconos con la
cadena del jar; se quito el ocultado con Select block. Los contadores siguen
solo en 0.24-0.27 porque en 0.28-0.30c el creativo arranca con `count = 1`.

**Comprobado:** capturas del arnes con `RD_SMOKE=1 RD_SMOKE_BARRA=1
RD_SMOKE_CAPTURA=1 RD_SMOKE_FRAMES=20 RD_FIJA=1` en `classic019a`,
`classic023a`, `classic025` y `classic030c`: barra 182x22 centrada, marco en la
casilla 0, nueve iconos a 20 px y la misma geometria en las cuatro. En 0.19a la
esponja y el cristal salen magenta porque el `terrain.png` de `c0.0.19a_04` no
trae los tiles 48/49: es lo que hace el jar. `cargo test --lib` y
`cargo test --bin rustium`.

## Indice de tile por build: agua y plantas (11-12-2026)

**Fuente.** El `terrain.png` de cada jar instalado, leido pixel a pixel con
`analisis/herramientas/atlas_por_build.py` (saca el PNG del jar y clasifica
cada tile por su alfa y su color) y mirado en grande con
`analisis/herramientas/montaje_tiles.py`.

**El agua cambia de tile en `0.0.20a`.** Medido en los jars:

| Builds | Tile del agua | Aspecto |
|---|---|---|
| `0.0.12a_03` - `0.0.13a_03` | 13 | azul plano y opaco (alfa 255) |
| `0.0.14a_08` - `0.0.19a_06` | 13 | el mismo azul, opaco; el tile 14 es una segunda cara de agua semitransparente |
| `0.0.20a_01` - `0.30_01c` | 14 | azul translucido (alfa 138); el 13 pasa a ser el diente de leon |

Antes el port trataba `0.0.20a`-`0.0.23a` con el atlas de `0.0.14a`, asi que
el agua salia con el tile 13: **la flor**. Ahora `tiles::usar_atlas_020()` lo
mueve al 14, como el jar (`App::new`, versiones de `es_020a`).

**Plantas y setas.** El indice es el mismo en todos los jars que las tienen:
rosa 12, diente de leon 13, sapling/arbusto 15, hojas 22, seta roja 28 y seta
marron 29. El 12 y el 13 solo son plantas desde `0.0.20a`; en `0.0.14a`-
`0.0.19a` el 12 esta vacio (magenta) y el 13 es agua.

**Iconos de la barra y del inventario.** `render::hud_textura` llevaba su propia
tabla fija (agua 8, sin caso de atlas). Ahora llama a `tiles::textura`, que es
la misma que usa el mundo: icono y bloque ya no pueden discrepar.

**Comprobado:** `cargo test --lib legacy::tiles` (9 pasan) y
`cargo test --bin rustium` (19 pasan). No se ha visto la barra en pantalla:
requiere abrir la ventana del juego.

## Launcher: novedades y foto de perfil (11-12-2026)

**Novedades.** Las tarjetas salen de `GET /releases` de GitHub. La nota se
corta en la primera linea `---` (el separador con la version inglesa) y se
quitan los titulos `#`/`##`/`###` y el markdown (`**`, `` ` ``, `[..](..)`,
guiones de lista). La tarjeta cerrada enseña el primer parrafo y la abierta la
nota entera; los dos cortes son por palabra. Orden: la fecha mas nueva arriba.

Comprobado con el texto real de 0.4.12, 0.4.11 y 0.4.10 (API de GitHub) en
`las_releases_reales_dejan_su_primer_parrafo_limpio`.

**Foto de perfil.** Boton "Elegir PNG…" en el perfil. El archivo se copia a
`perfil.png` en la carpeta de datos del launcher (512 px como mucho) y sale en
el avatar del dialogo y en la esquina de la cuenta. "Quitar foto" borra el
archivo. No se manda al servidor: el perfil sigue siendo solo el nombre.

## Sensibilidad tactil (11-12-2026)

`RD_SENS_TACTIL` (0.05..2.0) manda en los dos motores tactiles. Sin valor, 0.35
en el motor RubyDung y 0.5 en el clasico; antes eran 0.6 y 0.8 fijos. El menu
del telefono (`launcher.rs`) tiene el deslizador en el panel de informacion,
guarda `sens=` en `config.txt` y pasa el valor al juego en el mismo proceso.

**Comprobado:** `cargo check --lib` y `cargo check --lib --features movil`.
No se ha probado en un telefono.
