# Auditoría por versiones — era B (clásico medio)

Alcance: `c0.0.15a`, `0.0.15a_01`, `0.0.15a_02`, `0.0.16a`, `0.0.16a_02`,
`0.0.17a`, `0.0.18a`, `0.0.18a_02`. Jars disponibles: `c0.0.15a-05311904`,
`c0.0.16a_02-081047`, `c0.0.17a-2014` y `c0.0.18a_02` (los otros cuatro no los
tiene el launcher). Descompilados en `tmp/audita/srcB-*`.

Lo abierto de la era A no se repite: se enlaza a `docs/AUDITORIA-era-a.md`.

## Tabla de hallazgos

| build | qué falla | evidencia | tipo | gravedad | estado |
|---|---|---|---|---|---|
| 0.0.15a–0.0.18a_02 (y por herencia 0.0.19a–0.0.23a) | El terreno no es 1:1: el jar estrena generador (ruido en capas, erosión, suelo, cuevas, vetas de menas, inundación desde los bordes y árboles con copa de cono) y el port parte del generador de 0.0.12a y decora encima. | `tmp/audita/srcB-c0.0.15a/com/mojang/minecraft/level/b/a.java:30-260` frente a `src/legacy/level.rs:330-398` y `generar_clasico_014_con` (línea 395) | paridad | media | anotado |
| 0.0.15a–0.0.18a_02 | Guardado: el jar escribe versión 2, con serialización Java de todo el `Level` (bloques, nombre, creador, fecha y **punto de aparición**); el port escribe cabecera versión 1 solo con bloques y metadatos, no guarda el spawn y no puede leer un `level.dat` v2 hecho por el jar (regenera el mundo). También pasa en 0.0.14a_08. | `tmp/audita/srcB-c0.0.15a/com/mojang/minecraft/level/a.java:141-210` (`writeByte(2)` y `ObjectOutputStream`); spawn en `Level.java:26-28`; port `src/legacy/level.rs:45-47` y `1423-1470` | paridad | media | anotado |
| 0.0.15a–0.0.18a_02 | Agua y lava se dibujan con la cara superior a 1,0; el jar las deja a 0,9. Es el punto abierto 2 de la era A, confirmado en estos jars. | `tmp/audita/srcB-c0.0.15a/com/mojang/minecraft/level/a/i.java:14-15`; port `src/legacy/tiles.rs:398`, `src/legacy/mesh.rs:181` | paridad | baja | anotado (ver era A) |
| 0.0.15a–0.0.18a_02 | Ritmo de los líquidos: el jar programa cada bloque cada 5 ticks y la lava además lleva retraso 5 (25 ticks); el agua va en el siguiente pase. El port fluye cada tick y frena la lava solo a la mitad. | `tmp/audita/srcB-c0.0.15a/.../level/Level.java:415-424` y `tick()` (pase cada 5 ticks); lava `level/a/i.java:136-140`; port `src/legacy/level.rs:1261` | paridad | baja | anotado |
| 0.0.16a_02, 0.0.17a, 0.0.18a_02 | Niebla bajo el agua: el jar usa azul oscuro (0,02 / 0,02 / 0,2) en las tres builds; el port usa índigo (0,18 / 0,08 / 0,42) desde 0.0.16a_02. La wiki dice "indigo" pero el dato está marcado "verify" y el jar no lo respalda. Afecta también a 0.0.19a–0.0.23a. | `tmp/audita/srcB-c0.0.16a_02/.../d.java:700-712`; `srcB-c0.0.18a_02/.../d.java:708-710`; port `src/legacy/juego.rs:7135-7158` | paridad | media | anotado (decisión) |
| 0.0.15a–0.0.18a_02 | La cabeza del zombi se movía con dos senos; el jar deja la cabeza fija: llama a `a.a(tiempo, 0, 0)` y el modelo pone las rotaciones de cabeza a cero. | `tmp/audita/srcB-c0.0.15a/.../character/a.java:35-36` y `Zombie.java` (`a.a(..., 0.0f)`); `srcB-c0.0.18a_02/.../Zombie.java:75` | bug | media | arreglado |
| 0.0.15a–0.0.18a_02 | Copa de los árboles aproximada: el jar levanta un cono de 5x5 con esquinas aleatorias; el port usa una copa fija de "roble pequeño". | `tmp/audita/srcB-c0.0.15a/.../level/b/a.java` (`Planting`, bucle de `n7 = 1 - n8/2`); port `src/legacy/level.rs:41-42`, `Copa::Roble` | paridad | baja | anotado |
| 0.0.15a_01, 0.0.15a_02, 0.0.16a, 0.0.18a | Sin jar: no verificables. El port les da el mundo de 0.0.15a y solo cambia el texto de versión; la wiki solo documenta interpolación, animación y arreglos de red. | no hay jar de esas builds en `%APPDATA%\.minecraft\versions`; wiki de 0.0.15a (tests 2 y 3) y 0.0.16a; `src/bin/classic015a01.rs`, `classic015a02.rs`, `classic016a.rs`, `classic018a.rs` | paridad | baja | anotado (no verificable) |
| 0.0.15a–0.0.18a_02 | Tamaño de ventana 854x480 fijo en el port; el jar es applet y usa el tamaño del canvas, que no queda en el jar. | `srcB-c0.0.15a/.../c.java:211` (`setDisplayMode(a, b)`); port `preparar_014` | paridad | baja | anotado (no verificable) |
| 0.0.18a_02 | El jar corrigió el glitch gráfico del agua en las esquinas; el port no reproduce ese glitch, así que no hay nada que copiar. | wiki Java Edition Classic 0.0.18a_02 (fixes) | mejora | baja | anotado |

## Comprobado sin hallazgo

- **Mobs.** En estas builds solo existe el zombi, y no aparece solo: lo suelta la tecla **G** en la posición del jugador, con máximo 256 entidades; desde 0.0.16a_02 exige el chat cerrado. Modelo humanoide de `character.a` con la piel `char.png` del jar; anda y salta al azar, no hace daño, no tiene salud y no se guarda. El port hace lo mismo (`tiene_g_zombi`, `chat_abierto`, tope 256) y en Classic el clic no golpea mobs.
- **Sonidos.** Los cuatro jars de la era no traen ningún `.ogg` ni clase de sonido: silencio es lo correcto y el port no reproduce nada en estas builds.
- **Bloques nuevos.** Ninguno: los registros de tiles de los cuatro jars llegan al id 18 (hojas). Esponja y cristal son de 0.0.19a, fuera de esta era.
- **Texturas.** El `terrain.png` de la era cambia la arena (tile 18) y la grava (19) a tonos más claros y vacía los tiles 35-37 y 52; el port carga el `terrain.png` del jar de cada build (`src/render.rs:2650-2700`), así que sale 1:1.
- **HUD y selección.** Versión en (2,2), "N fps, M chunk updates" en (2,12), cruz y el bloque elegido girando en la esquina superior derecha (jar `c.java:381-397` en 0.0.15a y `d.java:913-940` en las demás); no hay barra rápida ni rejilla hasta 0.0.19a. El port dibuja el cubo de la esquina y ninguna barra (captura de 0.0.15a y 0.0.18a_02).
- **Orden de las teclas 1-9.** Jar `c.java:85`: piedra, tierra, adoquín, tablones, arbusto, tronco, hojas, arena, grava. Igual en `bloque_para_tecla`.
- **Controles.** F cicla distancias, Y invierte el ratón, R reaparece en el spawn, Enter fija el spawn y reaparece ahí (`Entity.resetPos` usa `xSpawn/ySpawn/zSpawn`), botón central copia el bloque apuntado. Salto 0,42, gravedad 0,08, roce 0,91/0,98/0,7 en las cuatro builds.
- **Comandos y chat.** 0.0.16a: `/kick` y `/broadcast`; 0.0.17a: `/setspawn`, registro al escribir y lista con Tab; 0.0.18a: `/teleport`. El port los tiene adaptados a un jugador.
- **Estabilidad.** Capturas ocultas de 0.0.15a, 0.0.16a_02, 0.0.17a y 0.0.18a_02 con rc=0 y sin errores en consola (`tmp/audita/w/b_classic*`).

## Resumen

- Hallazgos: 10. Por tipo: 1 bug, 8 paridad, 1 mejora. Por gravedad: 3 media, 7 baja.
- Arreglado: la cabeza del zombi en Classic queda fija como en `character.a` (bandera `cabeza_fija`, aplicada al zombi inicial, al de G y a los jugadores de red; test `la_cabeza_fija_no_se_mueve_con_el_tiempo`). Captura nueva de 0.0.15a con la cabeza recta.
- Anotado: terreno aproximado de 0.0.15a–0.0.18a, guardado v2 con spawn, altura 0,9 de los líquidos, ritmo de los líquidos, niebla índigo, copa de los árboles, builds sin jar y tamaño de ventana.
- Decisiones para Dani: (1) portar el generador exacto de 0.0.15a y compañía; (2) implementar lectura/escritura del `level.dat` v2 (serialización Java) para conservar el spawn y abrir mundos del jar; (3) unificar la altura 0,9 de los líquidos; (4) corregir el ritmo de los líquidos; (5) quitar el índigo bajo el agua si se acepta el jar como fuente (afecta 0.0.16a_02–0.0.23a).
