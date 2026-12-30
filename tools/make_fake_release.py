#!/usr/bin/env python3
"""Gera um "GitHub Releases" falso para testar o launcher de ponta a ponta.

Cria em --out:
  releases.json                      lista no formato da API do GitHub
  files/<tag>/<asset>                arquivos servidos pelo servidor de teste

Uso:
  python3 tools/make_fake_release.py --out /tmp/opencode/mockgh \
      --launcher-bin launcher/target/debug/mortalha-launcher

O pacote do jogo contém um executável de mentira (script shell) que imprime
algumas linhas e termina — suficiente para testar download, hash, extração,
state.json, logs e o botão Jogar enquanto o jogo real não existe.
"""
import argparse
import hashlib
import io
import json
import os
import stat
import tarfile
from pathlib import Path

GAME_ASSET = "mortalha-linux-x64.tar.gz"
MANIFEST_ASSET = "manifest.json"
LAUNCHER_ASSET = "mortalha-launcher-linux-x64"

FAKE_GAME = """#!/bin/sh
# Jogo de mentira usado só nos testes do launcher (substituído pelo jogo real).
echo "Mortalha {version} (jogo de teste)"
echo "argumentos: $*"
echo "Carregando mundo... semente 4242"
sleep 0.2
echo "Bem-vindo às profundezas."
exit 0
"""


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def build_package(version: str, tag: str, pad_bytes: int = 0) -> tuple[bytes, dict]:
    """Monta o .tar.gz de forma determinística e devolve (bytes, manifesto)."""
    files: dict[str, bytes] = {
        "mortalha": FAKE_GAME.format(version=version).encode(),
        "lua/main.lua": (
            f"-- Mortalha {version} (arquivo de exemplo do pacote de teste)\n"
            "return { version = \"" + version + "\" }\n"
        ).encode(),
        "assets/LEIA-ME.txt": "Pacote de teste gerado por tools/make_fake_release.py\n".encode(),
    }
    if pad_bytes > 0:
        # Dados pseudoaleatórios (não comprimem) só para deixar o download lento o bastante
        # para observar a barra de progresso nos testes de interface.
        state = 0x9E3779B9
        buf = bytearray(pad_bytes)
        for i in range(pad_bytes):
            state ^= (state << 13) & 0xFFFFFFFF
            state ^= state >> 17
            state ^= (state << 5) & 0xFFFFFFFF
            buf[i] = state & 0xFF
        files["assets/dados.bin"] = bytes(buf)
    manifest = {
        "version": version,
        "tag": tag,
        "executable": "mortalha",
        "args": [],
        "files": {name: sha256_bytes(data) for name, data in files.items()},
    }
    buf = io.BytesIO()
    # mtime fixo para o pacote ser reproduzível
    with tarfile.open(fileobj=buf, mode="w:gz", format=tarfile.GNU_FORMAT) as tar:
        # gzip com mtime 0 para hash estável
        for name, data in files.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            info.mode = 0o755 if name == "mortalha" else 0o644
            info.mtime = 1767225600  # 2026-01-01
            info.uid = 0
            info.gid = 0
            info.uname = "root"
            info.gname = "root"
            tar.addfile(info, io.BytesIO(data))
    raw = buf.getvalue()
    # zera o mtime do cabeçalho gzip (bytes 4..8) para hash determinístico
    raw = raw[:4] + b"\x00\x00\x00\x00" + raw[8:]
    return raw, manifest


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", required=True, help="pasta de saída do mock")
    ap.add_argument("--launcher-bin", default="", help="binário do launcher (para simular auto-atualização)")
    ap.add_argument("--launcher-version", default="0.2.0", help="versão de launcher anunciada no manifesto")
    ap.add_argument("--base-url", default="", help="URL pública do mock (padrão: http://127.0.0.1:8099)")
    ap.add_argument("--repo", default="dono/mortalha")
    ap.add_argument("--port", type=int, default=8099)
    ap.add_argument("--pad-kb", type=int, default=0, help="adiciona dados aleatórios ao pacote (para ver o progresso)")
    args = ap.parse_args()

    out = Path(args.out)
    files_dir = out / "files"
    files_dir.mkdir(parents=True, exist_ok=True)
    base = (args.base_url or f"http://127.0.0.1:{args.port}").rstrip("/")

    launcher_bytes = b""
    if args.launcher_bin:
        launcher_bytes = Path(args.launcher_bin).read_bytes()

    releases_spec = [
        {
            "tag": "v0.2.0",
            "version": "0.2.0",
            "name": "Atualização 0.2.0 — O Despertar",
            "published_at": "2026-12-29T10:00:00Z",
            "prerelease": False,
            "body": """## Novidades
- Novo bioma: Cripta Esquecida, com salões de pedra e armadilhas de espinhos
- Chefe inédito: o Ceifador de Ossos, guardião da passagem para o Inferno
- Forja de runas: combine minérios raros para criar armas lendárias
## Correções
- Corrigida a iluminação das tochas em cavernas profundas
- Ajustes de desempenho na geração de mundos grandes
""",
        },
        {
            "tag": "v0.1.0",
            "version": "0.1.0",
            "name": "Mortalha 0.1.0 — Primeiro Sopro",
            "published_at": "2026-12-10T18:30:00Z",
            "prerelease": False,
            "body": """## Novidades
- Primeira versão pública de Mortalha
- Mundo gerado com floresta, deserto, neve, cavernas e o Inferno
- Inventário, baús, criação de itens e NPCs para começar a explorar
""",
        },
    ]

    releases = []
    for spec in releases_spec:
        version = spec["version"]
        tag = spec["tag"]
        pkg_dir = files_dir / tag
        pkg_dir.mkdir(parents=True, exist_ok=True)
        tar_bytes, manifest = build_package(version, tag, args.pad_kb * 1024)
        tar_path = pkg_dir / GAME_ASSET
        tar_path.write_bytes(tar_bytes)
        tar_sha = sha256_bytes(tar_bytes)

        assets = [
            {
                "name": GAME_ASSET,
                "browser_download_url": f"{base}/download/{tag}/{GAME_ASSET}",
                "size": len(tar_bytes),
                "digest": f"sha256:{tar_sha}",
            }
        ]
        if spec["tag"] == "v0.2.0" and launcher_bytes:
            ldir = files_dir / tag
            (ldir / LAUNCHER_ASSET).write_bytes(launcher_bytes)
            manifest["launcher"] = {
                "version": args.launcher_version,
                "asset": LAUNCHER_ASSET,
                "sha256": sha256_bytes(launcher_bytes),
            }
            assets.append(
                {
                    "name": LAUNCHER_ASSET,
                    "browser_download_url": f"{base}/download/{tag}/{LAUNCHER_ASSET}",
                    "size": len(launcher_bytes),
                    "digest": f"sha256:{sha256_bytes(launcher_bytes)}",
                }
            )
        manifest_bytes = json.dumps(manifest, indent=2, ensure_ascii=False).encode()
        (pkg_dir / MANIFEST_ASSET).write_bytes(manifest_bytes)
        assets.append(
            {
                "name": MANIFEST_ASSET,
                "browser_download_url": f"{base}/download/{tag}/{MANIFEST_ASSET}",
                "size": len(manifest_bytes),
                "digest": f"sha256:{sha256_bytes(manifest_bytes)}",
            }
        )
        releases.append(
            {
                "tag_name": tag,
                "name": spec["name"],
                "body": spec["body"],
                "draft": False,
                "prerelease": spec["prerelease"],
                "published_at": spec["published_at"],
                "html_url": f"https://github.com/{args.repo}/releases/tag/{tag}",
                "assets": assets,
            }
        )

    (out / "releases.json").write_text(json.dumps(releases, indent=2, ensure_ascii=False))
    print(f"mock gerado em {out}")
    for rel in releases:
        print(f"  {rel['tag_name']}: " + ", ".join(f"{a['name']} ({a['size']} B)" for a in rel["assets"]))


if __name__ == "__main__":
    main()
