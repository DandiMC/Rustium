# Careo 0.25 contra el jar real

Arnés diferencial para portar el generador de mundos de Minecraft Classic 0.25
a Rust. Genera el mismo mundo con el generador real del jar y vuelca los
bloques para compararlos bloque a bloque con `src/legacy/level.rs`.

No se versiona material de Mojang: ni el jar ni los volcados. Aquí solo están
el volcador, el stub y los scripts.

## Requisitos

- Un JDK (probado con Temurin 21).
- El jar de 0.25 descomprimible (`minecraft-0.25.jar`, también sirve el
  `.jar` de `launcher` de esa versión).
- Rust con el target `x86_64-pc-windows-gnu` para el test.

## Cómo repetirlo

```sh
./analisis/careo025/preparar.sh /ruta/a/minecraft-0.25.jar 1234567
cargo +stable-x86_64-pc-windows-gnu test --release \
  --target x86_64-pc-windows-gnu --bin classic025 careo_025 -- --nocapture
```

`preparar.sh` descomprime el jar en `tmp/jar025` (ignorado por git), compila
`stub/` y `Dump025.java` en `analisis/careo025/build/` (los `.class` están
ignorados) y escribe dos volcados con la misma semilla:

- `tmp/careo025/jar_a.bin`
- `tmp/careo025/jar_b.bin`

El test los lee de `tmp/careo025` salvo que se defina `RD_CAREO025`; la semilla
se cambia con `RD_CAREO025_SEED` (por defecto 1234567). Sin volcados el test no
falla: avisa y termina. Con `RD_CAREO025_STRICT=1` cualquier diferencia del
núcleo determinista es un fallo.

Después del careo, `analiza.py` ayuda a mirar cotas, desalineado y agua:

```sh
python analisis/careo025/analiza.py tmp/careo025/jar_a.bin bloques_port.raw
```

## Qué hace el volcador

`Dump025` carga `com.mojang.minecraft.level.a.a` (el generador real) y le
inyecta por reflexión un `Random(semilla)` en su campo `e`, que es el único
punto no determinista del terreno. El stub `com.mojang.minecraft.i` sustituye
la pantalla de carga, que llama a LWJGL sin contexto GL; va primero en el
classpath.

Formato del volcado (`DataOutputStream`, big-endian): `"J025"`, ancho, alto,
fondo, nivel del agua, número de bloques y el `byte[]` de bloques sin tocar.
El índice es el del juego: `(y * alto + z) * ancho + x`.

`SeedLevel.java` reescribe además `Level.class` para que su `Random` de los
árboles (`Level.c`) se cree con la misma semilla: `new Random()` pasa a
`new Random(SEMILLA)`. Así los árboles también son deterministas y el núcleo
son las 4.194.304 celdas: el careo exige el 100 % y hoy da 0 diferencias.

`Snap.java` (fotos por etapa) solo siembra el `Random` del generador, no el de
`Level`, así que sus fotos sirven hasta `growing`; la de `planting` cambia de
una corrida a otra y no vale para árboles.

## Estado del port

`src/legacy/gen025.rs` implementa las etapas del jar en el mismo orden
(Raising, Eroding, Soiling, Carving + menas, Watering, Melting, Growing,
flores, setas, árboles) y `Nivel::generar_024` lo llama. Dos detalles que
cuadran el flujo del `Random` y que costaron el careo:

- Los filtros Perlin se crean **dentro de cada etapa** (Raising 5, Eroding 4,
  Soiling 1 y Growing 2), no en el constructor: crearlos antes desplaza el
  flujo y arruina todo desde Carving.
- Las setas van sobre piedra (`a.h`), no sobre césped; el césped (`a.i`) es el
  soporte de las flores.
