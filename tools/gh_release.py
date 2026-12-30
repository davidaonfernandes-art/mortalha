#!/usr/bin/env python3
"""Ajudante mínimo para publicar releases no GitHub (sem dependências externas).

Usado por tools/publish.sh. Também funciona sozinho:

  tools/gh_release.py ensure --repo dono/repo --tag v0.1.0 --title "..." --notes notas.md
  tools/gh_release.py upload --repo dono/repo --tag v0.1.0 --file caminho [--name nome-no-asset]
  tools/gh_release.py list   --repo dono/repo

Token: variável GITHUB_TOKEN ou arquivo ~/.config/mortalha/github_token.
"""
import argparse
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

API = os.environ.get("MORTALHA_API_BASE", "https://api.github.com").rstrip("/")
UPLOAD = os.environ.get("MORTALHA_UPLOAD_BASE", "https://uploads.github.com").rstrip("/")
UA = "mortalha-publish"


def token() -> str:
    tok = os.environ.get("GITHUB_TOKEN", "").strip()
    if tok:
        return tok
    p = Path.home() / ".config" / "mortalha" / "github_token"
    if p.is_file():
        tok = p.read_text(encoding="utf-8").strip()
        if tok:
            return tok
    sys.exit("Erro: defina GITHUB_TOKEN ou crie ~/.config/mortalha/github_token")


def request(method: str, url: str, data: bytes | None = None, content_type: str | None = None) -> tuple[int, dict]:
    headers = {"Authorization": f"Bearer {token()}", "User-Agent": UA, "Accept": "application/vnd.github+json"}
    if content_type:
        headers["Content-Type"] = content_type
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=180) as r:
            body = r.read()
            return r.status, (json.loads(body) if body else {})
    except urllib.error.HTTPError as e:
        body = e.read()
        try:
            j = json.loads(body)
        except Exception:
            j = {"message": body.decode("utf-8", "replace")}
        return e.code, j
    except urllib.error.URLError as e:
        sys.exit(f"Erro de conexão com {url}: {e.reason}")


def find_release(repo: str, tag: str) -> dict | None:
    code, data = request("GET", f"{API}/repos/{repo}/releases/tags/{urllib.parse.quote(tag)}")
    if code == 200:
        return data
    if code == 404:
        return None
    sys.exit(f"Erro ao consultar release {tag}: {code} {data.get('message')}")


def cmd_ensure(a) -> None:
    notes = Path(a.notes).read_text(encoding="utf-8") if a.notes else ""
    payload = {
        "tag_name": a.tag,
        "name": a.title,
        "body": notes,
        "draft": False,
        "prerelease": a.prerelease,
    }
    rel = find_release(a.repo, a.tag)
    if rel is None:
        payload["target_commitish"] = a.target
        code, data = request("POST", f"{API}/repos/{a.repo}/releases", json.dumps(payload).encode(), "application/json")
        if code not in (200, 201):
            sys.exit(f"Erro ao criar release {a.tag}: {code} {data.get('message')}")
        print(f"release {a.tag} criada (id {data['id']})")
    else:
        code, data = request("PATCH", f"{API}/repos/{a.repo}/releases/{rel['id']}", json.dumps(payload).encode(), "application/json")
        if code != 200:
            sys.exit(f"Erro ao atualizar release {a.tag}: {code} {data.get('message')}")
        print(f"release {a.tag} atualizada (id {data['id']})")


def cmd_upload(a) -> None:
    rel = find_release(a.repo, a.tag)
    if rel is None:
        sys.exit(f"Erro: release {a.tag} não existe; rode 'ensure' antes")
    name = a.name or Path(a.file).name
    for asset in rel.get("assets", []):
        if asset["name"] == name:
            code, data = request("DELETE", f"{API}/repos/{a.repo}/releases/assets/{asset['id']}")
            if code not in (204, 200, 404):
                sys.exit(f"Erro ao remover asset antigo {name}: {code} {data.get('message')}")
            print(f"  asset antigo removido: {name}")
    path = Path(a.file)
    size = path.stat().st_size
    with open(path, "rb") as f:
        code, data = request(
            "POST",
            f"{UPLOAD}/repos/{a.repo}/releases/{rel['id']}/assets?name={urllib.parse.quote(name)}",
            f.read(),
            "application/octet-stream",
        )
    if code not in (200, 201):
        sys.exit(f"Erro ao enviar {name}: {code} {data.get('message')}")
    print(f"  enviado: {data.get('name')} ({size} bytes) -> {data.get('browser_download_url')}")


def cmd_list(a) -> None:
    code, data = request("GET", f"{API}/repos/{a.repo}/releases?per_page=30")
    if code != 200:
        sys.exit(f"Erro ao listar releases: {code} {data.get('message')}")
    for rel in data:
        assets = ", ".join(f"{x['name']} ({x['size']} B)" for x in rel.get("assets", [])) or "sem assets"
        print(f"{rel['tag_name']:<24} {rel['name']}  [{assets}]")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)

    e = sub.add_parser("ensure", help="cria ou atualiza uma release")
    e.add_argument("--repo", required=True)
    e.add_argument("--tag", required=True)
    e.add_argument("--title", required=True)
    e.add_argument("--notes", default="")
    e.add_argument("--target", default="main")
    e.add_argument("--prerelease", action="store_true")
    e.set_defaults(fn=cmd_ensure)

    u = sub.add_parser("upload", help="envia (ou substitui) um asset da release")
    u.add_argument("--repo", required=True)
    u.add_argument("--tag", required=True)
    u.add_argument("--file", required=True)
    u.add_argument("--name", default="")
    u.set_defaults(fn=cmd_upload)

    l = sub.add_parser("list", help="lista as releases")
    l.add_argument("--repo", required=True)
    l.set_defaults(fn=cmd_list)

    a = ap.parse_args()
    a.fn(a)


if __name__ == "__main__":
    main()
