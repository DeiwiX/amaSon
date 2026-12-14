#!/usr/bin/env bash
# Compila la APK de demostración (datos ficticios) desde macOS o Linux y la deja en
# <repo>/ejecutables/android/amaSon-android.apk. Mismos pasos que scripts/ejecutables-demo.ps1 (Windows).
# Necesita Android SDK con NDK, el JDK de Android Studio y Rust (rustup) con los targets de Android.
# Uso, desde frontend/:  npm run ejecutables:android
set -euo pipefail

front="$(cd "$(dirname "$0")/.." && pwd)"
salida="$(dirname "$front")/ejecutables/android"
cd "$front"

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
[[ -d "$ANDROID_HOME" ]] || { echo "No encuentro el Android SDK en $ANDROID_HOME." >&2; exit 1; }
if [[ -z "${JAVA_HOME:-}" && -d "/Applications/Android Studio.app/Contents/jbr/Contents/Home" ]]; then
    export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
fi
if [[ -z "${NDK_HOME:-}" ]]; then
    NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1 || true)"
    export NDK_HOME
fi
[[ -n "$NDK_HOME" && -d "$NDK_HOME" ]] || {
    echo "Falta el NDK de Android. Instálalo en Android Studio (Settings > Languages & Frameworks > Android SDK > SDK Tools > NDK (Side by side))." >&2
    exit 1
}
[[ -d /opt/homebrew/opt/rustup/bin ]] && export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
rustup target add aarch64-linux-android armv7-linux-androideabi

[[ -d src-tauri/gen/android ]] || npm run tauri -- android init --ci
main=src-tauri/gen/android/app/src/main
cp src-tauri/android/MainActivity.kt "$main/java/es/amason/demo/MainActivity.kt"
cp -R src-tauri/icons/android/. "$main/res/"

# Cámara para leer el QR de los bultos: el WebView de Tauri (wry) pide el permiso en tiempo de
# ejecución y se lo da a getUserMedia, pero el manifiesto tiene que declararlo.
manifiesto="$main/AndroidManifest.xml"
if ! grep -q 'android.permission.CAMERA' "$manifiesto"; then
    perl -0pi -e 's|(\s*<application)|\n    <uses-permission android:name="android.permission.CAMERA" />\n    <uses-feature android:name="android.hardware.camera" android:required="false" />$1|' "$manifiesto"
fi

npm run tauri -- android build --apk --target aarch64 armv7 --ci

# Firma de pruebas: vale para instalarla a mano, no para publicarla en Google Play.
clave="$HOME/.android/debug.keystore"
if [[ ! -f "$clave" ]]; then
    "$JAVA_HOME/bin/keytool" -genkeypair -keystore "$clave" -storepass android -keypass android -alias androiddebugkey \
        -keyalg RSA -validity 10000 -dname 'CN=Android Debug,O=Android,C=US'
fi
bt="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
sin="$(find src-tauri/gen/android/app/build/outputs/apk -name '*release-unsigned.apk' | head -1)"
ali="$(mktemp -t amason-alineada).apk"
"$bt/zipalign" -f -P 16 4 "$sin" "$ali"
"$bt/apksigner" sign --ks "$clave" --ks-pass pass:android --key-pass pass:android "$ali"
mkdir -p "$salida"
mv -f "$ali" "$salida/amaSon-android.apk"
ls -lh "$salida/amaSon-android.apk"
shasum -a 256 "$salida/amaSon-android.apk"
