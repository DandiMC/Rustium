# Auditoría por versiones — era D (Survival Test)

Alcance: `0.24_SURVIVAL_TEST`, `0.24_SURVIVAL_TEST_03`, `0.25_SURVIVAL_TEST`,
`0.25_05_damage`, `0.26_SURVIVAL_TEST`, `0.27_SURVIVAL_TEST`. Jars disponibles:
`c0.24_st_03`, `c0.25_05_st` y `c0.27_st` (0.24 base, 0.25 base y 0.26 no
están en el equipo: no verificables). Descompilados en `tmp/audita/srcD-*`.

Lo abierto de las eras A, B y C no se repite: se enlaza a
`docs/AUDITORIA-era-a.md`, `-era-b.md` y `-era-c.md`.

## Tabla de hallazgos

| build | qué falla | evidencia | tipo | gravedad | estado |
|---|---|---|---|---|---|
| 0.24–0.27 | El jugador no se quema en la lava: el jar hace `if (isInLava()) hurt(null, 10)` en cada `Mob.tick`, y el port solo cambiaba la niebla. | `tmp/audita/srcD-c0.25_05_st/com/mojang/minecraft/mob/Mob.java:105-106`; port `src/legacy/juego.rs:3512-3534` | bug | alta | arreglado |
| 0.24–0.27 | Daño de caída del jugador con `floor` en vez de `ceil`: una caída de 3,5 bloques no quitaba nada y el resto quitaba uno de menos. Los mobs sí usaban `ceil`. | `Mob.java:347-348` (`(int)Math.ceil(f2 - 3.0f)`); port `src/legacy/juego.rs:3489-3508` | bug | media | arreglado |
| 0.24–0.27 | El tronco suelta siempre 3 tablones; el jar da `nextInt(3) + 3`, o sea 3–5. | `tmp/audita/srcD-c0.25_05_st/.../level/tile/d.java:15-21`; port `src/legacy/juego.rs:4629-4647` | bug | media | arreglado |
| 0.24–0.27 | Las hojas no sueltan nada; el jar suelta **un arbusto** con 1/6 en 0.24 y 1/10 desde 0.25. | `srcD-c0.24_st_03/.../level/tile/e.java:15-24` (1/6); `srcD-c0.25_05_st/.../level/tile/e.java:15-22` (1/10); port `src/legacy/juego.rs:4629-4647` | bug | media | arreglado |
| 0.24 | El cerdo suelta 1–2 setas al morir; en 0.24_03 moría sin drop (las setas entran en 0.25). | `srcD-c0.24_st_03/.../mob/Pig.java:22-27`; `srcD-c0.25_05_st/.../mob/Pig.java:23-32`; port `src/legacy/juego.rs:4201-4215` | bug | baja | arreglado |
| 0.24 | El esqueleto dispara flechas; en 0.24 no existe `Skeleton$1` ni `shootArrow`: es un zombi con otra piel. | `srcD-c0.24_st_03/.../mob/Skeleton.java` (sin IA propia); `srcD-c0.25_05_st/.../mob/Skeleton$1.java:21-24`; port `src/legacy/juego.rs:6567-6572` | bug | media | arreglado |
| 0.24 | El creeper explota y se autodaña 6; en 0.24 `Creeper.die` solo da puntos y no hay explosión ni autogolpe. | `srcD-c0.24_st_03/.../mob/Creeper.java:30-36` frente a `srcD-c0.25_05_st/.../mob/Creeper$1.java:28-41`; port `src/legacy/juego.rs:4225-4240`, `6610-6613` | bug | media | arreglado |
| 0.24 | Los mobs enganchan al jugador a 16 bloques; la IA de 0.24 (`mob/a/c.a`) usa 8 (`f2*f2 < 64`) y 0.25 sube a 16. | `srcD-c0.24_st_03/.../mob/a/c.java:90`; `srcD-c0.25_05_st/.../mob/ai/BasicAttackAI.java:36-40`; port `src/legacy/juego.rs:6535-6543` | bug | media | arreglado |
| 0.25, 0.26, 0.27 | Las flechas del esqueleto: el jar crea 4–9 entidades `Arrow` con el jugador como dueño, que caen y se recogen; el port suma el número al contador y solo dibuja partículas. | `srcD-c0.25_05_st/.../mob/Skeleton.java:36-44`; port `src/legacy/juego.rs:4232-4249` | paridad | media | anotado (decisión) |
| 0.24–0.27 | Guardado: el jar escribe versión 2 (objeto `Level` serializado con bloques, spawn y entidades) y sabe leer v1 y v2; el port escribe v1 y no lee v2, así que un mundo guardado en el jar no se abre. | `srcD-c0.25_05_st/.../level/a.java:150-217`; port `src/legacy/level.rs:1423-1470` | paridad | media | anotado (ver eras B y C) |
| 0.24 | Daño cuerpo a cuerpo de la IA: el jar usa `rand(4)+rand(4)+1`; el port usa la fórmula de 0.25 `((r+r)/2)*damage+1` con daño 6. El rango es el mismo (1–7) pero la distribución no. | `srcD-c0.24_st_03/.../mob/a/c.java:108`; port `src/legacy/juego.rs:6563-6566` | paridad | baja | anotado |
| 0.24–0.27 | El zombi del jar lleva casco y armadura aleatorios (20 % cada uno, capa de gorro y `/armor/plate.png`); el port no los pinta. | `srcD-c0.25_05_st/.../mob/HumanoidMob.java:18-19,33-70` | paridad | baja | anotado (decisión) |
| 0.24–0.27 | Ventana fija 854x480; el jar es un applet y toma el tamaño del canvas, que no queda en el jar. | `srcD-c0.25_05_st/.../MinecraftApplet.java`; port `preparar_014` | paridad | baja | anotado (ver era B) |
| 0.24 base, 0.25 base, 0.26 | Sin jar en el equipo: no verificables. El port les da el comportamiento de `0.24_ST_03` / `0.25_05` / el intermedio. | `%APPDATA%\.minecraft\versions`; `src/bin/classic024.rs`, `classic025.rs`, `classic026.rs` | paridad | baja | anotado (no verificable) |

## Comprobado sin hallazgo

- **Invulnerabilidad y empuje.** `invulnerableDuration = 30`, la primera mitad
  solo deja pasar el daño si quita más vida que la ya perdida (`lastHealth`),
  `hurtTime`/`hurtDuration` 10 y empuje de 0,4 con el salto limitado a 0,4
  (`Mob.java:270-327`); el port aplica lo mismo en `dano_jugador_desde` y en
  `Zombie::hurt`.
- **Muerte.** `deathTime > 20` retira al mob; el jugador cambia a la pantalla
  "Game over!" con `Score:` y los botones "Generate new level..." y
  "Load level.." (`c/p.java:15-47`), que el port pinta en texto.
- **Ahogo.** 300 ticks de aire y después `hurt(null, 2)` por tick, con el bloque
  a 0,12 sobre los pies (`Mob.java:99-106`, `Entity.java:234-240`). El port lo
  hace igual para jugador y mobs.
- **Caída de los mobs.** `causeFallDamage` con `ceil(distancia - 3)` y el agua
  que borra `fallDistance`; el port ya lo tenía en `tick_survival`.
- **Quemarse mobs.** `tick_survival` ya aplica `hurt(10)` en la lava y `hurt(2)`
  al agotarse el aire; faltaba solo el jugador.
- **Aparición.** `maybeSpawnMobs` elige 4 tipos en 0.24/0.25 y 5 en 0.27 (la
  araña), descarta sólidos, líquidos y luz, prueba 3x3 pasos y exige 16 bloques
  al jugador; el tope es `n*20` y 256 entidades. El port conserva el orden del
  `Random`, los dos `nextInt(1)` y el 16 % periódico.
- **Desaparición.** 600 ticks sin acción y 1 de cada 800 si el jugador está a
  más de 32 bloques (`BasicAI.java:31-41`); también en el port.
- **Creeper desde 0.25.** Radio 4, drops al 0,3, daño `(1-d/4)*15+1`, 500
  partículas y autodaño de 6 al atacar.
- **Esqueleto desde 0.25.** Una flecha cada 30 ticks con ±22,5° y +10..−35°,
  velocidad 1,0 y daño 3; el port ya lo hace.
- **Puntos.** 0.24/0.25: zombi 100, esqueleto 100, creeper 250, cerdo 10;
  0.27: 80/120/200 y araña 105 (`Zombie.die`, `Skeleton` hereda, `Creeper.die`,
  `Pig.die`, `Spider.java:21`). Coincide.
- **Drops de bloque.** `Tile.e` suelta `Tile.f()` copias de `Tile.g()` con
  probabilidad 1,0; el agua y la lava dan 0; el césped da tierra (su `g()`
  delega en la tierra) y la TNT de 0.27 no da nada y enciende `PrimedTnt`.
- **Ítems de esta era.** No hay plumas, pólvora, hilo, cuero ni hierro como
  objeto: el inventario solo guarda bloques y flechas (`player/Inventory.java`,
  `item/` solo tiene `Arrow`, `Item`, `Sign` y `TakeEntityAnim`).
- **Mundo de 0.27.** Hierro (42), losas (43/44), ladrillos (45), TNT (46),
  librería (47) y adoquín con musgo (48); no hay obsidiana en 0.24–0.27. El
  port ya los tiene, con lluvia y partículas.
- **HUD.** Corazones y burbujas de `gui/icons.png` con parpadeo por
  `invulnerableTime/3%2`, barra de `gui/gui.png`, `Score:` y `Arrows:`
  (`c/l.java`); el port los saca del jar de cada build.
- **Arranque oculto.** Humo de 0.24 (jar `c0.24_st_03`) y 0.25 (jar
  `c0.25_05_st`) sin pánicos: `SMOKE OK lit=18432 fog=256` y
  `SMOKE OK lit=18864 fog=256`.

## Resumen

- Hallazgos: 14. Por tipo: 8 bug, 6 paridad. Por gravedad: 1 alta, 7 media,
  6 baja.
- Arreglados (8, todos con evidencia del jar): lava en el jugador, caída con
  `ceil`, tronco 3–5 tablones, hojas con arbusto (1/6 y 1/10), cerdo sin drop
  en 0.24, esqueleto que no dispara en 0.24, creeper que no explota en 0.24 y
  radio de enganche de 8 en 0.24. Pruebas nuevas: `la_lava_quita_diez_de_vida_al_jugador`,
  `la_caida_usa_ceil_como_cause_fall_damage` y el test de drops actualizado a
  `Tile.f()`/`Tile.g()`; `cargo test --lib` 132 en verde.
- Anotado: flechas del esqueleto como entidades, guardado v2, daño de 0.24,
  casco/armadura del zombi, ventana fija y las builds sin jar.
- Decisiones para Dani: (1) hacer que las flechas del esqueleto caigan como
  objeto recogible; (2) leer el `level.dat` v2 de esta era; (3) casco y
  armadura aleatorios del zombi; (4) daño exacto de la IA de 0.24. Las siete de
  la era C (índigo, v2, ids, Select block, ritmo de lava, altura 0,9, música)
  siguen abiertas y no se tocaron.
