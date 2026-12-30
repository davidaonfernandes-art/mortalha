#!/usr/bin/env bash
# Instala ou atualiza o Mortalha Launcher no Linux.
#
# Uso:
#   ./install.sh            instala em ~/.local/bin/mortalha-launcher
#   ./install.sh <pasta>    instala na pasta indicada
#
# Baixa o binário da release mais recente do GitHub (precisa de curl ou wget)
# e cria os atalhos no menu de aplicativos e na área de trabalho.
set -euo pipefail

REPO="${MORTALHA_REPO:-davidaonfernandes-art/mortalha}"
ASSET="mortalha-launcher-linux-x64"
URL="https://github.com/$REPO/releases/latest/download/$ASSET"
ICON_URL="https://raw.githubusercontent.com/$REPO/main/launcher/assets/art/icon.png"
DEST_DIR="${1:-$HOME/.local/bin}"
case "$DEST_DIR" in
  /*) ;;
  *) DEST_DIR="$PWD/$DEST_DIR" ;;
esac
TARGET="$DEST_DIR/mortalha-launcher"

fetch() {
  # fetch <url> <destino>
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 -o "$2" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$2" "$1"
  else
    return 1
  fi
}

echo "Baixando $URL"
mkdir -p "$DEST_DIR"
TMP="$(mktemp)"
trap 'rm -f "$TMP"' EXIT
if ! fetch "$URL" "$TMP"; then
  echo "Erro: não foi possível baixar o launcher (instale curl ou wget)." >&2
  exit 1
fi
chmod 755 "$TMP"
mv -f "$TMP" "$TARGET"
trap - EXIT
echo "Instalado em $TARGET"
case ":$PATH:" in
  *":$DEST_DIR:"*) ;;
  *) echo "Dica: adicione $DEST_DIR ao PATH (ex.: no ~/.bashrc) para rodar só 'mortalha-launcher'." ;;
esac

# ── Atalhos (menu de aplicativos + área de trabalho) ─────────────────────────
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
APPS_DIR="$HOME/.local/share/applications"
mkdir -p "$ICON_DIR" "$APPS_DIR"
ICON="$ICON_DIR/mortalha-launcher.png"
if [ -s "$ICON" ] || fetch "$ICON_URL" "$ICON" 2>/dev/null; then
  chmod 644 "$ICON" 2>/dev/null || true
  ICON_VALUE="$ICON"
else
  ICON_VALUE="applications-games"
fi

DESKTOP_FILE="$APPS_DIR/mortalha-launcher.desktop"
cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=Mortalha Launcher
Comment=Baixa, atualiza e inicia o jogo Mortalha
Comment[en]=Downloads, updates and launches the Mortalha game
Exec="$TARGET"
Icon=$ICON_VALUE
Terminal=false
Categories=Game;
Keywords=mortalha;jogo;game;launcher;iniciar;
StartupNotify=true
StartupWMClass=mortalha-launcher
EOF
chmod 644 "$DESKTOP_FILE"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true

DESKTOP_DIR="$(xdg-user-dir DESKTOP 2>/dev/null || true)"
if [ -z "$DESKTOP_DIR" ] || [ "$DESKTOP_DIR" = "$HOME" ]; then
  for d in "$HOME/Área de trabalho" "$HOME/Desktop"; do
    if [ -d "$d" ]; then DESKTOP_DIR="$d"; break; fi
  done
fi
if [ -n "$DESKTOP_DIR" ] && [ -d "$DESKTOP_DIR" ]; then
  SHORTCUT="$DESKTOP_DIR/Mortalha Launcher.desktop"
  cp "$DESKTOP_FILE" "$SHORTCUT"
  chmod 755 "$SHORTCUT"
  command -v gio >/dev/null 2>&1 && gio set "$SHORTCUT" metadata::trusted true 2>/dev/null || true
  echo "Atalho criado na área de trabalho: $SHORTCUT"
fi
echo "Atalho no menu de aplicativos: $DESKTOP_FILE"
