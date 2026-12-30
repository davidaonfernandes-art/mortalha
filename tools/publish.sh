#!/usr/bin/env bash
# Publica lançamentos de Mortalha no GitHub Releases.
#
# Uso:
#   tools/publish.sh check
#       Mostra repositório, versão do launcher e se o token está configurado.
#
#   tools/publish.sh launcher [--notes arquivo.md]
#       Compila o launcher em modo release e publica a release
#       "launcher-v<versão>" com o binário mortalha-launcher-linux-x64.
#
#   tools/publish.sh game <pasta-do-jogo> <versão> [--title "Título"] [--notes arquivo.md]
#       Empacota a pasta do jogo em mortalha-linux-x64.tar.gz, gera o
#       manifest.json (com hashes sha256 de cada arquivo e a versão do
#       launcher, se houver binário compilado) e publica a release "v<versão>"
#       com o pacote, o manifesto e o binário do launcher para auto-atualização.
#
# Requisitos: cargo, rustc, tar, gzip, python3, git e um token do GitHub com
# permissão de Contents: Read and write no repositório (GITHUB_TOKEN ou
# ~/.config/mortalha/github_token). O repositório vem de MORTALHA_REPO ou de
# launcher/lua/config.lua.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LAUNCHER_DIR="$ROOT/launcher"
DIST="$ROOT/dist"
HELPER="$ROOT/tools/gh_release.py"
LAUNCHER_ASSET="mortalha-launcher-linux-x64"
GAME_ASSET="mortalha-linux-x64.tar.gz"

die() { echo "Erro: $*" >&2; exit 1; }
step() { echo; echo "== $*"; }

repo() {
  if [ -n "${MORTALHA_REPO:-}" ]; then echo "$MORTALHA_REPO"; return; fi
  python3 - "$LAUNCHER_DIR/lua/config.lua" <<'EOF'
import re, sys
s = open(sys.argv[1], encoding="utf-8").read()
m = re.search(r'repo\s*=\s*"([^"]+)"', s)
print(m.group(1) if m else "")
EOF
}

launcher_version() {
  python3 - "$LAUNCHER_DIR/Cargo.toml" <<'EOF'
import re, sys
s = open(sys.argv[1], encoding="utf-8").read()
m = re.search(r'^version\s*=\s*"([^"]+)"', s, re.M)
print(m.group(1) if m else "0.0.0")
EOF
}

need_token() {
  if [ -n "${GITHUB_TOKEN:-}" ] || [ -f "$HOME/.config/mortalha/github_token" ]; then return; fi
  die "token do GitHub ausente: defina GITHUB_TOKEN ou crie ~/.config/mortalha/github_token"
}

build_launcher() {
  step "Compilando o launcher (release)"
  (cd "$LAUNCHER_DIR" && cargo build --release)
  mkdir -p "$DIST"
  cp "$LAUNCHER_DIR/target/release/mortalha-launcher" "$DIST/$LAUNCHER_ASSET"
  chmod +x "$DIST/$LAUNCHER_ASSET"
  echo "  $DIST/$LAUNCHER_ASSET ($(du -h "$DIST/$LAUNCHER_ASSET" | cut -f1))"
}

cmd_check() {
  echo "Repositório:        $(repo)"
  echo "Versão do launcher: $(launcher_version)"
  if [ -n "${GITHUB_TOKEN:-}" ]; then
    echo "Token:              GITHUB_TOKEN (ambiente)"
  elif [ -f "$HOME/.config/mortalha/github_token" ]; then
    echo "Token:              ~/.config/mortalha/github_token"
  else
    echo "Token:              AUSENTE"
  fi
  if [ -f "$DIST/$LAUNCHER_ASSET" ]; then
    echo "Binário compilado:  $DIST/$LAUNCHER_ASSET"
  else
    echo "Binário compilado:  (nenhum; rode tools/publish.sh launcher)"
  fi
}

cmd_launcher() {
  local notes=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --notes) notes="${2:-}"; shift 2 ;;
      *) die "opção desconhecida: $1" ;;
    esac
  done
  local REPO VER TAG TITLE
  REPO="$(repo)"; VER="$(launcher_version)"; TAG="launcher-v$VER"
  [ -n "$REPO" ] && [ "$REPO" != "SEU_USUARIO/mortalha" ] || die "repositório não configurado em launcher/lua/config.lua"
  need_token
  build_launcher

  mkdir -p "$DIST/notes"
  if [ -z "$notes" ]; then
    notes="$DIST/notes/$TAG.md"
    cat > "$notes" <<EOF
## Mortalha Launcher $VER

Primeira versão pública do launcher oficial de **Mortalha**.

### O que ele faz
- Baixa, verifica (SHA-256) e instala as versões do jogo publicadas aqui no GitHub Releases
- Inicia o jogo com um clique e acompanha logs, progresso e erros
- Se atualiza sozinho quando uma release traz um launcher mais novo
- Interface em português (BR) e inglês, com novidades, configurações e registros

### Como instalar no Linux
\`\`\`bash
mkdir -p ~/.local/bin
curl -L -o ~/.local/bin/mortalha-launcher \\
  https://github.com/$REPO/releases/latest/download/$LAUNCHER_ASSET
chmod +x ~/.local/bin/mortalha-launcher
mortalha-launcher
\`\`\`
(ou baixe o arquivo \`$LAUNCHER_ASSET\` nos assets desta release e execute com dois cliques)

### Situação
O jogo em si está em desenvolvimento e será publicado em breve em uma release \`v0.x.0\` — a partir daí o botão principal do launcher baixa e instala sozinho.
EOF
    echo "  notas geradas em $notes"
  fi
  TITLE="Mortalha Launcher $VER"

  step "Publicando $TAG em $REPO"
  python3 "$HELPER" ensure --repo "$REPO" --tag "$TAG" --title "$TITLE" --notes "$notes"
  python3 "$HELPER" upload --repo "$REPO" --tag "$TAG" --file "$DIST/$LAUNCHER_ASSET" --name "$LAUNCHER_ASSET"
  echo
  echo "Pronto: https://github.com/$REPO/releases/tag/$TAG"
}

cmd_game() {
  [ $# -ge 2 ] || die "uso: tools/publish.sh game <pasta-do-jogo> <versão> [--title T] [--notes arq.md]"
  local SRC="$1" VER="$2"; shift 2
  local title="" notes=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --title) title="${2:-}"; shift 2 ;;
      --notes) notes="${2:-}"; shift 2 ;;
      *) die "opção desconhecida: $1" ;;
    esac
  done
  [ -d "$SRC" ] || die "pasta do jogo não encontrada: $SRC"
  [ -f "$SRC/mortalha" ] || die "a pasta do jogo precisa conter o executável 'mortalha'"
  [ -n "$title" ] || title="Mortalha $VER"

  local REPO TAG OUT MANIFEST
  REPO="$(repo)"; TAG="v$VER"
  [ -n "$REPO" ] && [ "$REPO" != "SEU_USUARIO/mortalha" ] || die "repositório não configurado em launcher/lua/config.lua"
  need_token

  OUT="$DIST/$TAG"
  rm -rf "$OUT"; mkdir -p "$OUT"
  printf '%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" > "$OUT/BUILD-INFO.txt"

  build_launcher

  step "Empacotando $SRC -> $GAME_ASSET"
  # Pacote reproduzível: ordem fixa, dono 0, mtime fixo e gzip sem timestamp.
  # Lista o conteúdo sem a entrada raiz "./" (alguns extratadores a recusam).
  ( cd "$SRC" && find . -mindepth 1 -printf '%P\0' \
      | tar --null --no-recursion --sort=name --mtime='2026-01-01 00:00:00Z' \
        --owner=0 --group=0 --numeric-owner -cf - -T - ) \
    | gzip -n -9 > "$OUT/$GAME_ASSET"
  echo "  $OUT/$GAME_ASSET ($(du -h "$OUT/$GAME_ASSET" | cut -f1))"

  step "Gerando manifest.json"
  MANIFEST="$OUT/manifest.json"
  python3 - "$SRC" "$DIST/$LAUNCHER_ASSET" "$VER" "$TAG" "$LAUNCHER_ASSET" "$MANIFEST" "$LAUNCHER_DIR/Cargo.toml" <<'EOF'
import hashlib, json, re, sys
from pathlib import Path

src, launcher_path, version, tag, launcher_name, manifest_path, cargo_toml = sys.argv[1:8]

def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

files = {}
root = Path(src)
for p in sorted(root.rglob("*")):
    if p.is_file():
        rel = p.relative_to(root).as_posix()
        files[rel] = sha256(p)

launcher = Path(launcher_path)
# Versão do launcher lida do Cargo.toml
m = re.search(r'^version\s*=\s*"([^"]+)"', Path(cargo_toml).read_text(encoding="utf-8"), re.M)
lver = m.group(1) if m else "0.1.0"

manifest = {
    "version": version,
    "tag": tag,
    "executable": "mortalha",
    "args": [],
    "files": files,
    "launcher": {
        "version": lver,
        "asset": launcher_name,
        "sha256": sha256(launcher),
    },
}
Path(manifest_path).write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"  {len(files)} arquivo(s) no manifesto; launcher {lver} ({manifest['launcher']['sha256'][:12]}…)")
EOF

  if [ -z "$notes" ]; then
    notes="$DIST/notes/$TAG.md"
    mkdir -p "$DIST/notes"
    cat > "$notes" <<EOF
## Mortalha $VER

Primeira versão do jogo publicada pelo launcher. Baixe e instale pelo botão **Jogar / Instalar** do Mortalha Launcher.
EOF
  fi

  step "Publicando $TAG em $REPO"
  python3 "$HELPER" ensure --repo "$REPO" --tag "$TAG" --title "$title" --notes "$notes"
  python3 "$HELPER" upload --repo "$REPO" --tag "$TAG" --file "$OUT/$GAME_ASSET" --name "$GAME_ASSET"
  python3 "$HELPER" upload --repo "$REPO" --tag "$TAG" --file "$MANIFEST" --name "manifest.json"
  python3 "$HELPER" upload --repo "$REPO" --tag "$TAG" --file "$DIST/$LAUNCHER_ASSET" --name "$LAUNCHER_ASSET"
  echo
  echo "Pronto: https://github.com/$REPO/releases/tag/$TAG"
}

main() {
  [ $# -ge 1 ] || die "uso: tools/publish.sh check | launcher [--notes arq] | game <pasta> <versão> [--title T] [--notes arq]"
  local cmd="$1"; shift
  case "$cmd" in
    check) cmd_check ;;
    launcher) cmd_launcher "$@" ;;
    game) cmd_game "$@" ;;
    *) die "comando desconhecido: $cmd (use check, launcher ou game)" ;;
  esac
}

main "$@"
