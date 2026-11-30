#!/usr/bin/env bash
# Prepara y ejecuta el careo diferencial contra el generador real de 0.25.
#
#   ./analisis/careo025/preparar.sh /ruta/a/minecraft-0.25.jar [semilla]
#
# Deja el jar descomprimido en tmp/jar025 (ignorado por git) y los volcados en
# tmp/careo025/jar_a.bin y jar_b.bin. Requiere un JDK 8+ (javac/java).
set -euo pipefail

aqui="$(cd "$(dirname "$0")" && pwd)"
raiz="$(cd "$aqui/../.." && pwd)"
jar="${1:?uso: preparar.sh <minecraft-0.25.jar> [semilla]}"
semilla="${2:-1234567}"

if [ -z "${JAVA_HOME:-}" ]; then
    if ! command -v javac >/dev/null 2>&1; then
        echo "falta javac: instala un JDK o define JAVA_HOME" >&2
        exit 1
    fi
    javac_bin="$(command -v javac)"
    java_bin="$(command -v java)"
else
    javac_bin="$JAVA_HOME/bin/javac"
    java_bin="$JAVA_HOME/bin/java"
fi

cd "$raiz"
mkdir -p tmp/jar025 tmp/careo025 "$aqui/build/stubout"

# java.exe/javac.exe no entienden las rutas /c/... de Git Bash.
w() { if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s' "$1"; fi; }

if [ ! -d tmp/jar025/com ]; then
    echo "descomprimiendo $jar en tmp/jar025"
    unzip -oq "$jar" -d tmp/jar025
fi

# La pantalla de carga original (com.mojang.minecraft.i) usa LWJGL y necesita un
# contexto GL; el generador solo la usa para informar progreso. Este stub mudo
# va primero en el classpath.
"$javac_bin" -d "$(w "$aqui/build/stubout")" -classpath "$(w "$raiz/tmp/jar025")" \
    "$(w "$aqui/stub/com/mojang/minecraft/i.java")"
"$javac_bin" -d "$(w "$aqui/build")" \
    -classpath "$(w "$aqui/build/stubout");$(w "$raiz/tmp/jar025")" \
    "$(w "$aqui/Dump025.java")"

# Los arboles usan el Random privado de Level, creado por dentro del generador.
# Sin sembrarlo, dos corridas del jar solo coinciden fuera de los arboles. Se
# parchea Level.class con ASM (viene dentro del JDK) para que use una semilla
# fija; el class parcheado va primero en el classpath. Necesita JDK 9+.
"$javac_bin" -d "$(w "$aqui/build")" \
    --add-exports java.base/jdk.internal.org.objectweb.asm=ALL-UNNAMED \
    "$(w "$aqui/SeedLevel.java")"
"$java_bin" --add-exports java.base/jdk.internal.org.objectweb.asm=ALL-UNNAMED \
    -classpath "$(w "$aqui/build")" SeedLevel \
    "$(w "$raiz/tmp/jar025/com/mojang/minecraft/level/Level.class")" \
    "$(w "$aqui/build/patch/com/mojang/minecraft/level/Level.class")" "$semilla"

cp="$(w "$aqui/build/patch");$(w "$aqui/build/stubout");$(w "$raiz/tmp/jar025");$(w "$aqui/build")"
"$java_bin" -classpath "$cp" Dump025 tmp/careo025/jar_a.bin "$semilla"
"$java_bin" -classpath "$cp" Dump025 tmp/careo025/jar_b.bin "$semilla"

echo
echo "listo. Ahora el careo en Rust:"
echo "  cargo +stable-x86_64-pc-windows-gnu test --release --target x86_64-pc-windows-gnu --bin classic025 careo_025 -- --nocapture"
