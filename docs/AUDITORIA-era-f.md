# Auditoría era F — el port en general

Alcance: estabilidad del port completo, sin comparar con el jar. Se mira el
juego de escritorio (`src/app.rs`), el menú (`src/launcher.rs`), el launcher
(`src/bin/rustium.rs`) y las builds antiguas (`src/legacy/`), porque todas
comparten el mismo motor de ventana, audio y guardado.

Método: arnés oculto (`RD_SMOKE=1 RD_SMOKE_OCULTO=1`), lectura del código,
pruebas de datos raros (mundo corrupto, atlas malo, `level.dat` que es una
carpeta) y muestreo de memoria con `Get-Process`. Sin ventanas visibles.

Las decisiones pendientes de las eras C, D y E siguen esperando a Dani y no se
tocaron.

## Tabla de hallazgos

| zona | qué pasa | cómo se reproduce | tipo | gravedad | estado |
|---|---|---|---|---|---|
| Controles | Al perder el foco (alt-tab, clic en otra ventana) Windows no manda el "soltar" de las teclas pulsadas. El port general y las 48 builds no limpiaban el teclado: el jugador seguía andando solo. En 0.0.14a+ el clic mantenido también seguía rompiendo. | Mantener W, hacer alt-tab, soltar W y volver a la ventana. | controles | media | arreglado |
| Estabilidad | `event_loop.run_app(&mut app).unwrap()`: un error del bucle de ventanas mataba el proceso sin mensaje. | Forzar un error del bucle (p. ej. cerrar la ventana mientras se crea). | estabilidad | baja | arreglado |
| Estabilidad | Si no hay GPU compatible, `Renderer::new` reventaba con "called `Option::unwrap()` on a `None` value". Ahora el pánico dice "no hay ninguna GPU compatible con wgpu en este equipo". | Arrancar en una máquina sin adaptador válido (no reproducible aquí). | estabilidad | media | arreglado en parte |
| Estabilidad | `.duration_since(UNIX_EPOCH).unwrap()` en el resaltado del bloque: pánico si el reloj del sistema salta antes de 1970. | Cambiar el reloj del sistema a 1969 con el juego abierto. | estabilidad | baja | arreglado |
| Estabilidad | El arnés imprimía "SMOKE OK" dos veces: `event_loop.exit()` no corta el cuadro en curso. | `RD_SMOKE=1` con cualquier build de `legacy/juego.rs` o `cavegame.rs`. | estabilidad | baja | arreglado |
| Estabilidad | El guardado al cerrar y al pulsar Escape usaba `let _ = self.nivel.save()`: si fallaba (carpeta sin permisos, disco lleno) no se sabía. Ahora sale un aviso por stderr. | Poner `level.dat` como carpeta y cerrar con X. | estabilidad | baja | arreglado |
| Arranque | `rustium --status` se colgaba según la nota anterior. No se reproduce: sale en 257 ms y detecta las texturas. | `rustium --status` en esta máquina. | arranque | baja | sin cambio (no reproducible) |
| Estabilidad | `level.dat` corrupto (basura binaria) o convertido en carpeta: el juego arranca, regenera el mundo y no se cierra. No avisa al jugador. | Escribir basura en `level.dat` y arrancar 0.25. | estabilidad | media | probado, se deja anotado |
| Estabilidad | `.jar` de texturas ausente o roto: arranca con texturas generadas, sin aviso en el log. `lit` sigue siendo mayor que 0. | `RD_ATLAS=/ruta/que/no/existe.jar`. | estabilidad | baja | probado, se deja anotado |
| Estabilidad | `config.txt`: el parser ignora líneas raras, conserva claves de otras versiones y escribe con temporal + renombrado. Tests existentes en `src/bin/rustium.rs`. | `cargo test --bin rustium` (tests `config_keeps_the_keys_of_other_versions`, `atomic_write_replaces_the_file_and_leaves_no_temp`). | estabilidad | baja | sin hallazgo |
| Memoria | 3000 cuadros ocultos de 0.25: la memoria sube de 105 MB a 551 MB y se queda en ~490 MB. Sube al cargar chunks y luego no crece por cuadro. | Muestreo de `WorkingSet64` cada 1,5 s con `RD_SMOKE_FRAMES=3000`. | memoria | baja | medido, sin fuga por cuadro |
| Memoria | Un hilo por cada paso de sonido y un hilo de presencia de Discord. Terminan al cerrar y no se acumulan entre arranques. | 5 arranques y cierres seguidos; sin procesos ni ficheros restantes. | memoria | baja | medido, sin hallazgo |
| Estabilidad | Ventana minimizada u ocluida: el bucle sigue pidiendo cuadros y dibujando (no se atiende `Occluded`). Puede gastar CPU de fondo. | Minimizar y mirar el uso de CPU. | estabilidad | baja | anotado |
| Arranque | Cinco arranques y cierres seguidos de 0.25: 4,1–4,8 s cada uno, código de salida 0, una sola línea de log y ningún fichero ni proceso que quede. | Bucle de 5 ejecuciones del arnés oculto con 90 cuadros. | arranque | baja | verificado, sin hallazgo |
| Estabilidad | El arnés sale con `event_loop.exit()` sin pasar por `CloseRequested` ni `exiting`, así que no guarda el mundo. Es del arnés: el jugador con X o Escape sí guarda. | Comparar el log del arnés con un cierre normal. | estabilidad | baja | anotado (solo arnés) |

## Comprobado sin hallazgo

- **Log al arrancar y cerrar.** Arranque oculto de 0.25 y de rd-131655: cero
  líneas de `ERROR`, `WARN`, `wgpu` o `panic`, y una sola línea `SMOKE OK`.
- **Repetición por cuadro.** No hay mensajes de wgpu ni de audio repetidos: el
  log de los arneses solo tiene la línea final.
- **Cierre limpio.** Código de salida 0 en todos los arranques; no quedan
  ficheros temporales (`config.tmp`, capturas) ni procesos.
- **`--status` del launcher.** 257 ms y detecta el jar de texturas.
- **Datos raros.** `level.dat` con basura, `level.dat` como carpeta y atlas
  inexistente: el juego arranca y dice qué pasa por stderr cuando el guardado
  falla; nunca se cierra solo.
- **Foco y ventana.** La pérdida de foco ahora limpia teclado y botón
  mantenido; el siguiente clic vuelve a capturar el ratón.

## Resumen

- Hallazgos: 15. Por tipo: 1 controles, 10 estabilidad, 2 memoria, 2 arranque.
  Por gravedad: 3 media y 12 baja.
- Arreglados: (1) teclas y botón pillados al perder el foco en el juego general,
  en `legacy/juego.rs` y en `cavegame.rs`; (2) error del bucle de ventanas con
  mensaje y salida 1; (3) mensaje claro cuando no hay GPU (el pánico sigue,
  porque cambiar la firma de `Renderer::new` toca `mobile/`); (4) `unwrap` del
  reloj en el resaltado; (5) "SMOKE OK" duplicado en el arnés; (6) aviso cuando
  no se puede guardar `level.dat` al cerrar o con Escape.
- Comprobación: `cargo test --lib` 132 en verde, bins `rubydung-rs`, `rustium`,
  `rd131655` y `classic025` compilando, arranque oculto de 0.25 y rd-131655 con
  una línea `SMOKE OK` cada uno, y `--status` en 257 ms. Las teclas al perder
  el foco no se probaron en una ventana real: Dani debe hacer un alt-tab con W
  pulsada.
- Anotado: aviso al jugador con mundo corrupto o texturas ausentes, gasto de
  CPU con la ventana minimizada, y `Renderer::new` que aún puede pánicos
  (necesita devolver `Result` y tocar `mobile/`).
- Decisiones para Dani: ninguna nueva de esta era. Siguen las 7 de la era C,
  las 4 de la era D y las 5 de la era E.
