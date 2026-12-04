# Classic restantes: inventario y siguiente paso

**Fecha:** 04-12-2026. **Fuente:** los jars instalados en `%APPDATA%\.minecraft\versions`, el
código de `src/legacy/juego.rs` y la Minecraft Wiki (páginas de 0.26 y 0.27 SURVIVAL TEST y
`Missing_Java_Edition_versions`).

## 1. Lo que ya está

El motor cubre `c0.0.3a` y de `c0.0.9a` a `0.30`, más las seis preclásicas
(`rd-131655` … `rd-161348`) y las cuatro alpha privadas de 1.6. Son **48 builds**. Las Classic
marcadas **REC** se reconstruyeron desde la wiki porque su jar nunca se archivó.

## 2. Versiones sin jar

| Versión | Estado | Qué se puede hacer |
|---|---|---|
| `0.0.4a`–`0.0.8a` | **No son versiones**: la wiki las lista como números saltados (`Missing_Java_Edition_versions#Skipped_version_numbers`) y no tienen página ni cambios | Nada. «Notch likely skipped straight from 0.0.3a to 0.0.9a»; no hay prueba de que existieran, así que no hay nada que reconstruir |
| `0.0.26` / `0.26 SURVIVAL TEST` | **Perdida pero documentada**: página completa con Additions/Changes/Removals y el aviso «This version is currently lost» (cliente no archivado; circulan copias falsas) | Portada como **REC** sobre el motor de 0.27 (`classic026`). Usa el atlas, `rain.png` y `particles.png` del jar de 0.27, que es el único que conserva esos tiles |
| `0.0.2a` | Alpha privada del 16-05-2009, perdida | Fuera del bloque del port. La wiki solo documenta el número de versión, el contador de fps/chunks y el arreglo del ratón; no hay jar |

No hay jars instalados de `0.0.4a`–`0.0.8a` porque nunca se publicaron, ni de `0.0.26` porque su
cliente no se conserva. La diferencia con el punto anterior del plan: **0.26 sí se puede portar**
con base documental; los números saltados no.

## 3. Qué añadió la 0.26 y qué cambió la 0.27

El careo 0.25 → 0.27 mezcla dos versiones porque la 0.26 está perdida. La wiki separa el reparto:

**La 0.26 (24-10-2009) introduce:**

- **Bloques:** losas de media altura y dobles, TNT, bloque de hierro, ladrillos, librería y
  adoquín con musgo; también libros y el musgo del adoquín.
- **Entidades:** `PrimedTnt` (mecha de 40 ticks, parpadeo y explosión en cadena) y la araña
  (`Spider`, `JumpAttackAI`, modelo de ocho patas, 105 puntos).
- **Clima y efectos:** lluvia (`rain.png`) y las partículas nuevas (`particles.png`:
  `SmokeParticle`, `TerrainParticle`, `WaterDropParticle`).
- **Cambios:** nuevos drops (mena de carbón → losas, oro → bloque de oro, hierro → bloque de
  hierro, piedra → adoquín), textura del creeper, el creeper deja de romper tierra y piedra, el
  daño es más rápido, menús sin degradado y B deja de colocar carteles.
- **Quita:** los carteles.

**La 0.27 (mismo día) solo cambia:**

- Texturas de lava y agua.
- El brazo golpea más lento (un golpe por segundo).
- Puntuación: zombi 80, esqueleto 120, creeper 200 y araña 105 (en 0.24/0.25 eran 100/100/250).
- Arregla el crash al matar una araña bajo la lluvia.

Por eso el jar de 0.27 **contiene** `Spider.class`, `PrimedTnt.class`, los ids 42–48 y
`particles.png`, pero no los **añadió**: el delta medido clase a clase con 0.25 no puede separar la
0.26 perdida. Decir «0.27 añade» era incorrecto; lo correcto es «0.27 contiene lo que estrenó
0.26».

**Cómo queda en el port:** las dos builds comparten los ids 42–48, las losas (caja de 0,5 en malla
y colisión, apilado en doble), la TNT (mecha, parpadeo, radio 4 y cadena), la araña
(`Spider`/`JumpAttackAI`), la lluvia y las partículas. La 0.26 conserva la tabla de puntos anterior
(100/100/250) y no aplica los cambios propios de 0.27; su atlas es el de 0.27 porque el suyo no se
conserva, y el brazo mantiene la velocidad del motor de 0.27.

## 4. Estado y orden

1. **0.26_ST**: portada. `classic026` reutiliza el motor de 0.27, la paleta de pruebas (B, añadido
   del port porque ninguno de los dos jars tiene inventario) y el HUD de Survival Test, y ajusta la
   tabla de puntos a la de 0.25.
2. **0.27_ST**: ya estaba y sigue sin BETA. Su jar es la referencia de todo el bloque.
3. **0.28**, **0.29** y **0.30** ya están portados: las creativas (0.28_01, 0.29*, 0.30-c y
   0.30_01c) y el Survival de 0.30-s con su spawner y sus ovejas. No queda ninguna build de la
   familia Late Classic sin port.
4. Cada paso: descompilar el jar, comparar clase a clase con la versión anterior, portar solo lo que
   cambie y añadir el bin, la entrada del launcher y la fila del README. Sin recortes ni añadidos.

## 5. Arreglos de esta pasada

- **Iconos del HUD:** `hud_textura` acababa en `_ => 0`, así que los bloques 42–49 se pintaban con
  el césped de la preclásica. Ahora tienen sus tiles del atlas.
- **Flores y setas:** el objeto suelto y el bloque en la mano se dibujan como los dos planos
  cruzados del jar, no como un cubo con la ventana central de 8×8 que recortaba la flor.
- **TNT encendida:** las seis caras usaban la misma tabla de UV, lo que volteaba el rótulo. Ahora
  cada esquina lleva la UV de `Tile.renderFace`, como el cubo del mundo.
