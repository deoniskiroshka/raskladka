#!/usr/bin/env bash
# Собирает build/Раскладка.app без Xcode: swift build, иконка, Info.plist, ad-hoc подпись.
# Скрипт рассчитан на macOS (bash 3.2, BSD find, iconutil, sips, codesign). PlistBuddy не нужен:
# Info.plist копируется как есть.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

# По умолчанию Apple Silicon. Intel: scripts/make-app.sh --arch x86_64
ARCH="arm64"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --arch)
      if [[ $# -lt 2 ]]; then
        echo "Укажите архитектуру: --arch arm64 или --arch x86_64" >&2
        exit 1
      fi
      ARCH="$2"
      shift 2
      ;;
    --arch=*)
      ARCH="${1#*=}"
      shift
      ;;
    -h|--help)
      echo "Использование: scripts/make-app.sh [--arch arm64|x86_64]"
      echo "  arm64 (по умолчанию)  →  build/Раскладка.app"
      echo "  x86_64                →  build/x86_64/Раскладка.app"
      exit 0
      ;;
    *)
      echo "Неизвестный аргумент: $1" >&2
      exit 1
      ;;
  esac
done

case "$ARCH" in
  arm64|x86_64) ;;
  *)
    echo "Архитектура должна быть arm64 или x86_64, получено: $ARCH" >&2
    exit 1
    ;;
esac

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Собрать приложение можно только на macOS." >&2
  exit 1
fi

for tool in swift swiftc sips iconutil codesign file; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Не найдено: $tool. Поставьте Command Line Tools: xcode-select --install" >&2
    exit 1
  fi
done

echo "Сборка (release, $ARCH)…"
# --arch выбирает срез. На Apple Silicon --arch x86_64 кросс-компилирует Intel.
# Тот же флаг нужен и для --show-bin-path, иначе путь укажет на другую архитектуру.
swift build -c release --arch "$ARCH"

# --show-bin-path печатает каталог продуктов. .build/release — ссылка на
# каталог архитектуры хоста, и BSD find без -L в неё не заходит.
# pwd -P раскрывает ссылку в настоящий путь.
BIN_DIR="$(swift build -c release --arch "$ARCH" --show-bin-path)"
BIN_DIR="$(cd "$BIN_DIR" && pwd -P)"
BIN="$BIN_DIR/Raskladka"
if [[ ! -x "$BIN" ]]; then
  echo "Не найден бинарник $BIN" >&2
  exit 1
fi
if ! file "$BIN" | grep -q "$ARCH"; then
  echo "Бинарник не $ARCH:" >&2
  file "$BIN" >&2 || true
  exit 1
fi

RESOURCE_BUNDLE="$BIN_DIR/Raskladka_RaskladkaCore.bundle"
if [[ ! -d "$RESOURCE_BUNDLE" ]]; then
  RESOURCE_BUNDLE="$(find -L "$BIN_DIR" -name 'Raskladka_RaskladkaCore.bundle' -type d -print -quit || true)"
fi
if [[ -z "${RESOURCE_BUNDLE}" || ! -d "$RESOURCE_BUNDLE" ]]; then
  echo "Не найден словарь Raskladka_RaskladkaCore.bundle в $BIN_DIR" >&2
  exit 1
fi

if [[ "$ARCH" == "arm64" ]]; then
  APP="$ROOT/build/Раскладка.app"
else
  APP="$ROOT/build/$ARCH/Раскладка.app"
fi
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BIN" "$APP/Contents/MacOS/Raskladka"
cp "$ROOT/packaging/Info.plist" "$APP/Contents/Info.plist"
# SwiftPM на macOS кладёт словари плоским каталогом (en.txt и ru.txt, без Info.plist).
# Каталог с расширением .bundle codesign считает вложенным бандлом и отказывается
# его подписывать. Копируем сами файлы в Contents/Resources — они запечатываются
# как ресурсы при подписи .app.
if [[ -f "$RESOURCE_BUNDLE/en.txt" && -f "$RESOURCE_BUNDLE/ru.txt" ]]; then
  DICT_SRC="$RESOURCE_BUNDLE"
elif [[ -f "$RESOURCE_BUNDLE/Contents/Resources/en.txt" && -f "$RESOURCE_BUNDLE/Contents/Resources/ru.txt" ]]; then
  DICT_SRC="$RESOURCE_BUNDLE/Contents/Resources"
else
  echo "В $RESOURCE_BUNDLE нет en.txt и ru.txt" >&2
  exit 1
fi
mkdir -p "$APP/Contents/Resources/Dictionaries"
cp "$DICT_SRC/en.txt" "$DICT_SRC/ru.txt" "$APP/Contents/Resources/Dictionaries/"

ICON_DIR="$(mktemp -d)"
trap 'rm -rf "$ICON_DIR"' EXIT
PNG="$ICON_DIR/icon-1024.png"
swiftc -O -framework AppKit -o "$ICON_DIR/make-icon" "$ROOT/scripts/make-icon.swift"
"$ICON_DIR/make-icon" "$PNG"

ICONSET="$ICON_DIR/AppIcon.iconset"
mkdir -p "$ICONSET"
# sips -z: высота, затем ширина. Имена файлов — те, что ждёт iconutil.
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

# Подписываем только программу. Файлы в Contents/Resources — обычные ресурсы,
# отдельная подпись им не нужна и для плоского .bundle невозможна.
codesign --force --sign - "$APP/Contents/MacOS/Raskladka"
codesign --force --sign - "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

echo
echo "Готово: $APP"
echo "Запуск: open \"$APP\""
