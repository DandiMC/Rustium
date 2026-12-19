#!/usr/bin/env bash
# Compila el APK de Rustium e incrusta la Activity Java del selector de jar.
#
# Uso (desde mobile/):
#   ANDROID_HOME=... ANDROID_NDK_HOME=... CARGO_APK_RELEASE_KEYSTORE=... \
#   CARGO_APK_RELEASE_KEYSTORE_PASSWORD=... bash construir_apk.sh
#
# cargo-apk no compila Java: genera el APK con el manifiesto apuntando a
# com.dandimc.rustium.RustiumActivity, pero sin classes.dex. Este script
# compila RustiumActivity.java con javac + d8, mete classes.dex en el APK,
# lo alinea y lo vuelve a firmar con el mismo keystore.
set -euo pipefail

cd "$(dirname "$0")"
SDK="${ANDROID_HOME:?falta ANDROID_HOME}"
PKG="com.dandimc.rustium"
PKG_DIR="com/dandimc/rustium"
BT_VERSION="${BUILD_TOOLS_VERSION:-35.0.0}"
BT="$SDK/build-tools/$BT_VERSION"
PLATFORM="$SDK/platforms/android-34/android.jar"
JAVAC="${JAVAC:-javac}"
JAVA="${JAVA:-java}"
KS="${CARGO_APK_RELEASE_KEYSTORE:?falta CARGO_APK_RELEASE_KEYSTORE}"
KSPASS="${CARGO_APK_RELEASE_KEYSTORE_PASSWORD:?falta CARGO_APK_RELEASE_KEYSTORE_PASSWORD}"

cargo apk build --release --target aarch64-linux-android

OUT="${CARGO_TARGET_DIR:-target}/release/apk/rustium.apk"
[[ -f "$OUT" ]] || { echo "no existe $OUT" >&2; exit 1; }

WORK="${CARGO_TARGET_DIR:-target}/release/apk/java"
rm -rf "$WORK"
mkdir -p "$WORK/classes" "$WORK/dex"
"$JAVAC" -source 8 -target 8 -classpath "$PLATFORM" -d "$WORK/classes" \
    "java/$PKG_DIR/RustiumActivity.java"
"$JAVA" -cp "$BT/lib/d8.jar" com.android.tools.r8.D8 --lib "$PLATFORM" --min-api 26 \
    --output "$WORK/dex" "$WORK"/classes/$PKG_DIR/*.class

python - "$OUT" "$WORK/dex/classes.dex" "$WORK/rustium-signed-unsigned.apk" <<'PY'
import sys, zipfile
src, dex, dst = sys.argv[1:4]
with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, 'w') as zout:
    for item in zin.infolist():
        name = item.filename
        if name == 'classes.dex':
            continue
        if name == 'META-INF/MANIFEST.MF' or name.endswith(('.SF', '.RSA', '.DSA', '.EC')):
            continue
        zout.writestr(item, zin.read(name))
    zout.write(dex, 'classes.dex', compress_type=zipfile.ZIP_DEFLATED)
PY

"$BT/zipalign.exe" -f 4 "$WORK/rustium-signed-unsigned.apk" "$WORK/rustium-aligned.apk"
"$JAVA" -jar "$BT/lib/apksigner.jar" sign --ks "$KS" --ks-pass "pass:$KSPASS" --key-pass "pass:$KSPASS" \
    --out "$OUT" "$WORK/rustium-aligned.apk"
"$JAVA" -jar "$BT/lib/apksigner.jar" verify "$OUT"

# Android ignora classes.dex si el manifiesto sale con android:hasCode=false
# (cargo-apk lo pone asi por defecto). Comprobar el APK final siempre.
MANIFEST="$("$BT/aapt.exe" dump xmltree "$OUT" AndroidManifest.xml)"
if ! printf '%s\n' "$MANIFEST" | grep -qE 'android:hasCode\(0x0101000c\)=\(type 0x12\)0xffffffff'; then
    echo "ERROR: el AndroidManifest.xml de $OUT no tiene android:hasCode=true" >&2
    printf '%s\n' "$MANIFEST" | grep -i hasCode >&2 || true
    exit 1
fi
echo "Manifiesto OK: android:hasCode=true"
echo "APK lista: $OUT"
