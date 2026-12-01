# Minecraft Java 26.3 frente a este port: alcance real

**Fecha:** 01-12-2026. **Referencia consultada:** [Minecraft Java Edition 26.3](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-3)
y [Java Edition 26.3 en la wiki](https://minecraft.wiki/w/Java_Edition_26.3).

## 1. Qué es la 26.3

- Nombre oficial **Wilderness Bound**; salió el **15 de septiembre de 2026** y es el tercer
  *game drop* de 2026 (antes: 26.1 *Tiny Takeover* en marzo y 26.2 *Chaos Cubed* en junio).
- Desde **26.1** Java usa numeración por año; la última versión estable a día de hoy es la 26.3
  (la 26.4 *The Deep Freeze* estaba en pre-releases en octubre).
- Novedades principales: bioma **Dappled Forest**, árboles y madera de **poplar** (con hojas rojas,
  naranjas y amarillas y troncos caídos), **shelf mushrooms**, **red shrubs**, estructuras de
  **abandoned camps**, **explorer maps** nuevas, **cushions** (16 colores), **straw beds** de un solo
  uso, y escaleras y losas para todas las lanas y hormigones. Sin mobs nuevos.
- Requiere **Java 25** y formatos de recurso/datos modernos (resource pack 97.1, data pack 121.0).

## 2. Por qué no es "una versión más" de este proyecto

Este repositorio reconstruye **jars de 2009**: una lista fija de bloques con ids de un byte, un
atlas `terrain.png` de 16×16 tiles, geometría de cubo por bloque y un mundo plano de 256×256. La
26.3 es un motor de datos:

| Pieza | 2009 (lo que hay) | 26.3 (lo que haría falta) |
|---|---|---|
| Bloques | ids fijos en código | registro data-driven con bloque-estado, *blockstates* y modelos JSON |
| Modelos | cubos y UV de tile | modelos y texturas JSON con jerarquía, caras y variantes |
| Mundo | plano 256×256 de una altura | generación por ruido, biomas, estructuras, altura 384 y formato Anvil |
| Entidades | mobs con IA en clases del jar | registro de entidades, *goals*, atributos, NBT |
| Luz | brillo por cara y niebla | luz de bloque y de cielo, *lightmap* y sombras |
| Interfaz | GUI del jar a 240 de alto | pantallas escalables, *resource packs* y accesibilidad |

No es una cuestión de tiempo: es **otro motor**. Meter la 26.3 en los mismos bins sería inventar
contenido, que es justo lo que el proyecto evita.

## 3. Auditoría medida del jar instalado

El cliente `26.3` está instalado en este equipo, así que la fase 1 ya se ejecutó con
`herramientas/auditar_263.py`. Lee el jar sin abrir el juego y cuenta lo que un motor
tendría que consumir:

| Dato | Valor |
|---|---|
| Blockstates | **1.288** archivos, **10.237** variantes (104 con `multipart`) |
| Modelos de bloque | **4.192** (3.887 con `parent`) |
| Texturas referenciadas por modelos | **2.234** |
| Texturas de bloque | **1.300** (1.200 de 16×16; el resto, animadas o de varias capas) |
| Texturas de item | **831** |
| Claves de idioma (en_us) | **8.559** |
| Tags de bloque / loot tables / recetas | **300 / 1.447 / 2.042** |
| Entradas totales del jar | **34.227** |

Para comparar: el motor actual dibuja **un** atlas de 16×16 tiles y un puñado de modelos de cubo.
La 26.3 pide 4.192 modelos con herencia y 2.234 texturas distintas. Eso confirma que no es una
versión más, sino otro motor; y da la lista exacta de lo que habría que implementar por fases.

## 4. Opciones honestas, por orden de coste

1. **Auditoría de assets (viable ya).** Una herramienta que abra un jar de cliente 26.3 y enumere
   sus registros, *blockstates* y modelos, con conteos y referencias. No dibuja nada ni promete
   fidelidad; sirve para dimensionar el resto. Requiere el jar del cliente, que no está en el repo.
2. **Visor de un bloque (experimental).** Cargar un `blockstate` + modelo + textura y dibujar un
   cubo con el pipeline actual. Demuestra la cadena de assets moderna, pero no es jugable.
3. **Motor nuevo (fuera de alcance).** Mundo, entidades, luz e interfaz modernos. Sería un proyecto
   aparte, no una versión de este.

## 5. Decisión

La 26.3 **no se añade como beta jugable** en esta pasada. La fase 1 (auditoría de assets) ya está
hecha sobre el jar instalado y deja las cifras de arriba; las fases siguientes (visor de un bloque,
y luego mundo y entidades) son trabajo de otro motor. Cualquier "beta" que dibujara un mundo 26.3
con el motor de 2009 sería una maqueta, no una reconstrucción.
