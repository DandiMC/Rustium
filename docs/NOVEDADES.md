# Novedades de Rustium

Lo que ha cambiado en cada versión, contado sin tecnicismos. Lo más nuevo va
arriba. Para el detalle fino, cada versión tiene su nota en GitHub.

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
