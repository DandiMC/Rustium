# Rustium en Android

Port del **juego** (no del launcher): un solo mundo, una sola version jugable y
el mismo motor que en escritorio. Este crate solo aporta el punto de entrada
(`android_main`) y la pantalla tactil; `src/app.rs` es el mismo bucle que usa la
version de Windows/Linux.

## Que hace falta

- Android SDK con la plataforma 35 y build-tools (`ANDROID_HOME`).
- NDK 27.2 (`ANDROID_NDK_HOME`).
- `rustup target add aarch64-linux-android` (y `x86_64-linux-android` para el
  emulador).
- `cargo install cargo-apk`
- Un telefono ARM64 con Android 8.0 (API 26) o posterior.

## Compilar

Desde la raiz del repositorio:

```sh
export ANDROID_HOME="$LOCALAPPDATA/Android/Sdk"
export ANDROID_NDK_HOME="$LOCALAPPDATA/Android/Sdk/ndk/27.2.12479018"

# cargo-apk no firma release sin clave; la de depuracion del SDK vale para
# probar en un telefono.
export CARGO_APK_RELEASE_KEYSTORE="$HOME/.android/debug.keystore"
export CARGO_APK_RELEASE_KEYSTORE_PASSWORD=android

cargo apk build -p rustium-mobile --release --target aarch64-linux-android
# deja el APK en target/release/apk/rustium.apk (arm64-v8a, ~3 MB)
cargo apk run -p rustium-mobile --release    # instala en el telefono y arranca
```

El APK sale firmado con la clave de depuracion: sirve para instalarlo a mano
(`adb install -r target/release/apk/rustium.apk`) pero no para publicarlo.

Ojo: la biblioteca del juego sola (`cargo check --target aarch64-linux-android`)
no compila, porque winit necesita la feature `android-native-activity` que aporta
este crate. El APK si, porque cargo-apk compila el paquete `rustium-mobile`.

## Controles

Los botones se dibujan en pantalla (`render::tactil_geometria`), como en Pocket
Edition, y el toque se prueba contra esa misma geometria: se pulsa justo lo que
se ve. En escritorio se pueden mirar con `RD_TACTIL=1`.

| Zona | Gesto | Accion |
| --- | --- | --- |
| Stick (abajo izquierda) | Arrastrar el dedo alrededor del centro | Moverse: arriba avanza, a los lados se desplaza en lateral |
| JUMP (abajo derecha) | Mantener | Salta en cada tick mientras se aprieta |
| MINE (a la izquierda de JUMP) | Tocar | Rompe el bloque apuntado |
| PLACE (encima de MINE) | Tocar | Coloca un bloque en la cara apuntada |
| Resto de la pantalla | Arrastrar | Gira la camara |

El juego apunta siempre al centro de la pantalla, como el original con el raton
capturado, y en Android muestra una cruz de mira ahi (con raton no, igual que el
original). Los botones solo aparecen en Android (o con `RD_TACTIL=1`); con raton
y teclado se juega igual que en escritorio.

La app va a pantalla completa: el manifiesto usa el tema
`Theme.Material.NoActionBar.Fullscreen`, porque con `targetSdkVersion = 35`
Android pinta la barra de estado encima del juego. No se puede cambiar por JNI
desde `android_main`: ese hilo no es el de la interfaz y el sistema mata la app
con `CalledFromWrongThreadException`.

## Pendiente

- **Texturas**: sin el jar original de `rd-132211` el juego pinta el atlas
  procedural (`generate_atlas`). Falta decidir si se empaqueta un `terrain.png`
  en el APK.
- **Sonido**: la salida de audio del juego es de Windows (`waveOut`); en Android
  no suena nada todavia.
- **Superficie perdida**: al volver de segundo plano se recrea ventana y
  dispositivo, pero un `SurfaceError` a mitad de frame sigue siendo un `unwrap`.
- **Probado en un telefono**: nada, todavia. Solo se ha comprobado que el
  `android_main` compila contra el target de Android y que el crate de
  escritorio sigue compilando.
