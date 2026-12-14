# Novedades de Rustium

Lo que ha cambiado en cada versión, contado sin tecnicismos. Lo más nuevo va
arriba. Para el detalle fino, cada versión tiene su nota en GitHub.

## 0.4.14

**Las auditorías de jugador, mobs, mundo e interfaz entran en una build para jugar:**

- **Lava**: quema al jugador; ya no se puede estar dentro sin perder vida.
- **Caída**: cuenta la caída entera, como el original.
- **Drops**: el tronco suelta de tres a cinco tablones y las hojas un arbusto de
  vez en cuando.
- **Pasos**: suenan en 0.0.22a y 0.0.23a.
- **Barra creativa**: 0.28-0.30 trae los nueve bloques del jar (piedra, adoquín,
  ladrillos, tierra, tablones, tronco, hojas, cristal y losa).
- **Romper**: hace ruido en 0.28-0.30.
- **Estabilidad**: cambiar de ventana con una tecla pulsada ya no deja al
  jugador andando solo, y si el mundo no se puede guardar el juego lo dice en
  vez de cerrarse en silencio.
- **Interfaz y menús**: HUD, corazones, burbujas e inventarios de 0.20a-0.30
  siguen el jar; Select block va a 1,6x; pausa, opciones, muerte y chat de
  0.24/0.25 quedan como el original.

## 0.4.7

**La 0.27-0.30 se comparan contra sus jars.** La pasada corrige el menú, las
opciones, el HUD y la pantalla de selección de bloque:

- **Menú**: Escape abre el Game menu también en 0.27-0.30; Options, Generate,
  Save, Load y Back responden, y Load deja de estar apagado. Save/Load usan
  `level.dat` directamente (no las pantallas del jar).
- **Options**: los ocho ajustes del jar en dos columnas, con Music, Sound,
  Invert mouse, Show FPS, Render distance FAR/NORMAL/SHORT/TINY, View bobbing,
  3d anaglyph y Limit framerate, más Controls... y Done. Controls enseña los
  diez binds, pero es una lista fija: el puerto no reasigna teclas.
- **HUD**: los tres jars de 0.30 imprimen `0.30` (antes `0.30-c`/`0.30-s`);
  0.27 y 0.30-s recuperan Score y Arrows. En menús se ocultan HUD, barra rápida,
  corazones y cruz; el cubo de la esquina ya no sale en creativo.
- **Select block**: panel 240x150 desde y=30, título, rejilla de 24 px y cubos
  isométricos; el clic elige el bloque y lo copia a la casilla activa.
- **Spawner y oveja**: el spawner de 0.27 (5 tipos, 16 % por tick) y el de
  0.30-s (6 tipos, oveja incluida) se revisaron contra el jar; la oveja conserva
  modelo, lana, esquilado, pastoreo y drops.

## 0.4.6

**La 0.25 se acerca al jar y las Late Classic entran en el instalador.** Cuatro
arreglos sobre la 0.25 y el cierre de 0.28-0.30, con 47 binarios en total:

- **Hojas y sapling**: el sapling ya no es solido (se puede atravesar y no tapa
  el mundo como un bloque), y las hojas, aunque chocan, ya no se recortan entre
  si: se ven todas sus caras, sin agujeros ni XRAY en el dosel.
- **Spawner**: la 0.25/0.27 ya no usa la corona de seis mobs del port. Usa el
  `maybeSpawnMobs` del jar limpio: 4 tipos (5 en 0.27, con la arana), `vol/800`
  intentos al generar el mundo, 16 % por tick con tope de 320, descarte de
  solidos/liquidos/luz y la misma secuencia del `Random`, incluidos los
  `nextInt(1)`. Al cargar un mundo guardado no se vuelve a sembrar.
- **F3**: la linea `N fps, N chunk updates` va donde el jar (debajo del titulo)
  y F3 la enciende y apaga entera; el titulo de version sigue visible. Se quito
  el overlay `FPS N` duplicado.
- **0.28-0.30**: la 0.28_01, la 0.29/0.29_01/0.29_02, la 0.30-c, la 0.30-s y
  la 0.30_01c entran en el instalador; la 0.30-s conserva el spawner de seis
  tipos y la oveja. La pantalla Select block de 0.28-0.30 sigue siendo la rejilla
  9x5 del port, no la pantalla 3D exacta.

## 0.4.5

**La pagina de Play se rediseña.** Deja de repetir datos y pasa a un hero grande
con la portada real del juego y tres tarjetas debajo:

- **Hero**: el nombre de la instancia, la version y la resolucion solo cuando
  aportan (fuera el "auto"), el chip de estado, **Play** con **How to install** al
  lado y la portada 16:9 del juego recortada de verdad, no un cuadro.
- **Tarjetas**: Texturas (con el bloque isometrico como icono y un solo
  Refresh), Rendimiento (Java y Rust, con Measure FPS) y Mundo (tamano, fecha,
  ruta y Open folder). Fuera la ficha lateral de instalacion, la tarjeta de
  atajos, la barra segmentada de acciones y la fila de resolucion: cada dato vive
  en un solo sitio y los atajos quedan como una linea al pie.
- **Bordes**: tarjetas de 16 a 22, botones de 12 a 14/16, hero a 16, rail a 13,
  pills a 11, portada a 18 e inputs a 10.
- **Iconos**: Play, News, Worlds y Screenshots redibujados con trazo 1.9; Worlds
  pasa a un cubo isometrico.
- **Movimiento**: las paginas entran con un fundido y un deslizamiento corto, el
  hero se funde al cambiar de instancia, y las filas, botones, pills y la barra
  de acciones animan su hover.

Solo cambia el launcher: los 40 binarios del juego son los de la 0.4.4.

## 0.4.4

**El launcher vuelve a parecerse al original y el juego recuerda tu mundo.** La
navegacion regresa al rail, cada pagina recupera su titulo grande y, de paso, la
instalacion estrena nombre propio y skin, y la 0.24/0.25 retoma el `level.dat`
guardado en vez de regenerar el terreno:

- **Rail**: la cuenta arriba, las cuatro paginas como filas del rail (la activa
  con su barra magenta) y las instancias como tarjetas separadas, con la
  seleccion suave en vez de una banda a todo lo ancho.
- **Pagina**: el titulo grande de la seccion y el contador de jugadores en linea
  a la derecha.
- **Perfil**: un nombre publico por instalacion, de 3 a 16 caracteres (empieza
  por letra; letras, numeros y guion bajo), con los cambios limitados por el
  servidor. No es una cuenta ni hace falta contrasena.
- **Skin propia**: un PNG de 64x32 o 64x64 por instancia, elegido con el selector
  de archivos; solo se usa para el jugador y el resto de mobs conserva la suya.
  Se comprueba el tamano antes de aceptarlo.
- **Mundo guardado**: al entrar en 0.24/0.25 se lee el `level.dat` de la carpeta
  del mundo y la partida sigue tal cual, con la luz recalculada; antes se
  regeneraba el terreno y el mundo cargado salia a oscuras.
- **Borde**: una pared invisible en los cuatro lados, fuera del mundo, para que
  no se pueda cruzar la bedrock decorativa del borde y caer al vacio.
- **Mobs**: el spawner es el `maybeSpawnMobs` del jar limpio: 4 tipos (5 en la
  0.27), `vol/800` intentos al generar y 16 % por tick con tope de 320. Ya no
  hay corona de seis mobs ni siembra al cargar un mundo.
- **Dano**: el mob herido se redibuja en un segundo pase aditivo durante los 10
  primeros ticks de invulnerabilidad, como `invulnerableTime` en el jar.
- **Balanceo**: el paso guarda su foto por tick, asi que el mob deja de temblar
  al caminar.

## 0.4.3

**Mismo juego, número nuevo: así el aviso de actualización vuelve a salir.** El
launcher compara el tag del último release con su propia versión, de modo que
reemplazar el `.exe` de un release ya publicado no avisa a quien tenga instalada
esa versión. Por eso los binarios y los seis arreglos de la 0.4.2 (hojas, física,
orilla del agua, rueda del inventario, Generate new level y flechas) se publican
bajo 0.4.3:

- **Contenido**: no hay cambios respecto al instalador 0.4.2 ya recompilado. Son
  los 40 binarios del perfil `pequeno` y los mismos arreglos, contados en la nota
  de la 0.4.2.
- **Actualización**: al subir el número, el launcher de 0.4.2 o anterior ve la
  versión nueva, descarga el instalador y lo ejecuta por encima.

## 0.4.2

**La 0.25 vuelve a beta y cierra su tanda de arreglos.** Se revisaron los
pasos, la puntería de los mobs, el guardado y los toggles del menú, y el borde
de roca y agua ya repite su textura como el jar:

- **Pasos**: los OGG de `step/` se leen de los recursos locales, se decodifican
  y se reproducen; el paso se dispara con `walkDist` y el sonido del bloque que
  hay bajo los pies.
- **Puntería**: el giro de los mobs usa el plano x/y y la altura z, en vez de
  mezclar z con una coordenada horizontal.
- **Guardado**: **Save level** escribe un `level.dat` gzip con el mundo; **Load**
  sigue desactivado.
- **Menú**: sonido, invertir ratón, distancia corta y FPS cambian su opción; F3
  solo alterna el contador en 0.25 y no oculta el HUD.
- **Borde**: la roca y el agua usan una textura de 16×16 con sampler Repeat y UV
  en bloques, así que repiten una vez por bloque sin volver a los ~74.000 quads.
- La 0.25 vuelve a llevar **BETA**: sigue siendo una reconstrucción, no el jar
  original de 2009.

## 0.4.1

**La 0.27 cierra lo que le faltaba.** Con la lluvia, las partículas nuevas y el
parpadeo de la TNT, su delta queda portado del jar y deja de estar en beta:

- **Lluvia**: `rain.png` se dibuja en el anillo de 11×11 columnas alrededor del
  jugador, con dos quads cruzados por columna y el alfa por distancia del jar.
  **F5** la enciende y la apaga, como la tecla 63 del original; mientras cae,
  cada tick suelta 50 gotas de `WaterDropParticle`.
- **Partículas nuevas**: el humo de la TNT sale cada tick, sube y cambia de tile
  de 7 a 0 en `particles.png`; las gotas usan el tile 16 y caen 0,06 por tick;
  el polvo de la explosión lleva el color 0,6 y la gravedad del tile (la TNT, 0).
- **Parpadeo de la TNT**: además del cubo texturado, se dibuja el segundo pase
  blanco aditivo del jar con alfa 0,4, 0,6 y 0,9 según la mecha.
- Las texturas `rain.png` y `particles.png` se leen del jar de `c0.27_st`, no se
  empaquetan ni se redibujan.

## 0.4.0

**0.27 SURVIVAL TEST entra en el launcher, con su araña.** La versión que añadió
las losas, la TNT y los bloques de construcción ya se puede elegir y jugar:

- **Las losas** ocupan media altura de verdad: se ve el canto, se puede subir a
  ellas y poner una encima de otra las convierte en losa doble.
- **La TNT** se enciende al golpearla, arde 40 ticks, vuela por la explosión y
  encadena las TNT que pilla cerca. Quedan pendientes su parpadeo y la lluvia.
- **La araña** corre, persigue y salta hacia ti con el `JumpAttackAI` del jar;
  su modelo es el de ocho patas, con la piel `mob/spider.png`, y da 105 puntos
  al matarla.
- Los bloques de hierro, ladrillos, librería y adoquín con musgo salen del atlas
  de 0.27, igual que el resto de texturas.

En 0.4.0 la 0.27 seguía marcada **beta**: faltaban la lluvia, las partículas nuevas
y el parpadeo de la TNT. La 0.4.1 los añade y la saca de beta. La 0.24 sigue sin
beta; la 0.25 vuelve a beta en 0.4.2.

## 0.3.19

**La esquina de las primeras builds, medida en el original.** La interfaz de
RubyDung no es la misma en todas sus versiones, y ahora cada una la dibuja como
su `.jar`:

- `rd-160052` arranca a pantalla completa (su programa tiene
  `FULLSCREEN_MODE = true`) y mide la interfaz en píxeles: el cubo del bloque
  elegido va a 48 píxeles de la esquina superior derecha y la cruz mide 17.
  Antes se quedaba en ventana y con la cruz pequeña.
- `rd-20090515` y `rd-161348` sí normalizan la interfaz a 240 de alto, pero el
  cubo estaba pegado a la esquina izquierda: ahora va a la derecha, donde lo
  pinta su `drawGui`.

**`c0.0.11a` abre como el original**: ventana de 854x480 en vez de 1024x768, y
su niebla es la suave de las Classic (densidad 0.01; el port arrastraba la 0.06
de las builds de RubyDung). Lo mismo para `0.0.12a_03` y `0.0.13a_03` al aire
libre.

**Romper en RubyDung ya suelta lo que suelta el original**: las tres builds que
conservan su `.jar` (`rd-160052`, `rd-20090515`, `rd-161348`) traen motor de
partículas y su `Tile.destroy` lanza las 64 partículas del bloque. El port no
lanzaba ninguna.

**El polvo de picar, en su sitio.** El empuje inicial sube por el eje vertical
(estaba en el eje de profundidad), cada mota mide lo que el original (0.06 a
0.12 bloques) en vez de una caja de colisión de 0.06, y el polvo se dibuja al
brillo de su build: 0.8 en RubyDung y 0.6 por la luz del bloque en 0.24/0.25.

**El brazo en primera persona** ya no lleva el pivote del modelo: el original
llama directo a la lista del brazo, así que la mano sale de la caja centrada y
no desplazada 5 píxeles.

---

## 0.3.18

**Los mundos de 0.24 y 0.25 son ahora los del original.** El generador de
mundos de esas dos builds se tradujo del programa original (el `.jar`), no se
reinventó: mismo relieve, mismas cuevas, mismas menas, misma agua y lava, mismos
árboles y mismos champiñones. Se comprobó bloque a bloque contra el original, así
que la misma semilla da exactamente el mismo mundo.

**Minar se nota.** Antes cualquier bloque desaparecía al primer clic. Ahora cada
bloque tiene la dureza que le toca en 0.24/0.25 y hay que mantener pulsado:

- piedra, un segundo; tierra y arena, medio segundo; césped y grava, algo más de
  medio segundo; lana, casi un segundo; la piedra labrada y los tablones, dos
  segundos; los troncos, dos segundos y medio; las menas y el bloque de oro, tres
  segundos.
- el cristal se rompe en un tercio de segundo, las hojas casi al instante y las
  flores, arbustos y setas al primer toque.
- mientras picas se ve la grieta avanzar sobre el bloque y sale polvo del punto
  que estás golpeando, como en el original.
- si sueltas el botón o cambias de bloque, el progreso vuelve a cero; tras romper
  uno hay una pausa de un cuarto de segundo antes de poder seguir.

**Lo que sueltan los bloques, como debe ser.** El tronco da tres tablones (antes
daba entre tres y cinco), las hojas no dan nada (antes a veces daban un arbusto),
el césped da tierra y el resto de bloques se sueltan a sí mismos.

**Los champiñones ya se pueden usar.** Con uno en la mano y clic derecho: el
marrón te devuelve dos corazones y medio y el rojo te quita uno y medio, y en los
dos casos se gasta el champiñón. Antes no hacían nada.

**La mano y el brazo de primera persona** se ven como en el original: el bloque
que llevas en la mano con su balanceo de siete pasos y el brazo con la piel del
personaje (el de 64x32 del jar) cuando no llevas nada.

**Retoques de interfaz**: la barra rápida gasta de verdad al colocar bloques y el
HUD de supervivencia (corazones, flechas y puntuación) sigue el del jar.

---

*Las versiones anteriores están en las notas de cada release de GitHub.*
