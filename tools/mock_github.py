#!/usr/bin/env python3
"""Servidor HTTP local que imita a API de releases do GitHub.

Usado apenas para testes de ponta a ponta do launcher (sem tocar no GitHub).

Rotas:
  GET /repos/<dono>/<repo>/releases       -> conteúdo de releases.json
  GET /download/<tag>/<asset>             -> arquivo em files/<tag>/<asset>
  qualquer outra coisa                    -> 404 {"message": "Not Found"}

Opções:
  --dir <pasta>     pasta gerada por tools/make_fake_release.py (padrão: /tmp/opencode/mockgh)
  --port <porta>    porta (padrão: 8099)
  --repo <dono/repo> repositório aceito (padrão: dono/mortalha)
  --delay <seg>     pausa entre blocos de 32 KB no download (para ver a barra de progresso)
  --fail            responde 503 na listagem de releases (simula GitHub fora do ar)
"""
import argparse
import json
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class Handler(BaseHTTPRequestHandler):
    server_version = "MockGitHub/1.0"
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        if self.server.verbose:
            print("[mock]", fmt % args, flush=True)

    def send_json(self, code, obj):
        data = json.dumps(obj, ensure_ascii=False).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path
        root: Path = self.server.root

        if path.startswith("/repos/") and path.endswith("/releases"):
            repo = path[len("/repos/") : -len("/releases")]
            if self.server.fail:
                return self.send_json(503, {"message": "Service Unavailable (simulado pelo mock)"})
            if repo != self.server.repo:
                return self.send_json(404, {"message": "Not Found"})
            data = json.loads((root / "releases.json").read_text(encoding="utf-8"))
            return self.send_json(200, data)

        if path.startswith("/download/"):
            rest = path[len("/download/") :]
            parts = rest.split("/", 1)
            if len(parts) != 2 or any(p in ("", ".", "..") or "\\" in p for p in parts):
                return self.send_json(404, {"message": "Not Found"})
            fp = root / "files" / parts[0] / parts[1]
            try:
                fp = fp.resolve()
                fp.relative_to((root / "files").resolve())
            except Exception:
                return self.send_json(404, {"message": "Not Found"})
            if not fp.is_file():
                return self.send_json(404, {"message": "Not Found"})
            data = fp.read_bytes()
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            chunk = 32768
            for i in range(0, len(data), chunk):
                try:
                    self.wfile.write(data[i : i + chunk])
                    self.wfile.flush()
                except (BrokenPipeError, ConnectionResetError):
                    return
                if self.server.delay:
                    time.sleep(self.server.delay)
            return

        return self.send_json(404, {"message": "Not Found"})


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--dir", default="/tmp/opencode/mockgh")
    ap.add_argument("--port", type=int, default=8099)
    ap.add_argument("--repo", default="dono/mortalha")
    ap.add_argument("--delay", type=float, default=0.0)
    ap.add_argument("--fail", action="store_true")
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()

    root = Path(args.dir)
    if not (root / "releases.json").is_file():
        raise SystemExit(f"releases.json não encontrado em {root}; rode tools/make_fake_release.py antes")

    httpd = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    httpd.root = root
    httpd.repo = args.repo
    httpd.delay = args.delay
    httpd.fail = args.fail
    httpd.verbose = not args.quiet
    print(f"mock GitHub em http://127.0.0.1:{args.port} (repo {args.repo}, dir {root})", flush=True)
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
