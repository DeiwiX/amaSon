#!/usr/bin/env bash
# Compila los ejecutables de demostración para Apple (datos ficticios) y los deja en
# <repo>/ejecutables/apple. Solo funciona en macOS con Xcode, Rust y Node instalados.
# Uso, desde frontend/:  npm run ejecutables:apple            los tres
#                        npm run ejecutables:apple -- ios     solo uno: macos, web o ios
set -euo pipefail

cual="${1:-todos}"
case "$cual" in todos | macos | web | ios) ;; *) echo "Uso: $0 [todos|macos|web|ios]" >&2; exit 2 ;; esac
[[ "$(uname)" == Darwin ]] || { echo "Hace falta macOS con Xcode." >&2; exit 1; }

front="$(cd "$(dirname "$0")/.." && pwd)"
salida="$(dirname "$front")/ejecutables/apple"
cd "$front"

if [[ "$cual" == todos || "$cual" == macos ]]; then
    # Binario universal (Apple Silicon e Intel). Firma ad hoc: sin cuenta de Apple Developer.
    rustup target add aarch64-apple-darwin x86_64-apple-darwin
    npm run tauri -- build --target universal-apple-darwin --bundles app --ci
    app="$(ls -d src-tauri/target/universal-apple-darwin/release/bundle/macos/*.app | head -1)"
    mkdir -p "$salida/macos"
    rm -f "$salida/macos/amaSon-macos.zip"
    ditto -c -k --keepParent "$app" "$salida/macos/amaSon-macos.zip"
fi

if [[ "$cual" == todos || "$cual" == web ]]; then
    rustup target add aarch64-apple-darwin x86_64-apple-darwin
    npm run build:demo-local
    for t in aarch64-apple-darwin x86_64-apple-darwin; do
        cargo build --release --manifest-path ejecutable-web/Cargo.toml --target "$t"
    done
    mkdir -p "$salida/macos"
    lipo -create -output "$salida/macos/amaSon-web" \
        ejecutable-web/target/aarch64-apple-darwin/release/amason-web-demo \
        ejecutable-web/target/x86_64-apple-darwin/release/amason-web-demo
    codesign --force --sign - "$salida/macos/amaSon-web"
    chmod +x "$salida/macos/amaSon-web"
fi

if [[ "$cual" == todos || "$cual" == ios ]]; then
    rustup target add aarch64-apple-ios
    [[ -d src-tauri/gen/apple ]] || npm run tauri -- ios init --ci
    # Iconos de iOS a partir del mismo icono que escritorio y Android.
    npm run tauri -- icon src-tauri/icons/icon.png
    git -C "$front" checkout -- src-tauri/icons 2>/dev/null || true

    # Sin cuenta de Apple Developer no se puede firmar: se compila sin firma y se empaqueta
    # la .app en una .ipa que luego se firma al instalarla (Sideloadly, AltStore o Xcode).
    xcc="$(mktemp -t amason-xcconfig).xcconfig"
    printf 'CODE_SIGNING_ALLOWED = NO\nCODE_SIGNING_REQUIRED = NO\nCODE_SIGN_IDENTITY =\nDEVELOPMENT_TEAM =\n' > "$xcc"
    export XCODE_XCCONFIG_FILE="$xcc"
    # Xcode 26 no siempre respeta el xcconfig: se desactiva la firma también en el proyecto.
    perl -0pi -e 's/buildSettings = \{\n(?!\t*CODE_SIGNING_ALLOWED)/buildSettings = {\n\t\t\t\tCODE_SIGNING_ALLOWED = NO;\n\t\t\t\tCODE_SIGNING_REQUIRED = NO;\n/g' \
        src-tauri/gen/apple/*.xcodeproj/project.pbxproj
    # La exportación firmada falla sin equipo; nos basta con el archivo (.xcarchive).
    npm run tauri -- ios build --target aarch64 --ci || true
    app="$(find src-tauri/gen/apple -maxdepth 8 -path '*.xcarchive/Products/Applications/*.app' 2>/dev/null | head -1 || true)"
    # Si no hay archivo, la .app compilada que deja Xcode en DerivedData.
    [[ -n "$app" ]] || app="$(find "$HOME/Library/Developer/Xcode/DerivedData" -maxdepth 6 \
        -path '*-iphoneos/*.app' -name 'amason-demo*.app' 2>/dev/null | head -1 || true)"
    [[ -n "$app" ]] || { echo "No se ha generado la .app de iOS." >&2; exit 1; }
    tmp="$(mktemp -d)"
    mkdir "$tmp/Payload"
    cp -R "$app" "$tmp/Payload/"
    mkdir -p "$salida/ios"
    rm -f "$salida/ios/amaSon-ios.ipa"
    (cd "$tmp" && zip -qry "$salida/ios/amaSon-ios.ipa" Payload)
    rm -rf "$tmp" "$xcc"
fi

find "$salida" -type f \( -name '*.zip' -o -name '*.ipa' -o -name 'amaSon-web' \) -exec ls -lh {} \;
