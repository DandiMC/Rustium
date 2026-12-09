# Rustium

Launcher y port a Rust de las versiones pre-clásicas de Minecraft (rd-131655,
rd-132211, rd-132328, rd-20090515, rd-160052 y rd-161348), de las Classic private
alpha (mc-161607, mc-161616, mc-161625 y mc-161648) y de las primeras Classic
(c0.0.3a, c0.0.9a, c0.0.10a, c0.0.11a, c0.0.12a y sus continuaciones hasta
c0.0.13a_03), sin cuenta de Microsoft y sin
descargar nada de Mojang: lee las texturas de la copia que ya tengas en el ordenador
y, si no hay ninguna, dibuja las suyas.

*[Read in English](README.md)*

> **Aviso: port experimental y beta.** Las seis preclásicas (rd-131655 a rd-161348) son el bloque 1:1 ya careado contra el original, y el launcher no las marca como beta. Classic, la 0.25 y las Late Classic 0.28-0.30 están en beta: las marcadas **REC** se reconstruyeron desde la wiki y todas usan el motor del port, así que hay geometría, física, IA, sonido e interfaz inventados o simplificados. La 0.24 no está en beta; **la 0.25 vuelve a beta**: sus modelos, IA, HUD, minado, cielo y peleas entre mobs se auditaron contra el jar de 0.25, pero sus pasos, la puntería de los mobs, el guardado de nivel y los toggles del menú siguen siendo reconstrucciones, y su spawner de mobs ya es el del jar (4 tipos; 5 en 0.27 con la araña). **La 0.26 tampoco está en beta, pero sí lleva REC**: su jar nunca se archivó, así que se reconstruye sobre el motor de 0.27 y conserva la tabla de puntos anterior a 0.27. **La 0.27 ya no está en beta**: sus losas, su TNT, su araña, la lluvia, las partículas nuevas y el parpadeo de la TNT salen del jar. Las texturas de bloque no están redibujadas: se leen del `terrain.png` del jar de cada versión, así que una build sin su jar instalado cae en un atlas prestado o de reemplazo. Usa las builds beta para probar y comparar, no como referencia del original. La auditoría honesta, build por build, está en **[docs/COMPARACION.md](docs/COMPARACION.md)**.

## Cómo es

![El launcher de Rustium](docs/screenshots/launcher-play-0.4.5.png)

![0.25_SURVIVAL_TEST, con un zombi en la colina](docs/screenshots/survival025.png)

![La pestaña Mundos](docs/screenshots/launcher-worlds-0.4.5.png)

![La pestaña Noticias](docs/screenshots/launcher-news-0.4.5.png)

![rd-131655, el Cave game tech test](docs/screenshots/rd-131655.png)

## Para jugar

Solo hace falta **el instalador**: `Rustium-0.4.7-setup.exe`.

- Nada más. No hay que instalar Rust, ni Java, ni el launcher oficial, ni una cuenta.
- Se instala por usuario en `%LOCALAPPDATA%\Rustium`, sin permisos de administrador.
- `Rustium.exe` y un ejecutable de juego por versión van dentro del instalador ya
  compilados y enlazados en estático: las únicas DLLs que usan son las del propio
  Windows.
- `.minecraft` es opcional. Java solo se usa si pulsas "Measure FPS".

## Las versiones

El selector encima de «Jugar» arranca cualquiera de las cuarenta y ocho versiones (las seis
pre-clásicas, las cuatro alpha privadas y las veinte primeras Classic). **Las seis preclásicas son el bloque 1:1 y no llevan BETA ni REC**; la 0.24 y la 0.27 tampoco (la 0.26 lleva REC, pero no BETA). Classic, la 0.25 y las Late Classic 0.28-0.30 están en beta, y entre esas las que no conservan su jar original llevan además **REC**:

| versión | qué trae |
|---|---|
| rd-131655 | el Cave game tech test: hierba en terrazas, roca y cuevas enormes, sin inventario y sin poder tocar bloques |
| rd-132211 | el mundo de RubyDung: césped, piedra y el velo que pulsa en el bloque que miras |
| rd-132328 | el primer móvil, los zombis, con su piel de Steve |
| rd-20090515 | partículas, más bloques y el cubo del bloque en la esquina |
| rd-160052 | el mismo motor, un build anterior |
| rd-161348 | el último build pre-clásico (su jar es el mismo que el de rd-20090515) |
| mc-161607 | reconstruida: la primera Minecraft que jugó alguien; Escape libera el ratón y no hay número de versión en pantalla |
| mc-161616 | reconstruida: la Y invierte el eje del ratón |
| mc-161625 | reconstruida: arregla las texturas y el invertido del ratón |
| mc-161648 | reconstruida: arregla el ratón; el último build sin número de versión |
| c0.0.3a | reconstruida: las cuevas vuelven, a 1024×768, antes del modo construir y del contador de fps |
| c0.0.9a | reconstruida: el modo construir con el velo blanco por las seis caras, contador de fps, a 640×480 y Escape cierra |
| c0.0.10a | reconstruida: igual que 0.0.9a pero Escape solo suelta el ratón |
| c0.0.11a | la primera Classic conservada: terreno con cuevas de `NoiseMap`, HUD con fps y chunk updates, y el modo pintar que cambia con el botón derecho |
| c0.0.12a | reconstruida: agua, lava y bedrock: océano alrededor de las islas, lagos de lava y natación, a 640×480 y con la niebla fina y naranja bajo la lava; solo 1/2/3/4/6 seleccionan bloques, como en la build archivada |
| c0.0.12a_01 | reconstruida: como 0.0.12a, a 640×480 y con la misma niebla fina y naranja bajo la lava, más el reinicio de mobs al crear un nivel |
| c0.0.12a_02 | reconstruida: la mejora de rendimiento de 0.0.12a, sin cambios de juego; abre a 640×480 y con la niebla fina y naranja bajo la lava |
| c0.0.12a_03 | el reupload archivado de 0.0.12a: correcciones de guardado y rendimiento; abre a 640×480 y de su jar salen la niebla fina y naranja bajo la lava |
| c0.0.13a | reconstruida a partir de la build de desarrollo archivada: 854×480, salto de 0.0.11a, física de agua/lava, niebla azul/roja y el mundo plano de 32×512×64 con cuevas y lava subterránea |
| c0.0.13a_03 | oficial y archivada: 854×480, sin lagos de lava sobre el nivel del mar y sin mobs naturales |
| c0.0.14a | reconstruida: arena, grava y las tres menas, árboles de tronco y hojas, arena y grava que caen, nubes, niebla lineal azul, paleta de nueve bloques y el atlas de 0.0.14a |
| c0.0.14a_08 | desarrollo: copa en cruz, niebla blanca y sombras en agua y lava |
| c0.0.15a | primer test multijugador: grava solo bajo el agua, árboles de roble pequeño y lava más lenta y brillante |
| c0.0.15a_01 | reupload: mejor interpolación del cliente, sin cambios de juego en el port |
| c0.0.15a_02 | reupload: animaciones corregidas, sin cambios de juego en el port |
| c0.0.16a | comandos de servidor adaptados a un jugador: T abre la consola, `/broadcast` escribe en el registro y `/kick` explica que no hay nadie más |
| c0.0.16a_02 | último test multijugador: niebla índigo bajo el agua en vez de blanca |
| c0.0.17a | `/setspawn`, `/spawn` y la lista de jugadores con Tab; el registro de chat aparece al escribir |
| c0.0.18a | `/teleport <x> <y> <z>` (o `/tp`), adaptado del comando de admin a coordenadas |
| c0.0.18a_02 | la fuente acepta `\`, `|`, `@` y `$`; la consola de chat los deja pasar |
| c0.0.19a | cristal, esponja, bloque de oro, barra rápida de nueve bloques, agua y lava animadas y límite de 100 fps |
| c0.0.19a_06 | corrección del temporizador de 0.0.19a: mismos bloques y barra, ticks más estables |
| c0.0.20a | inventario con B, dieciséis telas, dienteleones, rosas, setas, `/solid` y bedrock irrompible |
| c0.0.20a_02 | arreglo de la transparencia del agua de 0.0.20a, con el inventario y las plantas intactos |
| c0.0.21a | fondo gris del inventario, se puede andar y cambiar de casilla con él abierto, auto-clic y más alcance de construcción |
| c0.0.22a | efectos de sonido sintetizados al colocar y romper, M los silencia y la lava fluye más despacio |
| c0.0.23a | Escape abre un menú de opciones para FPS, invertir el ratón, distancia y sonido; la última Classic creativa |
| 0.24_SURVIVAL_TEST | modo supervivencia: 20 de salud, 20 flechas con Tab, creepers, cerdos, esqueletos y zombis, drops de bloques y mobs, puntuación y muerte sin reaparición |
| 0.25_SURVIVAL_TEST | mundos guardados, mobs más rápidos y con más alcance, reaparición de mobs, monstruos que se pelean, flechas moradas de esqueleto, cerdos que sueltan setas y puntuación siempre en pantalla |
| 0.26_SURVIVAL_TEST | reconstruida: la build perdida que estrenó el hierro, los ladrillos, la librería y el adoquín con musgo, las losas, la TNT con mecha, la araña, la lluvia y las partículas; se monta sobre el motor de 0.27 y mantiene la tabla de puntos de 0.25 |
| 0.27_SURVIVAL_TEST | losas de media altura que se apilan en dobles, TNT con mecha de 40 ticks y parpadeo, explosión en cadena, lluvia, partículas nuevas, araña con su modelo de ocho patas y JumpAttackAI, y los bloques 42/45/47/48 |
| 0.28_01 | el modo creativo del jar: obsidiana (id 49), pantalla Select block con los 44 bloques, clic izquierdo quita y derecho pone, alcance 5, sin corazones ni puntuación, y la barra arranca con los nueve primeros bloques del registro |
| 0.29 | 0.28_01 con `growTrees` desactivado: el arbusto ya no se seca; más los arreglos de ángulo del multijugador |
| 0.29_01 | reupload de 0.29: nombres de jugadores, construir a través de jugadores y lluvia conmutable en creativo |
| 0.29_02 | reupload de 0.29: arregla la desconexión del servidor; en solitario es idéntico a 0.29_01 |
| 0.30-c | creativo de 0.30: los mismos 44 bloques que 0.28/0.29, con el terreno y el atlas de 0.30 |
| 0.30-s | supervivencia de 0.30: el spawner de seis tipos del jar (zombi, esqueleto, cerdo, creeper, araña y oveja), ovejas con su lana, su IA de pastoreo, esquila y drops, y TNT ×10 en la última casilla |
| 0.30_01c | reupload creativo de 0.30: el mismo juego en solitario que 0.30-c |

Las cuatro mc-, c0.0.3a, c0.0.9a, c0.0.10a, c0.0.12a, c0.0.12a_01, c0.0.12a_02,
c0.0.13a, c0.0.14a, c0.0.15a, c0.0.15a_01, c0.0.15a_02, c0.0.16a, c0.0.16a_02,
c0.0.17a, c0.0.18a, c0.0.18a_02, c0.0.19a, c0.0.20a, c0.0.21a, c0.0.22a, c0.0.23a, 0.24_SURVIVAL_TEST y 0.26_SURVIVAL_TEST son **reconstrucciones**: sus jars nunca se archivaron. Salen del código de
c0.0.11a y de lo que documenta la Minecraft Wiki de cada una, y llevan las texturas y
la fuente de c0.0.11a cuando no hay un jar propio. El launcher las marca con **REC**
en el selector y en la lista de instancias; el id y la carpeta del mundo no cambian.

rd-131655 (el «Cave game tech test») nunca tuvo jar publicado. Está reconstruido
a partir de la Minecraft Wiki y usa las mismas texturas de RubyDung que rd-132211.

`c0.0.14a` también está perdida: sus tiles nuevos salen del jar archivado de
0.0.14a_08 y su generador sigue lo que documenta la wiki: playas, menas de 10-30
bloques y árboles. La reconstrucción de **0.0.14a** sigue el comportamiento de la
base: copa cuadrada y niebla azul lineal. `c0.0.14a_08` es una build aparte, con
lo que la wiki documenta para el desarrollo: copa en cruz, niebla blanca y sombras
en agua y lava. Del jar de `_08` se toman las texturas que la release perdida no
conserva. `c0.0.15a` cambia la grava a solo bajo el agua, estrena la copa de
roble pequeño y hace que la lava fluya más despacio y salga más brillante.

`c0.0.13a` sigue el jar que el launcher oficial archiva con ese nombre: la build de
desarrollo para probar el tamaño del mundo, no la release perdida. Genera el mundo
plano documentado de 32×512×64, cava cuevas y siembra lava bajo tierra. Su
`level.dat` usa la cabecera de 0.0.13a (magia `0x271BB788`, nombre, autor, fecha y
ancho/alto/profundidad); la cabecera también se lee, así que los niveles con otras
dimensiones, como los documentados 1024×64×64 y 512×64×512, se cargan y se dibujan.
Los guardados anteriores a 0.0.13a conservan el formato crudo de bloques y siguen
abriéndose.

## Tus mundos

Cada instancia guarda su mundo en `%APPDATA%\Rustium\worlds\<instancia>\level.dat`
por defecto, y puede apuntar a cualquier otra carpeta desde sus opciones, así que
una partida de rd-132211 nunca se abre con los bloques de otra familia. Las
instancias por defecto reutilizan el id de la versión, así que los mundos guardados
antes de que existieran las instancias siguen en su sitio. Cada instancia también
recuerda el tamaño inicial de su ventana; deja la resolución vacía para usar el
tamaño que tenía esa versión originalmente. La pestaña
**Mundos** del launcher enseña cuánto ocupa cada uno y cuándo lo jugaste, abre su
carpeta y lo borra con confirmación. Justo debajo están las instalaciones con su
carpeta.

## Para compilar desde el código

Requisitos:

- Rust estable con el objetivo `x86_64-pc-windows-gnu` (`rustup target add
  x86_64-pc-windows-gnu`).
- Un **MinGW-W64 GCC** de verdad, con su `x86_64-w64-mingw32-gcc.exe`.

Las dependencias de Rust las baja cargo solo; lo que no viene solo es el enlazador.

### Por qué hace falta decir cuál usar

El `x86_64-w64-mingw32-gcc` que suele estar en el PATH es el de **llvm-mingw**, que es
clang disfrazado. Ese driver no enlaza bien el `std` de Rust para Windows: falla incluso
al compilar un build script, con

```
ld.lld: error: undefined symbol: _Unwind_SetGR
ld.lld: error: undefined symbol: _GCC_specific_handler
ld.lld: error: undefined symbol: _Unwind_RaiseException
error: could not compile `parking_lot_core` (build script)
```

Es porque el `std` de `*-windows-gnu` espera los símbolos de unwind que exporta
MinGW-W64 (`libgcc_s`/`libunwind`) y el enlazador de llvm-mingw no los pone ahí. No es
un problema del código: con un GCC de MinGW-W64 enlaza a la primera.

### Compilar

Apunta cargo al GCC bueno con una variable de entorno, sin tocar el repo:

```bash
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="C:/mingw64/bin/x86_64-w64-mingw32-gcc.exe" \
cargo build --profile pequeno --target x86_64-pc-windows-gnu --bins
```

Cambia esa ruta por la de tu MinGW-W64 (en el PC de desarrollo está en
`C:\m\bin\x86_64-w64-mingw32-gcc.exe`). También vale un `.cargo/config.toml` local con
la misma ruta; no se versiona porque es de cada máquina.

Los ejecutables quedan en `target/x86_64-pc-windows-gnu/pequeno/` y todos tienen que
estar en la misma carpeta, porque el launcher busca el .exe de la versión elegida al
lado.

### Instalador

Con los `.exe` ya compilados y [Inno Setup 6](https://jrsoftware.org/isinfo.php)
instalado:

```powershell
powershell -ExecutionPolicy Bypass -File installer/build.ps1
```

El perfil `pequeno` quita símbolos y optimiza por tamaño para que el instalador no pase del límite de 64 MB de los launchers antiguos. Escribe `dist/Rustium-0.4.7-setup.exe`, que es el archivo que se adjunta a un release.
El launcher busca ahí el asset `.exe` con su `size` y su `digest: sha256:…`, así que un
release sin SHA-256 publicado no se descarga ni se ejecuta.

### Linux (Ubuntu y derivados)

El launcher y todos los ejecutables del juego compilan para Linux sin tocar el motor:

```bash
cargo build --profile pequeno --bins
```

Sin `--target`: en Linux se compila nativo y todo sale en `target/pequeno/`, en la
misma carpeta, porque el launcher busca el ejecutable de la version elegida al lado.

- Los datos van a `~/.local/share/Rustium` (o `$XDG_DATA_HOME/Rustium` si esta
  definido): `worlds/`, `instances.txt`, `config.txt` y `news.txt`. En Windows sigue
  siendo `%APPDATA%\Rustium`. `RUSTIUM_DATA` cambia esa carpeta en cualquier sistema.
  El `.minecraft` se busca en `~/.minecraft` (o donde diga `RUSTIUM_MC`).
- El selector de carpeta de una instancia usa el portal de XDG
  (`xdg-desktop-portal`, que Ubuntu trae de serie); sin portal, ese boton no abre
  dialogo pero el resto del launcher funciona igual.
- El sonido de la familia legacy es solo de Windows (waveOut); en Linux el juego se
  oye en silencio.
- La actualizacion automatica no se ofrece fuera de Windows: los releases solo traen
  el instalador de Inno Setup.
- Hace falta una tarjeta con Vulkan u OpenGL y las librerias de X11/Wayland del
  escritorio, lo normal en una Ubuntu de escritorio.

## Licencia

Rustium se publica bajo la [licencia Apache 2.0](LICENSE), con el aviso de atribución
en [NOTICE](NOTICE).

Si lo redistribuyes, en código o ya compilado, tienes que conservar el aviso de
copyright y el archivo `NOTICE`, y marcar los archivos que cambies: el crédito a
**DandiMC** viaja con el código. La licencia además cede licencia de patentes y no
permite usar el nombre del proyecto como respaldo.

Eso cubre solo lo que hay aquí: no se incluye ni se licencia código, texturas ni ningún
otro material de Mojang, y el launcher no descarga nada de Mojang. Minecraft es una
marca de Mojang Studios; este proyecto no está afiliado a Mojang ni a Microsoft ni
cuenta con su respaldo.

Las tres fuentes incluidas van bajo la SIL Open Font License 1.1; sus avisos de
copyright están en [assets/fonts/OFL.txt](assets/fonts/OFL.txt).
