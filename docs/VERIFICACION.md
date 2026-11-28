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

1. **El dibujo de las flores sigue siendo del port.** El `terrain.png` de `0.0.20a` no se conserva (el jar está perdido), así que el port pinta sus tiles de 16×16. Está declarado en el código: `parchear_atlas_019` dice literalmente *"No son texturas de Mojang: son pixel art del port"*. El volcado del atlas lo confirma: la rosa y el diente de león ocupan 45 y 48 píxeles opacos, con formas de cuadrado y rombo, frente al modelo JE1 real. **Esto no se puede recuperar sin el jar**; queda como diferencia conocida.

2. **La generación natural: corregido.** El port sembraba flores y setas al crear el mundo desde `0.0.20a`, y lo heredaba en `0.0.21a`–`0.0.23a`. La wiki sitúa la generación natural en **`0.24`**. Ahora `new_clasico_020` no siembra y `new_clasico_024` es quien siembra, con `plantas_no_decauen = true`. En `0.0.20a`–`0.0.23a` las flores se colocan desde el inventario, no aparecen solas.

3. **Las reglas de apoyo: corregido.** La wiki dice que las flores se podían poner sobre cualquier bloque, incluso lava, encima de otra flor, y que flotaban al romper el bloque de abajo. El port las destruía si no tenían hierba o tierra. Ahora las flores no exigen apoyo: solo se marchitan a oscuras hasta `0.0.24`.

4. **Las setas: corregido.** Antes de `0.0.24` exigen tierra o hierba; desde `0.0.24` exigen piedra, adoquín o grava y dejan de marchitarse a oscuras. La siembra en cuevas también empieza en `0.0.24`, y usa la misma regla de apoyo (`soporte_seta`) que el tick: no deja setas sobre tierra que el tick vaya a borrar.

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

Las dos Survival Test se publicaron en el launcher de Mojang con otro id: `c0.24_st_03` y `c0.25_05_st`. El launcher reconoce ambos ids para el punto verde y el juego carga su `terrain.png`; comprobado con el jar real de 0.25 (256×256, solo se recolocan los tiles de flores, setas y flechas a los índices del port).

## 5. Lo que no se puede verificar

- **28 builds no tienen jar.** Su referencia es la wiki y, como mucho, una captura o un vídeo. Decir que "se ven igual" sería mentir: se puede decir que implementan lo documentado, no que coincidan píxel a píxel.
- **`rd-131655` no tiene jar.** Su mundo se reconstruyó desde el vídeo.
- **Las texturas de `0.0.15a`, `0.0.20a` y varias alpha no se conservan.** Los colores de esas builds son del port o de un atlas prestado. Los sprites de flores y setas siguen siendo pixel art del port.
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
