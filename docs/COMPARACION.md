# Rustium: comparación build por build

**Estado: port experimental. Las seis preclásicas son el bloque 1:1 y no llevan BETA; la 0.24 tampoco; la 0.25 vuelve a llevar BETA, porque sus pasos, puntería de mobs, guardado y toggles del menú siguen siendo reconstrucciones aunque el resto se auditara contra el jar de 0.25; la 0.27 tampoco, porque su delta completo está portado de `c0.27_st`; la 0.26 sí lleva **REC** (su jar no se conserva) pero queda fuera de beta, como la 0.24. Las familias beta son Classic, las alpha y la 0.25.** Este documento no vende Rustium como una recreación fiel. Recoge, una por una, qué se conserva, qué se reconstruyó y qué se sabe que está inventado o simplificado. El careo de las preclásicas con los jars originales está en `analisis/cinco/`.

## Careo con la wiki (9-12-2026)

Recorrido de las 48 builds contra su ficha de la Minecraft Wiki; el detalle esta en
`docs/VERIFICACION.md` apartado 9. Las once diferencias de codigo ya estan corregidas:

- `rd-20090515` abre a pantalla completa y ya no tiene el sapling (es de `rd-161348`).
- `rd-160052` recupera la tecla G.
- `rd-161348` tiene cruz de 2 px y preview espejado (aproximacion: no hay jar original).
- `c0.0.12a` atiende F (cuatro distancias que recortan y nublan el terreno) y N (nivel nuevo).
- `c0.0.13a` dibuja el contorno negro del bloque apuntado.
- `c0.0.14a` reaparece con R en el spawn fijo.
- `0.24` tiene daño por caida (jugador; los mobs no lo aplican).
- `0.26` tiene lluvia y el velo de muerte sin gradiente.
- El creativo `0.28`-`0.30` genera solo ovejas.

Ademas, este documento avisa de que el `c0.0.11a` del launcher es una build de desarrollo de
`0.0.12a`, no el cliente original, que no se conserva. Siguen abiertos, sin cambio de codigo, el
multijugador y los tests 3-8 de `0.0.15a`.

## Lo que corrigió la 0.3.12

- **Títulos del HUD:** `0.0.20a_01`, `0.0.21a_01`, `0.0.23a_01`, `0.24_SURVIVAL_TEST_03` y `0.25_05   SURVIVAL TEST`, tomados del jar y no del id de la carpeta.
- **HUD de 0.24/0.25:** diez corazones de 9×9, barra rápida de 182×22, fondo oliva de `gui.png`, puntuación de 0.25 arriba a la derecha y flechas en `centro+8`; fuera el contador de fps/chunks y las líneas de texto del port.
- **Flores:** el generador de 0.24 usa centros `w*h/3000` con diez ramas de cinco pasos, no flores sueltas. Los tiles de rosa, diente de león y setas salen del `terrain.png` del jar en 0.24/0.25.
- **Barra rápida:** el panel y los iconos se colocan dentro de las casillas, como en el original. El fondo sigue siendo un rectángulo plano del port en vez del panel de `gui.png`, los corazones son una máscara dibujada a mano en vez del sprite de `icons.png` y el port dibuja un bloque en primera persona que 0.25 no tiene. Ver `docs/ANALISIS_0.25.md`, apartado 6.

## Lo que corrigió la 0.3.13

- **Títulos de todas las Classic:** el HUD ya no arrastra el prefijo `c0.0` de las carpetas del port. Cada build muestra el texto de su jar: `0.0.11a`, `0.0.16a_02`, `0.0.17a`, `0.0.18a_02`, `0.0.19a_04`, `0.0.20a_01`, `0.0.21a_01`, `0.0.22a_05` y `0.0.23a_01`, además de los `0.0.3a`/`0.0.9a`/`0.0.10a`/`0.0.12a`/`0.0.13a`/`0.0.14a`/`0.0.15a` sin prefijo.

## Corrección de atribución: 0.26 frente a 0.27

El careo 0.25 → 0.27 no puede separar la 0.26 porque su cliente no se archivó, y de ahí venía el
error de atribuir a 0.27 las losas, la TNT, la araña, la lluvia y las partículas. La Minecraft Wiki
documenta la 0.26 con página completa (Additions/Changes/Removals) y sitúa ahí todo eso; la 0.27
solo cambia las texturas de lava y agua, ralentiza el brazo, mueve la puntuación a 80/120/200/105 y
arregla el crash de la araña con lluvia. El jar de 0.27 **contiene** esas clases —por eso el delta
las detecta—, pero no las introdujo.

En la misma pasada se corrigieron tres cosas visibles:

- **Iconos de la barra e inventario:** `hud_textura` acababa en `_ => 0`, así que los bloques 42–49
  (hierro, losas, ladrillos, TNT, librería, adoquín con musgo y obsidiana) se dibujaban con el
  césped de la preclásica. Ahora usan sus tiles del atlas.
- **Flores, setas y arbusto:** como objeto suelto y en la mano se dibujan con los dos planos
  cruzados del jar; el cubo de 8×8 px recortaba la flor y la dejaba pequeña y descentrada.
- **TNT encendida:** cada esquina lleva la UV de `Tile.renderFace`; antes las seis caras compartían
  la misma tabla y el rótulo salía del revés.

## Cómo se ha hecho esta comparación

- Revisión del código de cada binario (`src/bin/*.rs`), de las banderas `REC` del launcher y de las notas de release.
- Contraste con las capturas y jars de comparación que ya están en `capturas/comparacion/` y `analisis/`.
- El careo de `0.25_SURVIVAL_TEST` con su jar descompilado (IA, modelos, animación, HUD, nubes, sonidos y spawn, con `archivo:línea`) está en `docs/ANALISIS_0.25.md`.
- Para las builds cuyo jar no se conserva, la referencia es la Minecraft Wiki y el motor de `c0.0.11a`, no una copia del original.
- **Las 47 builds no se han ejecutado enteras en esta pasada ni se ha hecho una comparación fotograma a fotograma.** El careo 1:1 cubre `rd-132211` y `rd-20090515`, y las demás preclásicas heredan su mundo y su motor. Donde no hay evidencia, la tabla lo dice.

## Leyenda

| Marca | Significado |
|---|---|
| **JAR** | El jar de 2009 se conserva y se usa como referencia de texturas/comportamiento. Aun así, el motor que lo ejecuta es el del port. |
| **REC** | El jar no se conserva. La build se reconstruyó desde la wiki y el motor de otra versión. |
| **DEV** | Se conserva una build de desarrollo, no necesariamente la release que lleva ese nombre. |
| **VÍDEO** | No hay jar; solo vídeo/documentación. |

## Las 48 builds

| Build | Base | Lo que hay | Diferencias conocidas |
|---|---|---|---|
| `rd-131655` | VÍDEO | Cave game: mundo 256×64×256, hierba, roca y cuevas; sin inventario, sin editar bloques y sin guardado. | No hay jar: el mundo se reconstruye desde el vídeo. Es la única preclásica sin jar con el que carear; no lleva BETA porque pertenece al bloque preclásico, pero su terreno no se puede verificar byte a byte. |
| `rd-132211` | JAR | Mundo RubyDung, hierba/piedra y el velo que pulsa en el bloque apuntado. | **1:1:** mundo y luces idénticos byte a byte, atlas idéntico píxel a píxel, cielo/horizonte/tamaño en pantalla y FOV coincidentes. Sin HUD, como el original. |
| `rd-132328` | JAR | Primer mob: zombis con piel `char.png`. | **1:1 en mundo, luces y texturas**, heredado de `rd-132211`. El modelo y la animación del zombi son cubos del port, no el `ModelZombie` original: el mob es la única pieza reconstruida. |
| `rd-20090515` | JAR | Partículas, más bloques, pantalla completa, tecla G y el cubo del bloque en la esquina. | **1:1:** mundo y alturas idénticos bit a bit, cielo y cruz idénticos, cubo del HUD con la misma caja y factores de luz, texturas por cara a 1-2 niveles. Abre a pantalla completa desde el careo con la wiki; el sapling ya no está en esta build. Solo queda la diferencia subpíxel del muestreo. |
| `rd-160052` | JAR | Mismo motor que `rd-20090515`, con pantalla completa y la G; sin el tile de arbusto. | **1:1 en mundo y HUD**, con el mismo jar que `rd-20090515`; la G ya no se le quita. No hay diferencias de generación que carear entre ambos. |
| `rd-161348` | JAR | Último pre-clásico: ventana, sapling con la tecla 6, cruz gruesa y preview espejado. | **1:1 salvo la cruz y el preview:** el port ya dibuja la cruz de 2 px y el cubo espejado, pero es una aproximación porque el jar del launcher es de 2013 y no hay original que carear. El arbusto solo existe aquí. |
| `mc-161607` | REC | Primera alpha privada: Escape libera el ratón, 1024×768, sin número de versión ni HUD. | Todo lo demás se hereda de `c0.0.11a`. La wiki solo documenta ese cambio; el resto es inventado o desconocido. |
| `mc-161616` | REC | Añade Y para invertir el eje del ratón. | Igual que la anterior: solo se simula el cambio documentado; el resto es el motor de `0.0.11a`. |
| `mc-161625` | REC | Arregla texturas y el invertido del ratón. | No se conservan las texturas de esa alpha; se usan las de `0.0.11a`. El “arreglo” es una aproximación. |
| `mc-161648` | REC | Arregla el retardo del ratón; última sin número de versión. | Misma base reconstruida; no hay evidencia para comparar el movimiento real del ratón. |
| `c0.0.3a` | REC | Cuevas, 1024×768, clic izquierdo coloca y derecho rompe, sin modo construcción ni contador de fps. | Se monta sobre `c0.0.11a`: física, render y detalles de UI posteriores pueden estar filtrados. El generador de cuevas es aproximado. |
| `c0.0.9a` | REC | Modo construcción, velo blanco por seis caras, contador de fps/chunks, 640×480 y Escape cierra. | Reconstruida; la interfaz y el modo construcción no son los del jar original, que no se conserva. |
| `c0.0.10a` | REC | Como `0.0.9a`, pero Escape solo suelta el ratón. | Solo se cambia Escape; el resto sigue siendo el motor reconstruido de `0.0.11a`. |
| `c0.0.11a` | DEV | Primera Classic conservada: `NoiseMap`, cuevas, HUD de fps/chunks y modo pintar. | **El jar del launcher es una build de desarrollo de `0.0.12a`**; el cliente original de `0.0.11a` no se conserva. Es la base más cercana, pero el render, la física y el HUD son del port. No es el jar ejecutándose. |
| `c0.0.12a` | REC | Abre a 640×480; océano, islas, lagos de lava, bedrock, natación, la niebla fina y naranja bajo la lava, y las teclas F (distancias) y N (nivel nuevo). | Texturas base de `0.0.11a`; los tres tiles nuevos se importan de `0.0.13a_03` o se dibujan. **Si no está ese jar, la lava queda naranja plana**, no como el tile rojo/amarillo original. Generador aproximado. |
| `c0.0.12a_01` | REC | Reinicio de mobs al crear un nivel. | No hay un sistema de mobs equivalente al original; el cambio es casi cosmético. Comparte todo el motor de `0.0.12a`, incluidos el 640×480 y la niebla fina y naranja bajo la lava. |
| `c0.0.12a_02` | REC | Mejora de rendimiento, sin cambios de juego. | No se puede comparar el rendimiento con el build perdido; es el mismo `0.0.12a` del port, con 640×480 y la niebla fina y naranja bajo la lava. |
| `c0.0.12a_03` | JAR | Reupload archivado: abre a 640×480, su `c.java` fija la niebla fina y naranja bajo la lava, y trae correcciones de guardado y rendimiento. | Usa el motor compartido de `0.0.12a`, no el código del jar; de aquí salen los valores de niebla del resto de la familia. Arrastra las mismas texturas de respaldo y el mismo generador aproximado. |
| `c0.0.13a` | DEV | 854×480, mundo plano 32×512×64, cuevas, lava subterránea, contorno negro del bloque apuntado y `level.dat` con cabecera de 0.0.13a. | Es la build de desarrollo, no la release perdida. Generador y cuevas son una reconstrucción; el guardado con cuenta no está. |
| `c0.0.13a_03` | JAR | 854×480, sin lagos de lava sobre el nivel del mar y sin mobs naturales. | Motor compartido; el agua/lava se importan del jar, pero el HUD, la física y el render son del port. |
| `c0.0.14a` | REC | Arena, grava, tres menas, árboles, bloques que caen, nubes, niebla lineal azul, paleta de nueve bloques y R para reaparecer en el spawn fijo. | Los tiles nuevos salen de `0.0.14a_08`. El generador, las vetas y los árboles son aproximaciones; la copa cuadrada se eligió por la wiki, no por un jar. |
| `c0.0.14a_08` | DEV | Copa en cruz, niebla blanca y sombras en agua/lava. | El atlas es el del jar, pero las sombras y la niebla son del render del port. No hay comparación visual completa. |
| `c0.0.15a` | REC | Grava solo bajo el agua, roble pequeño y lava más lenta/brillante. | Era un test multijugador y aquí no hay multijugador. **Si el jar de 0.0.15a está instalado, se usan su `terrain.png` y su `char.png` originales; si no, el respaldo es el atlas de 0.0.14a.** |
| `c0.0.15a_01` | REC | Reupload con interpolación de cliente. | No hay cliente/servidor; la interpolación no se simula. Es `0.0.15a` con otro nombre. |
| `c0.0.15a_02` | REC | Reupload con animaciones corregidas. | Sin otros jugadores, el cambio queda reducido a la animación local. Usa el jar de `0.0.15a` si está instalado; si no, el respaldo de `0.0.14a`. |
| `c0.0.16a` | REC | Chat con T, `/broadcast` y `/kick`. | Los comandos de servidor se adaptaron a un jugador; no hay servidor ni otros jugadores. Es una reconstrucción, no el multijugador original. |
| `c0.0.16a_02` | REC | Niebla índigo bajo el agua. | Solo se añade la niebla; el resto es `0.0.16a` adaptado. |
| `c0.0.17a` | REC | `/setspawn`, `/spawn`, Tab y registro de chat. | La lista de jugadores muestra solo al jugador local. El comportamiento de servidor no existe. |
| `c0.0.18a` | REC | `/teleport <x> <y> <z>` y `/tp`. | El comando original era de admin sobre otros jugadores; aquí se inventó la variante por coordenadas. |
| `c0.0.18a_02` | REC | La fuente acepta `\`, `|`, `@` y `$`. | Solo se amplía la fuente/consola; el resto es `0.0.18a`. |
| `c0.0.19a` | REC | Cristal, esponja, oro, barra rápida de nueve, agua/lava animadas y límite de 100 fps. | Los tiles de cristal (49) y esponja (48) salen del `terrain.png` del jar, sin repintar; la animación de líquidos y la física de la esponja son aproximaciones. |
| `c0.0.19a_06` | REC | Corrección del temporizador de `0.0.19a`. | Mismo contenido y mismas texturas del jar; solo cambia el recorte de ticks. |
| `c0.0.20a` | REC | Inventario con B, dieciséis telas, flores, setas, `/solid` y bedrock irrompible. | La UI del inventario es propia; el crecimiento de plantas y la disposición no son los del original. **Flores y setas existieron y se colocan desde el inventario, pero no generan de forma natural hasta `0.24`; el port ya no las siembra antes. Sus sprites salen del `terrain.png` de `c0.0.20a_01` (rosa 12, diente de león 13, setas 28/29), igual que el oro (40) y las telas (64–79).** El título del HUD ya es `0.0.20a_01`. Ver `docs/VERIFICACION.md`. |
| `c0.0.20a_02` | REC | Arreglo de transparencia del agua. | Solo cambia el alfa del agua; el resto es `0.0.20a`. |
| `c0.0.21a` | REC | Inventario gris, andar con él abierto y auto-clic; la wiki sube el alcance de construcción a 5 bloques. | Alcance corregido a 5 bloques desde `0.21a` (3 antes, 4 en `0.24`). Interfaz propia; el título del HUD ya es `0.0.21a_01`. Ver `docs/VERIFICACION.md`. |
| `c0.0.22a` | REC | Sonidos sintetizados al poner/romper, M silencia y lava más lenta. | Los sonidos se generan en memoria, no son los samples originales. La lava y el mezclador son aproximados. |
| `c0.0.23a` | REC | Escape abre opciones: fps, invertir ratón, distancia y sonido. | El menú es propio. La distancia y la niebla no tienen por qué coincidir con las opciones de 2009. El HUD ya muestra `0.0.23a_01`, sin fps/chunks, y la barra rápida usa el panel oliva del jar. |
| `0.24_SURVIVAL_TEST` | REC | Salud 20, flechas con Tab, creepers, cerdos, esqueletos, zombis, drops, puntuación, muerte, flores y setas en manchas. | Reconstrucción auditada contra el jar de 0.25: modelos `d/h`, `d/c` y `d/k`, IA `BasicAI`/`BasicAttackAI`, daño, flechas, drops, minado por dureza (`g+1` ticks y espera de 5), cielo `0x99CCFF` y HUD de `gui/gui.png` e `icons.png` con el título `0.24_SURVIVAL_TEST_03`; la puntuación solo aparece al morir. **Las pieles de los cuatro mobs salen de `mob/*.png` del jar.** El spawner es el `maybeSpawnMobs` del jar (4 tipos) y no hay bloque en la mano. Desde el careo con la wiki, el jugador recibe daño por caída (más de 3 bloques, 1 por bloque extra); los mobs todavía no. Ver `docs/ANALISIS_0.25.md`. |
| `0.26_SURVIVAL_TEST` | REC | **La versión perdida que estrenó el contenido**: losas de media altura y dobles, TNT con mecha de 40 ticks y explosión en cadena, araña con modelo de ocho patas y `JumpAttackAI`, lluvia, partículas nuevas y los bloques 42–48 (hierro, ladrillos, librería, adoquín con musgo); también los nuevos drops (carbón→losas, oro→bloque de oro, hierro→bloque de hierro, piedra→adoquín) y la retirada de los carteles. | Portada sobre el motor de 0.27, que es el único jar que conserva esos tiles: mismo contenido, pero con la tabla de puntos de 0.25 (100/100/250/105), sin las texturas nuevas de lava/agua ni el brazo lento de 0.27. `terrain.png`, `rain.png` y `particles.png` se leen de `c0.27_st`; el título del HUD es `0.26   SURVIVAL TEST`. El jar de 0.26 no tiene inventario: la paleta de B es una ayuda de pruebas del port. La lluvia se enciende con F5 y el velo de muerte sale sin gradiente, como en esa build. |
| `0.27_SURVIVAL_TEST` | JAR | El jar que se conserva: **contiene** lo que estrenó la 0.26 y añade solo las texturas nuevas de lava y agua, el brazo más lento (un golpe por segundo), la puntuación 80/120/200/105 y el arreglo del crash al matar una araña bajo la lluvia. | **En port**: las losas usan la caja de 0,5 en malla y colisión; la TNT reutiliza `Level.explode` con radio 4, su segundo pase aditivo y `SmokeParticle`; la araña corre, persigue y salta con el `JumpAttackAI` (1,4×0,9, 105 puntos); la lluvia dibuja el anillo 11×11 de `rain.png` y lanza 50 gotas por tick. El jar de 0.27 no tiene inventario: la paleta de B es un añadido del port para poder colocar los bloques nuevos. |
| `0.25_SURVIVAL_TEST` | REC | Guardado, mobs más rápidos, reaparición, peleas entre monstruos, flechas moradas, setas y puntuación siempre visible. | Auditada contra el jar: escala `0.0625`, cajas de `d/c` y `d/k`, `animStep` por distancia, `yBodyRot` con retardo, pose de ataque `d/d`, inclinación por daño y caída de 20 ticks, IA de `BasicAI`/`BasicAttackAI`, creeper con radio 4 y drops 0,3, flechas ±22,5°, HUD con título `0.25_05   SURVIVAL TEST`, corazones y barra de `gui/gui.png`/`icons.png`, minado y cielo del jar. **Cada mob usa su piel de `mob/*.png` (incluido el cuerpo tumbado del cerdo en (28,8)).** Quedan fuera el casco/armadura del humanoide de red; el spawner ya es el del jar (4 tipos, 5242 intentos iniciales y tope de 320) y el pulso de brillo del creeper ya está; el jar no suena sin descargar sus samples. **Vuelve a BETA en 0.4.2**: pasos, puntería de mobs, guardado y toggles del menú se revisaron, pero siguen siendo reconstrucciones; el borde de roca y agua repite su textura 16×16 como el jar. Ver `docs/ANALISIS_0.25.md`. |
| `0.28_01` | JAR | **Creativo**, que es el modo que publica este jar: obsidiana (id 49, tile 37), pantalla "Select block" con los 44 bloques, clic izquierdo que quita y derecho que pone, alcance 5, sin corazones, puntuación ni flechas. La barra arranca con los nueve primeros bloques del registro. | Portado del jar. Select block usa el panel de 240×150, el título, la rejilla de 9×5 con paso 24 y cubos isométricos, y el clic elige el bloque; los cubos no son píxel a píxel en proyección/UV. La oveja existe en el jar pero solo en Survival; el port la genera en el creativo (siembra inicial y reposición) porque la wiki dice que en creativo solo aparecen ovejas. Ver `docs/ANALISIS_TARDIA.md`. |
| `0.29` | JAR | Como 0.28_01 y `growTrees = false` en creativo: el arbusto ya no se seca sin apoyo ni a oscuras. Arreglos del protocolo multijugador. | La red no existe en el port; en solitario es 0.28_01 con el arbusto fijo. |
| `0.29_01` | JAR | Reupload de 0.29: lluvia conmutable en creativo multijugador, nombres de jugadores, construir a través de jugadores y el bedrock de admin. | Sin multijugador; en solitario es idéntico a 0.29. |
| `0.29_02` | JAR | Reupload de 0.29_01 que arregla la desconexión del servidor. | Sin servidor; en solitario es idéntico a 0.29_01. |
| `0.30-c` | JAR | Creativo de 0.30: los mismos 44 bloques de 0.28/0.29, con el terreno, el atlas y `growTrees = false` de 0.30. | Portado como 0.29: reutiliza la paleta, la barra y Select block con el panel y la rejilla del jar (cubos no píxel a píxel). |
| `0.30-s` | JAR | **Survival**: spawner de seis tipos (`nextInt(6)`: zombi, esqueleto, cerdo, creeper, araña y oveja), ovejas con lana, pastoreo de 60 ticks, esquila sin daño y drops (1–3 lanas, 10 puntos y 1–3 setas), y TNT ×10 en la casilla 8. | Portado del jar: el spawner inicial y el periódico usan los mismos conteos; la oveja usa el modelo, la lana y la IA de `Sheep`/`Sheep$1`. Verificado con captura oculta y pruebas headless; no se ha jugado a mano. |
| `0.30_01c` | JAR | Reupload creativo de 0.30; en solitario es 0.30-c. | Sin cambios de juego; misma ruta creativa que 0.30-c. |

## Los errores que se ven en las capturas

1. **Lava plana en `c0.0.12a`.** Si el jar de `c0.0.13a_03` no está instalado, el fallback pinta un naranja con ruido, no el patrón rojo/amarillo del original. Se ve comparando `capturas/comparacion/original-0.0.12a.jpg` con `capturas/comparacion/port-0.0.12a.png`.
2. **Texturas prestadas.** `0.0.15a` usa el atlas de `0.0.14a`. Las alpha privadas y varias reconstruidas usan el atlas de `0.0.11a`. Desde `0.0.19a` los tiles (cristal, esponja, telas, oro) se leen del `terrain.png` del jar; el dibujo propio solo aparece cuando falta el jar.
3. **Modelos de mobs: corregido.** Creeper y cerdo usan ya las cajas de `d/c` y `d/k`, la escala es 0,0625 fija y la animación sale de `animStep`/`run` con la pose `d/d`. Las pieles de los cuatro tipos salen de `mob/*.png` del jar. Queda pendiente el casco/armadura aleatorios del humanoide de red (`HumanoidMob`), que no usa ningún mob del modo un jugador. Detalle en `docs/ANALISIS_0.25.md`.
4. **Multijugador que no existe.** `0.0.15a`–`0.0.18a_02` eran tests de red; aquí están reducidos a un jugador, con comandos adaptados o inventados.
5. **UI y HUD propios.** El inventario, el menú de opciones, la barra rápida, la puntuación y el HUD se dibujan con el motor del port, no con la interfaz original.
6. **Survival Test: auditado.** El movimiento ya sigue `BasicAI` (7 % avance/lateral, 1 % salto `yd=0.42`, 4 % `yRotA` ±30 con ×0,9) y `Mob.travel` (0,1/0,02, ×0,91, ×0,98, −0,08, ×0,6 en suelo, agua y lava), y ataque, flechas, creeper y minado se compararon con el jar. El spawner de mobs ya sigue el `maybeSpawnMobs` del jar (4 tipos y el 16 % periódico). Detalle y citas en `docs/ANALISIS_0.25.md`.

## Qué no se ha hecho

- No se han reescrito los motores ni se han recuperado jars perdidos.
- No se ha ejecutado una comparación visual de las 48 builds en esta pasada.
- No se ha verificado el movimiento, la física, la IA ni el HUD contra el original fotograma a fotograma.
- Las builds `REC` siguen siendo reconstrucciones, pero eso no implica **BETA**: `0.24_SURVIVAL_TEST` conserva `REC` solo porque su jar no está archivado, y no lleva BETA; `0.25_SURVIVAL_TEST` no es `REC` pero sí vuelve a llevar BETA desde 0.4.2, porque pasos, IA, guardado y menú siguen reconstruidos. Las seis preclásicas están fuera de ambos avisos: su bloque 1:1 se apoya en los careos de `rd-132211` y `rd-20090515`.
