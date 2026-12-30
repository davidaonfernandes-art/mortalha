#!/usr/bin/env bash
# Instala ou atualiza o Mortalha Launcher no Linux.
#
# Uso:
#   ./install.sh            instala em ~/.local/bin/mortalha-launcher
#   ./install.sh <pasta>    instala na pasta indicada
#
# Baixa o binário da release mais recente do GitHub (precisa de curl ou wget).
set -euo pipefail

REPO="${MORTALHA_REPO:-davidaonfernandes-art/mortalha}"
ASSET="mortalha-launcher-linux-x64"
URL="https://github.com/$REPO/releases/latest/download/$ASSET"
DEST_DIR="${1:-$HOME/.local/bin}"
TARGET="$DEST_DIR/mortalha-launcher"

echo "Baixando $URL"
mkdir -p "$DEST_DIR"
TMP="$(mktemp)"
trap 'rm -f "$TMP"' EXIT
if command -v curl >/dev/null 2>&1; then
  curl -fL --retry 3 -o "$TMP" "$URL"
elif command -v wget >/dev/null 2>&1; then
  wget -O "$TMP" "$URL"
else
  echo "Erro: instale curl ou wget primeiro." >&2
  exit 1
fi
chmod +x "$TMP"
mv -f "$TMP" "$TARGET"
trap - EXIT
echo "Instalado em $TARGET"
case ":$PATH:" in
  *":$DEST_DIR:"*) ;;
  *) echo "Dica: adicione $DEST_DIR ao PATH (ex.: no ~/.bashrc) para rodar só 'mortalha-launcher'." ;;
esac
