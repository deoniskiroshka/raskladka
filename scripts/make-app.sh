#!/usr/bin/env bash
# Собирает build/Раскладка.app без Xcode: swift build, иконка, Info.plist, ad-hoc подпись.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Собрать приложение можно только на macOS." >&2
  exit 1
fi

for tool in swift sips iconutil codesign; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Не найдено: $tool. Поставьте Command Line Tools: xcode-select --install" >&2
    exit 1
  fi
done

echo "Сборка (release)…"
swift build -c release

BIN="$ROOT/.build/release/Raskladka"
if [[ ! -x "$BIN" ]]; then
  echo "Не найден бинарник $BIN" >&2
  exit 1
fi
if ! file "$BIN" | grep -q "arm64"; then
  echo "Нужен Apple Silicon: бинарник не arm64." >&2
  file "$BIN" >&2 || true
  exit 1
fi

APP="$ROOT/build/Раскладка.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BIN" "$APP/Contents/MacOS/Raskladka"
cp "$ROOT/packaging/Info.plist" "$APP/Contents/Info.plist"

# Словари лежат в ресурсном бандле SPM. Bundle.module ищет его рядом с бинарником и в Resources.
found=0
while IFS= read -r bundle; do
  found=1
  cp -R "$bundle" "$APP/Contents/MacOS/"
  cp -R "$bundle" "$APP/Contents/Resources/"
done < <(find "$ROOT/.build/release" -name '*.bundle' -type d)
if [[ "$found" -eq 0 ]]; then
  echo "Не найден словарь (.bundle) в .build/release." >&2
  exit 1
fi

ICON_DIR="$(mktemp -d)"
trap 'rm -rf "$ICON_DIR"' EXIT
PNG="$ICON_DIR/icon-1024.png"
swiftc -O -framework AppKit -o "$ICON_DIR/make-icon" "$ROOT/scripts/make-icon.swift"
"$ICON_DIR/make-icon" "$PNG"

ICONSET="$ICON_DIR/AppIcon.iconset"
mkdir -p "$ICONSET"
sips -z 16 16 "$PNG" --out "$ICONSET/icon_16x16.png" >/dev/null
sips -z 32 32 "$PNG" --out "$ICONSET/icon_16x16@2x.png" >/dev/null
sips -z 32 32 "$PNG" --out "$ICONSET/icon_32x32.png" >/dev/null
sips -z 64 64 "$PNG" --out "$ICONSET/icon_32x32@2x.png" >/dev/null
sips -z 128 128 "$PNG" --out "$ICONSET/icon_128x128.png" >/dev/null
sips -z 256 256 "$PNG" --out "$ICONSET/icon_128x128@2x.png" >/dev/null
sips -z 256 256 "$PNG" --out "$ICONSET/icon_256x256.png" >/dev/null
sips -z 512 512 "$PNG" --out "$ICONSET/icon_256x256@2x.png" >/dev/null
sips -z 512 512 "$PNG" --out "$ICONSET/icon_512x512.png" >/dev/null
sips -z 1024 1024 "$PNG" --out "$ICONSET/icon_512x512@2x.png" >/dev/null
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"

# Подпись ad-hoc. После каждой пересборки macOS может снова спросить доступ.
find "$APP" -name '*.bundle' -type d -exec codesign --force --sign - {} \;
codesign --force --sign - "$APP/Contents/MacOS/Raskladka"
codesign --force --sign - "$APP"
codesign --verify --verbose=2 "$APP"

echo
echo "Готово: $APP"
echo "Запуск: open \"$APP\""
