#!/usr/bin/env bash
# Compila o jogo e o launcher para Windows (x86_64-pc-windows-msvc) e prepara
# os arquivos em dist/ para o tools/publish.sh publicar na release.
#
# Pré-requisitos (uma vez):
#   rustup target add x86_64-pc-windows-msvc
#   cargo install --locked cargo-xwin
#   clang-cl e lld-link (LLVM) no PATH — o cargo-xwin baixa o SDK/CRT da Microsoft.
#
# Uso:
#   tools/build_windows.sh
#
# Saída:
#   dist/windows-stage/mortalha.exe (+ licenças e LEIA-ME.txt)
#   dist/mortalha-launcher-windows-x64.exe
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST="$ROOT/dist"
TARGET="x86_64-pc-windows-msvc"
STAGE="$DIST/windows-stage"
LAUNCHER_OUT="$DIST/mortalha-launcher-windows-x64.exe"

step() { echo; echo "== $*"; }

step "Compilando o jogo para $TARGET"
(cd "$ROOT/game" && cargo xwin build --release --target "$TARGET")

step "Compilando o launcher para $TARGET"
(cd "$ROOT/launcher" && cargo xwin build --release --target "$TARGET")

step "Montando $STAGE"
rm -rf "$STAGE"
mkdir -p "$STAGE/licencas"
cp "$ROOT/game/target/$TARGET/release/mortalha.exe" "$STAGE/mortalha.exe"
cp "$ROOT/LICENSE" "$STAGE/LICENSE"
cp "$ROOT/game/assets/licenses/OFL-"*.txt "$STAGE/licencas/"
cat > "$STAGE/LEIA-ME.txt" <<'EOF'
MORTALHA — jogo de aventura e sobrevivência 2D (Rust + Lua) — Windows x64

Como jogar:
  Dê dois cliques em mortalha.exe (ou rode "mortalha.exe" no Prompt de Comando).

CONTROLES
  A / D ou setas ............ andar
  Espaço / W / seta cima .... pular
  S / seta baixo ............ descer
  Mouse esquerdo ............ minerar (picareta), atacar (espada) ou usar (poção/cristal)
  Mouse direito ............. colocar bloco ou tocha
  1–0 / roda do mouse ....... selecionar item do atalho
  I / Tab ................... inventário e criação
  E ......................... conversar, abrir baú e avançar diálogo
  F5 ........................ salvar rapidamente
  Esc ....................... pausar / fechar janelas

Sua aventura:
  - Explore floresta, deserto, neve, cavernas e o Inferno no subsolo.
  - Árvores têm tronco atravessável: cave a base para derrubar a árvore inteira.
  - Minere minérios, forje barras na fornalha e armas na bigorna.
  - Crie tochas, blocos, poções e armaduras.
  - A água é simulada por quantidade: cai em cascata, escorre, equaliza níveis, enche poças e respeita paredes. Minere ou construa para abrir, conter ou redirecionar o fluxo.
  - Converse com o Guia; Mercador e Ferreiro se mudam para a vila com o tempo.
  - Use Corações de Vida para aumentar sua vida máxima (até 400).
  - Colete baús espalhados pelo mundo.

O progresso é salvo automaticamente em:
  %LOCALAPPDATA%\mortalha\save\world.json.gz
(ou na pasta indicada pela variável MORTALHA_SAVE_DIR)

LINHA DE COMANDO (Prompt de Comando)
  mortalha.exe --help | --version | --capture <pasta> | --seed <n> | --save-dir <pasta>

Requisitos: Windows 10/11 x64 com placa de vídeo e drivers atualizados (OpenGL).
Código sob licença MIT (LICENSE). Fontes embutidas sob SIL Open Font License (licencas/).
EOF
chmod 644 "$STAGE/LEIA-ME.txt"
ls -la "$STAGE"

step "Copiando o launcher para $LAUNCHER_OUT"
cp "$ROOT/launcher/target/$TARGET/release/mortalha-launcher.exe" "$LAUNCHER_OUT"
ls -la "$LAUNCHER_OUT"

echo
echo "Pronto. Agora publique com:"
echo "  tools/publish.sh game dist/stage-v<versão> <versão> --windows dist/windows-stage ..."
