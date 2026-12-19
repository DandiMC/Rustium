# Rustium en Android

Port del **launcher y del juego**. Al abrir la app sale un menú con las 48
builds; eliges una y arranca su motor de 2009 en el mismo bucle de winit. El
menú tiene la misma cara que el launcher del PC: fondo morado con halo, el
logo, las fuentes del launcher y la portada real de cada build. En vertical
muestra la ficha arriba y la lista debajo; en apaisado, la ficha a la izquierda
y la lista a la derecha. Las portadas van dentro del APK (`mobile/assets/covers`,
320x180), así que no hacen falta archivos extra.

## Que hace falta

- Android SDK con la plataforma 35 y build-tools (`ANDROID_HOME`).
- NDK 27.2 (`ANDROID_NDK_HOME`).
- `rustup target add aarch64-linux-android` (y `x86_64-linux-android` para el
  emulador).
- `cargo install cargo-apk`
- Un telefono ARM64 con Android 8.0 (API 26) o posterior.

## Compilar

Este crate ya no forma parte del proyecto publicado: vive fuera de git y tiene
su propio `[workspace]`. Se compila desde esta carpeta, no desde la raiz:

```sh
export ANDROID_HOME="$LOCALAPPDATA/Android/Sdk"
export ANDROID_NDK_HOME="$LOCALAPPDATA/Android/Sdk/ndk/27.2.12479018"

# El NDK 27 solo trae los clang con version (el `aarch64-linux-android-clang`
# sin numero no existe). Si `ring` falla con `assert.h not found` o el enlace
# del host revienta con la ruta del proyecto (tiene un espacio), se fijan a
# mano el compilador del target y el linker del host:
#   NDK_BIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64/bin"
#   export CC_aarch64_linux_android="$NDK_BIN/aarch64-linux-android26-clang.cmd"
#   export AR_aarch64_linux_android="$NDK_BIN/llvm-ar.exe"
#   export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android26-clang.cmd"
# El host tiene que ser MSVC (el toolchain por defecto): no poner en el PATH
# la carpeta de `stable-x86_64-pc-windows-gnu` ni CC globales, o los build
# scripts se compilan para windows-gnu y el `.rmeta` de host se mezcla.

# cargo-apk no firma release sin clave; la de depuracion del SDK vale para
# probar en un telefono.
export CARGO_APK_RELEASE_KEYSTORE="$HOME/.android/debug.keystore"
export CARGO_APK_RELEASE_KEYSTORE_PASSWORD=android

cargo apk build --release --target aarch64-linux-android
# deja el APK en target/release/apk/rustium.apk (arm64-v8a)
cargo apk run --release    # instala en el telefono y arranca
```

El APK sale firmado con la clave de depuracion: sirve para instalarlo a mano
(`adb install -r target/release/apk/rustium.apk`) pero no para publicarlo.

Para mirar el menú sin copiarlo al teléfono, desde la raíz del proyecto:

```sh
RD_MENU_SIZE=412x915 RD_MENU_SHOT=menu.png \
  cargo run --no-default-features --features movil --bin menu_movil
```

`RD_MENU_SIZE` fija el tamaño de la ventana y `RD_MENU_SHOT` guarda una captura
y cierra. Este paquete no puede tener un `main` de escritorio: `cargo apk` falla
si conviven un binario y la biblioteca.

## Texturas: la carpeta de jars

Android no tiene `%APPDATA%`, así que el menú lee los jars de una carpeta de la
propia app:

    /sdcard/Android/data/com.dandimc.rustium/files/jars

Copia ahí el contenido de tu `.minecraft` (o al menos `versions/`) con un gestor
de archivos o con `adb push`. El menú enseña cuántos jars encuentra y marca cada
build con una etiqueta `JAR` (verde) o `RESERVA` (ámbar). Si un jar falta, esa
build arranca igual, pero pinta el atlas de reserva del port.

La ruta se puede cambiar con la variable `RD_MC` (útil en el PC). El juego lee
los jars de `RD_MC/versions/<carpeta>/<carpeta>.jar`.

## Controles

En el telefono se dibujan los mismos botones que Pocket Edition
(`render::tactil_geometria`), y el toque se prueba contra esa misma geometria:
se pulsa justo lo que se ve. Con ratón y teclado se juega igual que en
escritorio.

| Zona | Gesto | Accion |
| --- | --- | --- |
| Stick (abajo izquierda) | Arrastrar el dedo alrededor del centro | Moverse: arriba avanza, a los lados se desplaza en lateral |
| JUMP (abajo derecha) | Mantener | Salta en cada tick mientras se aprieta |
| MINE (a la izquierda de JUMP) | Tocar | Rompe el bloque apuntado |
| PLACE (encima de MINE) | Tocar | Coloca un bloque en la cara apuntada |
| Resto de la pantalla | Arrastrar | Gira la camara |
| Resto de la pantalla | Tocar sin mover el dedo | Clic izquierdo en ese punto: pulsa los botones del juego (Reaparecer, menu de pausa, inventario) |
| Barra rapida | Tocar una casilla | Elige ese bloque (como las teclas 1-9) |
| Fila de arriba (II, F3, TAB...) | Tocar | Mismas teclas: pausa, datos, lista de jugadores, sonido, respawn, lluvia e inventario (B) |

El stick escribe las teclas `w`/`a`/`s`/`d` y los botones lanzan el mismo clic
de ratón que la build espera, así que cada versión conserva sus reglas (romper
o poner, el modo de 0.0.11a, el inventario de 0.24/0.25...).

La fila de arriba solo enseña las teclas que esa build entiende: `II` (pausa) y
`F3` siempre, `G` en las RubyDung, `TAB` para la lista o las flechas, `M` el
sonido, `R` el respawn de 0.0.13a/0.0.14a, `F5` la lluvia de 0.27 y `B` el
inventario de bloques.

**rd-131655** (Cave game tech test) usa `src/legacy/cavegame.rs`: mundo de
256x64x256 con cuevas, solo hierba y roca, sin romper ni colocar bloques y sin
HUD. No tiene jar propio: sus texturas salen del de rd-132211. En el teléfono
lleva stick, salto, mirar, `R` (reaparecer, y si se mantiene repite) e `II`
(salir del juego, como Escape); no lleva MINE ni PLACE porque el original no
deja tocar bloques.

**rd-132211** y **rd-132328** traen su propio motor (`src/legacy/rubydung.rs`).
Su original no tiene menú de pausa: `II` cierra el juego (el botón Atrás de
Android no llega a la app) y `R` vuelve a la posición de inicio. MINE usa el
clic derecho (rompe) y
PLACE el izquierdo (coloca), igual que esos binarios. rd-132211 no tiene zombis
y su original no dibuja HUD: en el teléfono solo se añade la cruz de mira, para
saber a qué bloque apuntan MINE y PLACE.

El menú de pausa sirve para volver a jugar, apagar el sonido o cambiar la
distancia. En las Classic de texto se toca la línea que se quiere.

## Nombre del jugador

En el menú, el botón `i` abre la información y tiene el campo **Nombre del
jugador**. Se guarda en `config.txt`, en la carpeta de datos de la app (en Android
el directorio de trabajo es de solo lectura), y sale en la lista de jugadores
(`TAB`) y en el chat. Sin nombre se usa «Jugador».

El menú también guarda en `config.txt` la última build elegida (`build=<id>`):
al abrir la app vuelve a esa build y la lista baja hasta ella. El buscador de
la lista filtra por nombre (sin mirar mayúsculas) y la `✕` vacía el filtro.
La cabecera muestra la versión del launcher bajo el logo (`v0.4.9`).

Ese mismo panel dice cuántas builds hay, cuántas tienen jar, la carpeta exacta
y las builds que no entran en el APK. Ahora entran las 48.

La app va a pantalla completa: el manifiesto usa el tema
`Theme.Material.NoActionBar.Fullscreen`, porque con `targetSdkVersion = 35`
Android pinta la barra de estado encima del juego.

## Pendiente

- **APK**: el menú y el motor compilan contra `aarch64-linux-android`, pero no
  se ha probado en un telefono. Falta montar el APK y mirar logcat.
- **Menú de pausa**: en el juego no hay botón para volver al menú; se sale
  cerrando la app. Escape y los menús del jar siguen siendo de teclado.
- **Sonido**: la salida de audio del juego es de Windows (`waveOut`); en Android
  no suena nada todavía.
- **Superficie perdida**: al volver de segundo plano se recrea ventana y
  dispositivo, pero un `SurfaceError` a mitad de frame sigue siendo un `unwrap`.
