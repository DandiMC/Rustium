# Rustium 0.25 frente al jar real: análisis profundo

**Fecha:** 29-11-2026. **Referencia:** `c0.25_05_st.jar` real (el que tiene instalado el usuario en
`%APPDATA%\.minecraft\versions\c0.25_05_st`), descompilado con CFR en `tmp/jar025_src/` (el limpio; `tmp/src025/` está parcheado con `SpawnFix`).
**Port:** `master` @ `059276f`, `src/entity.rs` y `src/legacy/juego.rs`.

Este documento responde a una pregunta concreta: *¿el port de 0.25 se parece al original o es una
reinterpretación?* La respuesta corta es que el **mundo, los bloques, las pieles y el HUD de texto sí
salen del jar**, pero **la IA, la física de los mobs, el modelo/anclaje de creeper y cerdo, la
animación, los sonidos, los corazones/barra/cruz y el bloque en la mano son del port**, y
varios de ellos no se parecían al original. De ahí la sensación de "Minecraft chino".

> **Nota:** esta introducción y la tabla conservan la foto de la primera auditoría. Las secciones
> 10–12 registran los arreglos posteriores (IA, HUD, modelos, spawner, cielo, daño); donde la tabla
> dice "Falta" o "Inventado", vale la sección final.

Cada afirmación lleva `archivo:línea` del lado del jar (`tmp/jar025_src/com/mojang/minecraft/...`) y del
port. Las líneas del jar descompilado son las de CFR, que a veces inventa variables sin inicializar
(`if (f2 < 1024.0f)` donde el original compara distancias al cuadrado); se cita el efecto, no la
variable.

---

## 1. Resumen: qué está igual, qué está aproximado y qué está inventado

| Pieza | Estado | Evidencia |
|---|---|---|
| `terrain.png`, `clouds.png`, `default.gif`, `char.png`, `mob/*.png`, `gui/*`, `item/*` | **Igual** (se leen del jar de la versión) | `render.rs:3914` `cargar_png_del_jar`, `juego.rs:1844-1885` |
| Mundo, generación, tiles, flores/setas | **Igual / aproximado** (ya documentado) | `docs/VERIFICACION.md` |
| HUD de texto: título, `Score:` arriba a la derecha, `Arrows:` en `centro+8`, `y=207` | **Igual** | `c/l.java:136-142` ↔ `juego.rs:1109,1179,1186` |
| Barra rápida (posición 182×22, iconos 3D en las casillas) | **Igual** desde el paso 2: `gui.png` (0,0) 182×22 y la casilla elegida 24×22 desde (0,22) | `c/l.java:47,54-55,102-135` ↔ `render.rs:1145,3010-3040` |
| Corazones | **Igual** desde el paso 2: diez sprites de 9×9 de `icons.png` (16/25/52/61/70/79), con parpadeo por `invulnerableTime` y `lastHealth` | `c/l.java:56,62-89` ↔ `render.rs:1215` |
| Cruz de mira | **Igual** desde el paso 2: sprite `+` de 16×16 de `icons.png` | `c/l.java:57` ↔ `render.rs:2906-2920` |
| Bloque en primera persona ("mano") | **Inventado**: en el jar 0.25 no existe ninguna ruta que dibuje el bloque sostenido | `juego.rs:2869` + `render.rs:3048`; el jar no tiene código de mano |
| Física/IA de mobs | **Igual** desde el paso 6: `BasicAI`/`BasicAttackAI` y `Mob.travel` (0,1/0,02, ×0,91, ×0,98, −0,08, ×0,6 en suelo) | `mob/ai/*.java`, `Mob.java:129-217` ↔ `entity.rs:621` |
| Persecución y ataque | **Igual** desde el paso 6: objetivo a 16, golpe a 2,0 con `Level.clip`, `attackDelay = rand(20)+10`, daño `(r+r)/2·damage+1`, despawn 600/`nextInt(800)` a >32 | `BasicAttackAI.java:27-90` ↔ `juego.rs:2555-2650`, `juego.rs:1435` |
| Esqueletos | **Igual** desde el paso 7: 1 flecha de cada 30 ticks con ±22,5° y +10..−35°, velocidad 1,0, daño 3; al morir sueltan 4-9 flechas a 0,4 | `Skeleton.java:29-31`, `Skeleton$1.java:19-34` ↔ `juego.rs:1749`, `disparar_mob` |
| Creeper | **Igual** desde el paso 7: se autodaña 6 al atacar y explota al retirarse con radio 4, drops 0,3, daño `(1−d/4)·15+1` y 500 partículas gaussianas | `Level.java:860-892`, `Creeper$1.java:28-41` ↔ `juego.rs:1782` |
| Spawn de mobs | **Igual** desde el 04-12-2026: `maybeSpawnMobs` del jar limpio elige 4 tipos (5 en 0.27), descarta sólidos/líquidos/luz y prueba 3×3 pasos; el port conserva el orden del `Random`, incluidos los `nextInt(1)`, y el 16 % periódico | `Level.java:793-846`, `Level.java:333-348` ↔ `juego.rs::spawn_survival` |
| Modelo humanoide (zombi) | **Igual** en geometría; **mal** en escala y animación | `d/h.java:23-43` ↔ `entity.rs:428-450` |
| Modelo de esqueleto | **Igual** en geometría (2×12×2 en `(40,16)`/`(0,16)`) | `d/f.java:11-26` ↔ `entity.rs:442-456` |
| Modelo de creeper | **Igual** desde el paso 4: cabeza `(-4,-8,-4)`, cuerpo 0..12 en (16,16) y cuatro patas 4×6×4 en `(∓2,12,±4)` | `d/c.java:19-36` ↔ `entity.rs:474-487` |
| Modelo de cerdo | **Igual** desde el paso 4: hocico `(-4,-4,-8)` sobre `(0,12,-6)`, cuerpo 10×16×8 en (28,8) tumbado 90° y patas en `(∓3,18,7)` / `(∓3,18,-5)` | `d/k.java:18-36` ↔ `entity.rs:490-504` |
| Escala de todos los mobs | **Igual** desde el paso 4: 0,0625 fijo para todos y 0,1 extra de altura para el cerdo (`heightOffset` 1,72) | `Mob.java:221`, `Pig.java:19` ↔ `entity.rs:780-790` |
| Animación (balanceo, cabeza, ataque, daño, muerte) | **Igual**: `animStep` por distancia, `run`, `xRot`, pose de ataque `d/d`, inclinación por daño y caída de 20 ticks | `d/h.java:55-68`, `d/d.java:10-26`, `Mob.java:184-280` ↔ `entity.rs:546-620, 900-975` |
| Pieles de mobs | **Igual** (tira de 5 pieles del jar) | `juego.rs:1844-1885` |
| Armadura/casco aleatorio del zombi | **Falta** | `HumanoidMob.java:18-19,33-70` |
| Pulso de brillo del creeper | **Igual** desde el 03-12-2026: `brillo_creeper` reproduce la fórmula y el pulso va por vértice (6.º float) hasta el shader, sin teñir el destello de daño | `Creeper.java:25-29` ↔ `entity.rs::brillo_creeper`, `render.rs` |
| Nubes | **Aproximado, casi igual**: mismo plano a `depth+2`, misma textura y mismo desplazamiento; el port las dibuja como un solo quad | `a/g.java:198-231` ↔ `render.rs:2854-2872` |
| Cielo | **Mal por un canal**: `#7FCCFF` vs `#99CCFF` | `Level.java:72-79` ↔ `render.rs:3112,3154` |
| Sonidos | **Inventado**: tonos sintéticos al poner/romper/golpear/disparar; **faltan los pasos**, que son los únicos sonidos de juego de 0.25 | `Tile$SoundType.java`, `Entity.java:203-212` ↔ `juego.rs:368-434` |
| Daño al jugador (invulnerabilidad, empuje, inclinación) | **Falta**: el port resta salud y nada más | `Mob.java:298-327` ↔ `juego.rs:1453-1463` |
| Pantalla de muerte | **Distinta**: el original cambia a "Game over!" con `Score:` y botones; el port escribe texto en el HUD | `c/p.java:39-47` ↔ `juego.rs:1113` |

---

## 2. IA: el original no es "Steve que pasea"

### 2.1 Movimiento (`BasicAI`)

`BasicAI.tick` (`mob/ai/BasicAI.java:28-79`):

- Cada tick: `xxa *= 0.98`, `yya *= 0.98`, `yRotA *= 0.9` (líneas 67-69) y `mob.travel(xxa, yya)` (70).
- `update()` (81-101): con **7 %** de probabilidad elige `xxa = (rand-0.5)*runSpeed` y `yya = rand*runSpeed`;
  con **1 %** salta; con **4 %** `yRotA = (rand-0.5)*60`; luego `yRot += yRotA` (90) y
  `xRot = defaultLookAngle` (91).
- Con objetivo (`attackTarget != null`): `yya = runSpeed` **todos los ticks** (92-94) y salta al 4 %.
  Es decir: el mob camina a tope hacia donde mira, con bandazos laterales aleatorios.
- En agua o lava: salta con probabilidad 0,8 (96-100). Salto real `yd = 0.42` (63-65).
- `travel` (`Mob.java:354-392`): aceleración 0,1 en suelo y 0,02 en aire (381), `xd/zd *= 0.91`,
  `yd *= 0.98`, `yd -= 0.08` (383-386) y, solo en suelo, `xd/zd *= 0.6` (387-391). En agua `*0.8` y
  `-0.02`; en lava `*0.5` y `-0.02`, con salto de 0,3 al chocar (355-379).
- `runSpeed`: zombi 1,0 (`Zombie.java:22`), esqueleto 0,3 (`Skeleton.java:21`), creeper y cerdo 0,7
  (el valor por defecto de `BasicAI.java:24`; el cerdo no lo cambia).
- Despawn: a los 600 ticks sin acción, 1 de cada 800 ticks, si el jugador está a más de 32 bloques
  (`BasicAI.java:31-41`).

El port (`entity.rs:496-540`) hace otra cosa: `rot += rot_a`, `rot_a *= 0.99`,
`rot_a += (rand-rand)*rand*rand*0.08`, salto 0,5 con **8 %**, aceleración 0,1, gravedad 0,08 y roce
0,7 (`Fisica::ZOMBI_LEGACY`, `entity.rs:317-326`). Ese bloque de números **no sale de 0.25**: es la
física de `rd-132328` retocada a ojo (el comentario de `entity.rs:301-302` ya lo insinúa), y no
incluye despawn, agua, lava, empuje entre mobs ni el giro de 4 % con decaimiento 0,9.

### 2.2 Ataque (`BasicAttackAI`)

- Objetivo: el jugador, si está a menos de **16 bloques** (`BasicAttackAI.java:29-43`); se pierde si
  se aleja a más de 32 y con 1 % por tick (51-53).
- Mira al objetivo: `yRot` con `atan2` y `xRot` con la altura (57-58).
- Ataca si está a **menos de 2,0** y `attackDelay == 0` (59-62), y solo con línea de visión
  (`level.clip`, 67-69).
- Daño: `((rand+rand)/2)*damage + 1`. Con el `damage = 6` por defecto: **1 a 7**, centrado en 4.
  `attackDelay = rand(20)+10` ticks, o sea **0,5–1,5 s**, y `attackTime = 5` (70-72).
- Al recibir daño (incluida una flecha, cuyo dueño se resuelve) el atacante se vuelve objetivo
  (78-86). Esto es lo que hace que los mobs se peleen entre ellos.

El port (`juego.rs:2429-2495`) usa: persecución si la distancia es menor que **20** (0.25) o **14**
(0.24); ataque a **2,2**; daño `1 + rand*6`; recarga fija de **1,0 s**; sin comprobación de pared y sin
estado de objetivo (persigue siempre, no cambia de objetivo al recibir daño). Además añade una regla
que no existe: los monstruos a más de 20 bloques pierden 1 de salud con 0,2 % por tick
(`juego.rs:2465-2472`).

### 2.3 Esqueletos: el error más visible

`Skeleton$1.java:19-24`: si tiene objetivo, **1 de cada 30 ticks** (≈1,5 s) llama a `shootArrow`.
`Skeleton.java:26-28`: la flecha sale con `yRot + 180 + (rand*45 - 22.5)` y
`xRot - (rand*45 - 10)`, o sea **±22,5° en horizontal y entre +10° y −35° en vertical**, con
velocidad 1,0 y daño 3 (`item/Arrow.java:36-60`).

El port (`juego.rs:1544-1563`) calcula el vector **exacto** desde el esqueleto hasta la cámara del
jugador, sin dispersión, a velocidad 0,75, y dispara cada 1,1 s si el jugador está a más de 3 bloques
(`juego.rs:2453-2457`). Resultado: esqueletos francotiradores que aciertan siempre, cuando el original
fallaba la mayoría de los tiros. Es una de las cosas que más "no se sienten Minecraft".

### 2.4 Creeper

`Creeper$1.java:28-41`: al desaparecer explota con radio **4**, rompe bloques con probabilidad de
drop 0,3 (`Level.java:877-879`), daña a todo lo que esté dentro con `(1 - d/4)*15 + 1` (883-891) y
emite **500** partículas. Además `Creeper.java:25-29` hace que su brillo pulse con la salud perdida.

El port (`juego.rs:1638-1672`): radio 4, drops 0,3, daño `(1-d/4)*15+1`, 500 partículas y, desde
el 03-12-2026, el pulso de brillo (`entity.rs::brillo_creeper`). Explota solo cuando lo matan, no al
desaparecer.

---

## 3. Spawn: el jar sí genera mobs (la copia `tmp/src025` estaba parcheada)

La versión anterior de este documento decía que `maybeSpawnMobs` era un stub y que el jar no
generaba ningún mob. Eso venía de `tmp/src025/`, una descompilación **parcheada** con `SpawnFix` y
un `maybeSpawnMobs` vacío. El jar limpio está en `tmp/jar025_src/`: el método es
`Level.maybeSpawnMobs$583659a3` (`Level.java:793-846`) y **sí crea mobs**.

- `level/a/a.java:213-218` imprime `"Spawning.."` y llama con `width*height*depth/800` intentos
  (5242 en 256×256×64) usando el punto de aparición como referencia.
- `Level.tick` (`Level.java:333-348`) tira `nextInt(100) < width*height*depth/64³` (16 % en ese
  mundo); si sale, cuenta los `Mob` y, con menos de `n*20` (320), llama al spawner con `n` intentos.
- Cada intento elige **4 tipos** (`nextInt(4)`: zombi, esqueleto, cerdo, creeper; 0.27 añade la
  araña y usa `nextInt(5)`), una columna `nextInt(width)`, una altura
  `(int)(min(nextFloat, nextFloat) * depth)` y `nextInt(height)`. Descarta el punto si es sólido,
  líquido o si hay luz y `nextInt(5) != 0`.
- Desde ahí prueba 3 pasos aleatorios de 3 intentos cada uno: `nextInt(6)-nextInt(6)` en las dos
  horizontales y **dos `nextInt(1)`** en la vertical (consumen Random aunque siempre den 0). Exige
  suelo sólido, pies y cabeza libres, y 16 bloques de distancia al jugador (o al spawn).
- El port reproduce ese orden en `spawn_survival` y añade el spawner inicial en
  `sembrar_inicial_survival` y el periódico en `intentar_spawn_survival`. Ya no hay corona de seis
  mobs ni siembra al cargar un `level.dat`: solo se siembra al generar el mundo, como `Level.a`.

---

## 4. Modelos, escala y anclaje

### 4.1 Escala

`Mob.java:221`: `f10 = 0.0625f`, igual para todos los mobs, y `Mob.java:223` traslada a
`(x, y - heightOffset, z)` con `heightOffset` = 1,62 (zombi, esqueleto, creeper) o 1,72 (cerdo,
`Pig.java:18`). Luego `translate(0, yy, 0)` con `yy = -|cos(animStep*0.6662)|*5*run - 23`
(`Mob.java:222,250`).

El port usa `size = 0.058333334 * escala` con escala 1,0 / 1,05 / 0,7
(`entity.rs:415-427,578`). Consecuencias medibles:

| Mob | Original | Port | Diferencia |
|---|---|---|---|
| Zombi / esqueleto | 0,0625 | 0,05833 | **6,7 % más pequeño** |
| Creeper | 0,0625 | 0,06125 | 2 % más pequeño |
| Cerdo | 0,0625 | 0,04083 | **35 % más pequeño** |

No hay ninguna escala por tipo en 0.25: el cerdo es más grande porque su modelo es más grande, no al
revés.

### 4.2 Creeper

`d/c.java:19-36`: cabeza 8³ en `(-4,-8,-4)` (de y −8 a 0), cuerpo 8×12×4 en `(16,16)` de y 0 a 12,
cuatro patas 4×6×4 en `(0,16)` ancladas en `(±2, 12, ±4)`. Hay un quinto cubo (cabeza extra de
`(32,0)`, +0,5 de grosor) que **no se dibuja** nunca.

`entity.rs:458-471` pone la cabeza de y −2 a 6 y el cuerpo de 6 a 18, y las patas en `(±3, 18, ±3)`.
Todo el cuerpo está **6 px más arriba** y las patas 6 px más abajo que en el original (y en x/z
distintos): con escala 0,0625 son 0,375 bloques de desfase. En pantalla, el creeper parece flotar y
tener las patas despegadas.

### 4.3 Cerdo

`d/k.java:18-36`: cabeza 8³ en `(-4,-4,-8)+(0,12,-6)`; cuerpo 10×16×8 en `(-5,-10,-7)+(0,11,2)`
girado 90° en x; patas en `(±3,18,7)` y `(±3,18,-5)`. El port (`entity.rs:474-491`) acierta el trozo
de piel `(28,8)` y el giro, pero usa cabeza `(-4,-4,-4)+(0,10,-8)`, cuerpo `(-5,-8,-4)+(0,14,0)` y
patas `(±3,18,±6)`: el hocico queda 2 px bajo y el cuerpo 2 px alto y 4 px desplazado.

### 4.4 Humanoide y esqueleto

`d/h.java:23-43` y `d/f.java:11-26` coinciden con el port (cabeza 8³, cuerpo 8×12×4, brazos
4×12×4 en `(40,16)`, piernas en `(0,16)`; esqueleto con brazos y piernas 2×12×2). Ahí el port está
bien. Lo que falta es el **casco y la armadura aleatorios** del zombi (`HumanoidMob.java:18-19`,
20 % cada uno; capa de gorro 33-41; placa con `/armor/plate.png`, 42-70), que en el original hacen que
un 20 % de los zombis no sea un calco.

---

## 5. Animación y respuesta al daño

`Mob.render` (`Mob.java:184-280`) pasa al modelo `(animStep, run, tickCount, yRot, xRot, 0.0625)`:

- `animStep` avanza con la **distancia recorrida** (no con el reloj) y `run` es la velocidad suavizada.
  El balanceo vertical es `-|cos(animStep*0.6662)|*5*run - 23` (222) y los brazos/piernas usan
  `animStep` y `run` (`d/h.java:58-63`).
- El balanceo de brazos en reposo usa `tickCount` (`d/h.java:64-67`).
- La cabeza usa `yRot`/`xRot`; `xRot = defaultLookAngle` deja al zombi mirando **30° al suelo**
  (`Zombie.java:21`) y al creeper 45° (`Creeper.java:21`).
- Al recibir daño se inclina (`hurtDir`, `hurtTime`, 224-247), al morir **se cae durante 20 ticks**
  (235-239, `Mob.java:45-51`) y parpadea con alfa 0,75 (263-271).
- El zombi tiene pose de ataque: brazos al frente y piernas abiertas cuando `attackTime > 0`
  (`d/d.java:10-26`, con `attackTime/5` en `Mob.java:259`).

El port ya sigue esa animación (`entity.rs:546-620`): `animStep` avanza con la distancia, `run`
suaviza la amplitud, el balanceo usa `-|cos|*5*run - 23`, la cabeza `yRot`/`xRot` con el ángulo por
mob (30/45) y el zombi tiene la pose de ataque de `d/d`. Desde el 01-12-2026 también aplica
`hurtDir`/`hurtTime` y la caída de 20 ticks al morir (`entity.rs:900-975`). Lo que queda del humanoide
es la capa inflada del pelo/sombrero y el casco/armadura de `HumanoidMob`.

---

## 6. Texturas de interfaz: corazones, barra y cruz

El jar las tiene todas en `gui/icons.png` y `gui/gui.png` (verificadas extrayéndolas):

- Cruz: sprite `+` de 16×16 en `icons.png (0,0)`, dibujado en `c/l.java:57`.
- Corazones: contenedor `(16,0)`, corazón lleno `(52,0)`, medio `(61,0)`, destello `(70,0)/(79,0)`
  (`c/l.java:62-89`); burbujas de aire en `(16,18)/(25,18)` (90-100).
- Barra rápida: panel de 182×22 de `gui.png` en `c/l.java:47,54-55`, con el marco de selección
  `(0,22,24,22)`; los objetos son cubos 3D de `terrain.png` (102-135).

El port dibuja:

- **Corazones con una máscara de texto de 9×9** inventada (`render.rs:1163-1200`), con colores fijos
  `[1,0,0]` y `[0.2,0.2,0.2]` en vez de muestrear `icons.png`.
- **Barra rápida con rectángulos planos** de color `[0.13,0.125,0.02,0.73]` (`render.rs:2953-2985`),
  no con el panel de `gui.png`.
- **Cruz con dos barras de 9×1** (`render.rs:933`), no con el sprite de 16×16.
- **Un bloque flotando en primera persona** (`juego.rs:2869`, `render.rs:3048`), que **0.25 no tiene**:
  el jar no dibuja mano ni bloque sostenido en ninguna ruta.

Estas cuatro cosas son las que más "móvil chino" hacen parecer al HUD: el resto del HUD (fuente,
título, `Score`, `Arrows`) sí es fiel.

---

## 7. Nubes y cielo

`a/g.java:198-231`: `clouds.png`, plano a `depth + 2`, celdas de 512, UV `x/2048` con desplazamiento
`(frames + parcial) * 0.03/2048`, color `cloudColor` (0xFFFFFF) sin teñir. `a/g.java:233-245`: cielo
`skyColor` (0x99CCFF) a `depth + 10`.

El port (`render.rs:2854-2872`) hace lo mismo con un solo quad: misma altura (`h + 2`), misma textura,
mismo `scroll = t*0.03/2048`, `shade = 1.0`. **Las nubes están bien**; lo que está mal es el color de
fondo: `render.rs:3112,3154` usa `[0.5, 0.8, 1.0]` = **#7FCCFF**, cuando el original es **#99CCFF**
(canal rojo 0,6). Se nota sobre todo en el horizonte.

---

## 8. Sonidos

El jar de 0.25 **no trae ni un `.ogg`** y su código solo reproduce:

- **Pasos**: `Entity.java:203-212`, `"step." + SoundType.name`, volumen `getVolume()*0.75`, tono
  `getPitch()`, cada ~1,67 bloques (`walkDist += dist*0.6`, `nextStep`). Los tipos y curvas están en
  `Tile$SoundType.java:9-15,33-39`: grass (0,6 / 1,0), cloth (0,7 / 1,2), gravel (1,0 / 1,0),
  stone (1,0 / 1,0), metal (1,0 / 2,0), wood (1,0 / 1,0), cada uno con volumen
  `v/(rand*0.4+1)*0.5` y tono `p/(rand*0.2+0.9)`.
- `playSound` solo suena si hay renderer y a menos de 32 bloques (`Level.java:765-787`).
- La música y los samples de paso se descargan de `minecraft.net/resources/` (`c.java:36-74`).

El port (`juego.rs:368-434`) sintetiza un tono de 520 Hz de 45 ms para **colocar** y ruido de 180 Hz
de 70 ms para **romper**, y los llama en seis sitios: colocar (1541, 1691, 1701), romper (1613, 1725,
2462), además de golpear a un mob (1613 vía `golpear_mob`) y **disparar una flecha** (1541). No hay
pasos. O sea: el port inventa sonidos donde el original calla, y calla donde el original suena.

Arreglo mínimo honesto: quitar los sonidos de colocar/romper/golpear/disparar en 0.24/0.25 y añadir
pasos con la tabla de `SoundType`, o no reproducir nada (el original sin `resources/` tampoco suena).

---

## 9. Jugador, daño y muerte

- Clic sobre un mob a distancia de golpe: `hurt(jugador, 4)` (`l.java:885-891`). El port: 4
  (`juego.rs:1609`). **Igual.**
- Flecha del jugador con Tab: velocidad **1,2**, daño 7 (`l.java:1213-1214`, `Arrow.java:41-46`);
  máximo 20 flechas (`Player.java:24,31`). El port: velocidad **1,1** (`juego.rs:1536-1543`).
- Al recibir daño, el jugador de 0.25 tiene **10 ticks de invulnerabilidad**, empuje de 0,4 y
  `hurtDir` (`Mob.java:298-327`), y la vista se inclina. El port resta salud y nada más
  (`juego.rs:1453-1463`): se puede recibir daño de varios mobs en el mismo tick y no hay empuje.
- Al morir, 0.25 cambia a la pantalla "Game over!" con `Score:` y botones (`c/p.java:39-47`); el port
  deja el HUD y escribe "Has muerto. R para reiniciar." (`juego.rs:1113`).

---

## 10. Lista de arreglos, por impacto visual

1. **Sonidos (30 min).** Quitar los 6 usos de `sonar_colocar`/`sonar_romper` en 0.24/0.25 y añadir
   pasos con la tabla de `SoundType` y `walkDist` en `juego.rs` (pasos del jugador y de los mobs).
2. **Corazones, barra y cruz desde `gui.png`/`icons.png` (1–2 h).** Sustituir la máscara de
   `render.rs:1163-1200`, el fondo plano de `2953-2985` y las barras de `933` por quads con la UV del
   jar (`c/l.java:47-100`). Es lo que más cambia la "cara" del juego.
3. **Quitar el bloque en la mano (5 min).** `juego.rs:2869` no debe activarse en 0.24/0.25: no existe
   en el original.
4. **Escala y anclaje (1 h).** `entity.rs:415-427`: `size = 0.0625`, sin escala por tipo; creeper,
   cerdo y patas con las coordenadas de `d/c.java`/`d/k.java`; `heightOffset` por mob (1,62 / 1,72).
5. **Animación (2–3 h).** `animStep` por distancia (`walkDist*3`), `run` suavizado, `xRot =
   defaultLookAngle` (30/45), pose de ataque del zombi (`d/d.java`), inclinación por daño y caída de
   20 ticks con parpadeo.
6. **IA (3–4 h).** Portar `BasicAI`/`BasicAttackAI` tal cual: 7 %/1 %/4 %, `yRotA` ±30 con ×0,9,
   `yd = 0.42`, `travel` con 0,91/0,98/−0,08/0,6 y agua/lava; objetivo a 16 bloques, ataque a 2,0 con
   línea de visión, `rand(20)+10` de recarga, daño 1–7, retarget al recibir daño y despawn 600/800.
7. **Creeper (30 min).** Radio 4, drops de bloque al 0,3, daño `(1-d/4)*15+1`, 500 partículas, pulso
   de brillo.
8. **Esqueletos (30 min).** Dispersión ±22,5° / +10..−35°, cada 30 ticks, velocidad 1,0; quitar el
   apuntado perfecto.
9. **Spawn (decisión).** Dejar 0 mobs (fiel a este jar) o documentar la corona de 6 como añadido; hoy
   no está documentado como tal.
10. **Cielo (1 línea).** `#99CCFF` (0,6 / 0,8 / 1,0) en `render.rs:3112,3154`.
11. **Daño del jugador (1 h).** Invulnerabilidad de 10 ticks, empuje 0,4, inclinación, y pantalla de
    "Game over!".

---

## 10. Estado tras ejecutar los pasos (29-11-2026)

Los ocho pasos se aplicaron en el orden acordado, a petición explícita del usuario. Solo se toca la
ruta de 0.24/0.25: las preclásicas (`rd-132328` y anteriores) siguen usando `tick_con` y
`vertices_at` sin cambios.

| Paso | Qué quedó en el código |
|---|---|
| 1. Sonidos | Los 6 call sites de `sonar_*` van guardados con `!es_supervivencia(version)`: el jar de este build no trae samples, así que el fiel es el silencio. |
| 2. HUD | `render.rs` carga `gui/gui.png` y `gui/icons.png` con `cargar_png_del_jar("gui/gui.png")` y los dibuja con el pipeline de texto y UV reales: barra 182×22, casilla 24×22 desde (0,22), cruz de 16×16, corazones de 9×9 con parpadeo (`invulnerableTime/3%2`) y `lastHealth`. El temblor con salud ≤ 4 usa `java.util.Random` con semilla `tick*312871`. Sin PNG, cae al HUD plano anterior. |
| 3. Mano | `r.mano_bloque = None` siempre: el jar solo llama a `drawGui`. |
| 4. Escala y cajas | `vertices_survival` usa `0.0625` fijo (`Mob.java:221`); creeper y cerdo con las cajas de `d/c` y `d/k`; el cerdo sube 0,1 por su `heightOffset` 1,72. |
| 5. Animación | `tick_survival` replica `Mob.tick`: `animStep = dist*3`, `run` con 0,3, `yBodyRot` con 0,1 y clamp ±75, giro 180−yBodyRot, bob `−|cos(anim*0.6662)|·5·run−23` y pose `d/d` con `attackTime/5` (brazos al frente con guiño lateral). |
| 6. IA | `BasicAI` completo en el bucle de mobs: 7 % avance/lateral, 1 % salto (`zd = 0.42`), 4 % `yRotA = (rand−0.5)*60` con ×0,9, agua/lava 80 %; objetivo a 16, ataque a 2,0 con línea de visión por muestreo (`hay_linea_de_vista`), `attackDelay = rand(20)+10`, daño `(r+r)/2·damage+1`, despawn 600/`nextInt(800)` a >32, y `Mob.travel` con 0,1/0,02, ×0,91, ×0,98, −0,08 y ×0,6 en suelo. |
| 7. Creeper y esqueletos | El creeper se autodaña 6 al atacar (`Creeper$1.attack`) y explota al retirarse: radio 4, drops 0,3, daño `(1−d/4)·15+1`, 500 partículas `nextGaussian`, y también daña a los mobs del radio. El esqueleto dispara 1 de cada 30 ticks con ±22,5° y +10..−35°, velocidad 1,0, daño 3; al morir suelta 4-9 flechas a 0,4. La flecha del jugador va a 1,2 y daño 7. |
| 8. Cielo y daño | `Level.skyColor` (`0x99CCFF` = 0,6/0,8/1,0) solo en 0.24/0.25; `Mob.hurt` en el jugador: 30 ticks de invulnerabilidad, `lastHealth`, empuje de 0,4 con el salto limitado a 0,4, y pantalla "Game over!" + `Score:` sobre el velo oscuro. |

Verificación: `cargo build --release --bin classic025 --bin classic024` en verde, `cargo test --bin
classic025` con 106 pruebas en verde (04-12-2026), y arranque smoke de ambos binarios (`SMOKE OK
lit=… fog=256`) sin pánicos. No se revisó el resultado a ojo en pantalla ni se comparó píxel a píxel contra el jar en este
paso.

Pendiente y consciente: la cabeza/cuerpo del humanoide no lleva la capa de pelo/sombrero inflada al
0,5 de `d/h`, y el jugador no tiene la animación de caída de 20 ticks al morir. El spawner ya es el
del jar (4 tipos y el 16 % periódico); la corona de seis mobs ya no existe.

---

## 11. Auditoría del 01-12-2026

Pasada de verificación sobre el código ya cerrado, con el jar `c0.25_05_st` descompilado.

| Punto | Comprobación | Resultado |
|---|---|---|
| Crash de wgpu | El error llegaba al dibujar partículas de fondo tras los mobs con niebla: el pipeline volvía al del terreno pero el bind group 0 seguía siendo `model fog bg`. Ahora se restaura `fog_bg` justo después del dibujo de los modelos. | Corregido; humo de `classic025` (`SMOKE OK lit=1368 fog=256`) sin pánicos. |
| Esqueletos negros | `MODEL_SHADER` no tenía corte de alfa. En `mob/skeleton.png` el cuerpo tiene **63 de 96 texeles transparentes**, que salían negros. | `if (c.a < 0.5) { discard; }` en el shader de modelos. |
| Cielo | `Level.skyColor` de 0.24/0.25 es `0x99CCFF` (0,6/0,8/1,0); `juego.rs` ya lo aplica solo a la familia Survival. | Igual, sin cambios. |
| Minado | `com/mojang/minecraft/e/b.class` (SurvivalMode): `g = tile.h()`, un tick por clic mantenido, rompe en `f == g + 1` y deja `h = 5`; la grieta es `(f + parcial - 1)/g`. | El port hace lo mismo (`avanzar_romper`, `grieta_textura`). |
| Alcance y ataque | `BasicAttackAI`: objetivo a 16, suelta a más de 32 con 1 %, golpe a menos de 2,0 con `level.clip`, recarga `rand(20)+10`, daño `(r+r)/2·damage+1`. | Igual desde el paso 6. |
| Sonidos | El jar no trae `.ogg`; el único sonido de juego son los pasos (`"step." + SoundType`), muestreados de `minecraft.net/resources`. Sin esos samples el original calla. | 0.24/0.25 quedan en silencio, que es lo fiel a un jar solo. |

Pendiente consciente, sin tocar en esta pasada: faltan el casco/armadura aleatorios del humanoide
con `/armor/plate.png`. El pulso de brillo del creeper ya está y el spawner ya no es un añadido:
es el `maybeSpawnMobs` del jar limpio.

## 12. Inclinación y caída: comprobación en pantalla (01-12-2026)

`RD_SMOKE_HERIDO` hiere a los cuatro mobs de la fila del arnés desde +X (la derecha de la cámara) y
`RD_SMOKE_HERIDO=muerto` los mata; `RD_SMOKE_CAPTURA=1` guarda el último frame. Resultado de la
captura con `RD_SMOKE_FRAMES=20`:

- El creeper, el zombi, el esqueleto y el cerdo caen **hacia la izquierda de la pantalla** (hacia
  −X), es decir, **alejándose del golpe**, que es lo que hace `Mob.render` al conjugar `Rz(-f)` con
  `Ry(hurtDir)`: el vértice de la cabeza se desplaza en el sentido opuesto al atacante.
- La orientación de cada mob (yaw −29,5°, −15,8° y +29,5° en la fila) no cambia el sentido de la
  caída, solo el eje: los cuatro van al mismo lado del mundo.
- Con `RD_SMOKE_HERIDO=herido` la inclinación es la de `hurtTime` (máx. 14° a los ~8 ticks) y el
  sentido coincide con el de la caída.

No está espejada: el port usa un `yaw` con el signo contrario al `yRot` del jar, así que su
`hurt_dir` sale negado respecto al del jar, y compensa conjugando con `Ry(+hd)` donde el jar usa
`Ry(-hd)`. Las dos negaciones se cancelan y la caída va al mismo lado. La comprobación se hizo con
el arnés y una cámara fija, no con entrada sintética.
