-- Testes da lógica Lua do launcher.
-- Execute de qualquer lugar:  lua launcher/lua/tests/test_launcher.lua

local here = (arg and arg[0] or ""):match("^(.*)[/\\][^/\\]+$") or "."
local M = dofile(here .. "/../launcher.lua")
local cfg = dofile(here .. "/../config.lua")

local passed, failed = 0, 0
local function test(name, fn)
  local ok, err = pcall(fn)
  if ok then
    passed = passed + 1
    print("  ok   " .. name)
  else
    failed = failed + 1
    print("  FAIL " .. name .. "\n       " .. tostring(err))
  end
end

local function eq(a, b, msg)
  if a ~= b then
    error((msg or "valores diferentes") .. ": esperado " .. tostring(b) .. ", recebido " .. tostring(a), 2)
  end
end

local function truthy(v, msg)
  if not v then
    error(msg or "esperado valor verdadeiro", 2)
  end
end

print("== versões ==")
test("extract_version de tags comuns", function()
  eq(M.extract_version("v0.2.0"), "0.2.0")
  eq(M.extract_version("game-v1.4.0-beta.1"), "1.4.0-beta.1")
  eq(M.extract_version("release/2.0.0"), "2.0.0")
  eq(M.extract_version("0.1.0"), "0.1.0")
  eq(M.extract_version("sem-versao"), "sem-versao")
end)

test("version_compare básico", function()
  eq(M.version_compare("0.1.0", "0.1.0"), 0)
  eq(M.version_compare("0.2.0", "0.1.9"), 1)
  eq(M.version_compare("0.1.9", "0.2.0"), -1)
  eq(M.version_compare("1.0.0", "1.0"), 0)
  eq(M.version_compare("1.0.0", "0.99.99"), 1)
  eq(M.version_compare("0.10.0", "0.9.0"), 1)
  eq(M.version_compare("v0.2.0", "0.2.0"), 0)
end)

test("version_compare com pré-lançamento", function()
  eq(M.version_compare("0.2.0-beta.1", "0.2.0"), -1)
  eq(M.version_compare("0.2.0", "0.2.0-rc.1"), 1)
  eq(M.version_compare("0.2.0-beta.1", "0.2.0-beta.2"), -1)
  eq(M.version_compare("0.2.0-beta.2", "0.2.0-beta.10"), -1)
  eq(M.version_compare("0.2.0-alpha", "0.2.0-beta"), -1)
  eq(M.version_compare("0.2.0-beta", "0.2.0-beta.1"), -1)
end)

print("== formatação ==")
test("format_bytes pt-BR e en", function()
  eq(M.format_bytes(0, "pt-BR"), "0 B")
  eq(M.format_bytes(999, "pt-BR"), "999 B")
  eq(M.format_bytes(1024, "pt-BR"), "1,0 KB")
  eq(M.format_bytes(1024, "en"), "1.0 KB")
  eq(M.format_bytes(1536 * 1024, "pt-BR"), "1,5 MB")
  eq(M.format_bytes(12 * 1024 * 1024, "en"), "12.0 MB")
  eq(M.format_bytes(150 * 1024 * 1024, "pt-BR"), "150 MB")
  eq(M.format_bytes(2 * 1024 * 1024 * 1024, "en"), "2.0 GB")
end)

test("format_date", function()
  eq(M.format_date("2026-12-29T15:04:05Z", "pt-BR"), "29/12/2026")
  eq(M.format_date("2026-12-29T15:04:05Z", "en"), "2026-12-29")
  eq(M.format_date("", "pt-BR"), "")
end)

print("== notas de atualização ==")
test("parse_notes com seções e itens", function()
  local body = [[
## Novidades
- Nova camada: **Inferno** com minério de brasa
- Inventário ampliado para 40 espaços
* Sistema de craft com 3 estações
## Correções
- Corrigido travamento ao gerar mundos grandes
]]
  local secs = M.parse_notes(body, "Highlights")
  eq(#secs, 2)
  eq(secs[1].title, "Novidades")
  eq(#secs[1].items, 3)
  eq(secs[1].items[1], "Nova camada: Inferno com minério de brasa")
  eq(secs[1].items[2], "Inventário ampliado para 40 espaços")
  eq(secs[2].title, "Correções")
  eq(secs[2].items[1], "Corrigido travamento ao gerar mundos grandes")
end)

test("parse_notes sem títulos usa seção padrão", function()
  local secs = M.parse_notes("- item um\n- item dois\n", "Novidades")
  eq(#secs, 1)
  eq(secs[1].title, "Novidades")
  eq(#secs[1].items, 2)
end)

test("parse_notes com parágrafos e links", function()
  local secs = M.parse_notes("Primeira linha do parágrafo\nsegunda linha.\n\nVeja o [roadmap](https://exemplo.com) para mais.\n", "Novidades")
  eq(#secs, 1)
  eq(#secs[1].items, 2)
  eq(secs[1].items[1], "Primeira linha do parágrafo segunda linha.")
  eq(secs[1].items[2], "Veja o roadmap para mais.")
end)

test("parse_notes ignora comentários HTML e linhas vazias", function()
  local secs = M.parse_notes("<!-- rascunho -->\n## Nada\n<!-- só comentário -->\n", "Novidades")
  eq(#secs, 0)
end)

test("parse_notes numeradas e negrito", function()
  local secs = M.parse_notes("1. **Primeiro** passo\n2) Segundo passo\n", "Novidades")
  eq(#secs, 1)
  eq(secs[1].items[1], "Primeiro passo")
  eq(secs[1].items[2], "Segundo passo")
end)

print("== releases ==")
local function raw_release(overrides)
  local r = {
    tag_name = "v0.2.0",
    name = "Atualização 0.2.0 — O Despertar",
    body = "## Novidades\n- Novo bioma: Cripta\n## Correções\n- Ajustes de desempenho",
    draft = false,
    prerelease = false,
    published_at = "2026-12-29T10:00:00Z",
    html_url = "https://github.com/exemplo/mortalha/releases/tag/v0.2.0",
    assets = {
      { name = "mortalha-linux-x64.tar.gz", browser_download_url = "https://exemplo/mortalha-linux-x64.tar.gz", size = 1572864 },
      { name = "mortalha-windows-x64.zip", browser_download_url = "https://exemplo/mortalha-windows-x64.zip", size = 2097152 },
      { name = "manifest.json", browser_download_url = "https://exemplo/manifest.json", size = 512 },
      { name = "mortalha-launcher-linux-x64", browser_download_url = "https://exemplo/mortalha-launcher-linux-x64", size = 8388608 },
    },
  }
  for k, v in pairs(overrides or {}) do
    r[k] = v
  end
  return r
end

test("normalize_release escolhe assets da plataforma", function()
  local n = M.normalize_release(raw_release(), "linux", "x64", cfg, "pt-BR")
  eq(n.version, "0.2.0")
  eq(n.tag, "v0.2.0")
  eq(n.title, "Atualização 0.2.0 — O Despertar")
  eq(n.date, "29/12/2026")
  truthy(n.ready)
  eq(n.game_asset.name, "mortalha-linux-x64.tar.gz")
  eq(n.game_asset.size_label, "1,5 MB")
  eq(n.manifest_asset.name, "manifest.json")
  eq(n.launcher_asset.name, "mortalha-launcher-linux-x64")
  eq(#n.sections, 2)
  eq(n.sections[1].title, "Novidades")
  eq(n.sections[1].items[1], "Novo bioma: Cripta")
end)

test("normalize_release em inglês e plataforma sem pacote", function()
  local n = M.normalize_release(raw_release(), "windows", "x64", cfg, "en")
  eq(n.date, "2026-12-29")
  eq(n.game_asset.name, "mortalha-windows-x64.zip")
  eq(n.game_asset.size_label, "2.0 MB")
  eq(n.launcher_asset, nil) -- não há launcher do Windows nesta release
  local empty = raw_release({ assets = {} })
  local n2 = M.normalize_release(empty, "linux", "x64", cfg, "pt-BR")
  eq(n2.ready, false)
  eq(n2.game_asset, nil)
end)

test("normalize_releases ignora rascunhos", function()
  local list = { raw_release(), raw_release({ draft = true, tag_name = "v9.9.9" }) }
  local out = M.normalize_releases(list, "linux", "x64", cfg, "pt-BR")
  eq(#out, 1)
  eq(out[1].version, "0.2.0")
end)

test("normalize_releases coloca releases prontas primeiro", function()
  local list = {
    raw_release({ tag_name = "launcher-v0.1.0", assets = {} }),
    raw_release(),
  }
  local out = M.normalize_releases(list, "linux", "x64", cfg, "pt-BR")
  eq(#out, 2)
  eq(out[1].version, "0.2.0")
  eq(out[1].ready, true)
  eq(out[2].ready, false)
end)

print("== decisão do botão principal ==")
local function ctx(overrides)
  local c = {
    lang = "pt-BR",
    launcher_version = "0.1.0",
    installed_version = nil,
    installed_ok = false,
    latest_version = "0.2.0",
    latest_title = "Atualização 0.2.0 — O Despertar",
    latest_date = "29/12/2026",
    latest_size = "1,5 MB",
    latest_ready = true,
    has_release = true,
    launcher_latest = "0.1.0",
    launcher_available = true,
    check_state = "done",
    check_error = "",
    busy = "",
    running = false,
    repo = "exemplo/mortalha",
  }
  for k, v in pairs(overrides or {}) do
    c[k] = v
  end
  return c
end

test("sem jogo instalado e release pronta -> baixar e jogar", function()
  local d = M.decide(ctx())
  eq(d.primary, "install")
  eq(d.enabled, true)
  eq(d.tone, "play")
  eq(d.primary_label, "Baixar e jogar")
  eq(d.primary_sub, "Versão 0.2.0 • 1,5 MB")
  eq(d.badge, "NOVA VERSÃO • 0.2.0")
  eq(d.status_key, "not_installed")
  eq(d.version_installed, "—")
  eq(d.version_latest, "0.2.0")
  eq(d.banner, "")
end)

test("jogo desatualizado -> atualizar", function()
  local d = M.decide(ctx({ installed_version = "0.1.0", installed_ok = true }))
  eq(d.primary, "update")
  eq(d.enabled, true)
  eq(d.tone, "update")
  eq(d.primary_label, "Atualizar para 0.2.0")
  eq(d.primary_sub, "Novidades e correções • 1,5 MB")
  eq(d.status_key, "update")
  eq(d.status_text, "Atualização disponível")
  eq(d.version_installed, "0.1.0")
end)

test("jogo em dia -> jogar", function()
  local d = M.decide(ctx({ installed_version = "0.2.0", installed_ok = true }))
  eq(d.primary, "play")
  eq(d.primary_label, "Jogar")
  eq(d.primary_sub, "Versão 0.2.0")
  eq(d.badge, "INSTALADO")
  eq(d.status_text, "Pronto para jogar")
  eq(d.status_tone, "ok")
end)

test("instalado mais novo que a release -> jogar", function()
  local d = M.decide(ctx({ installed_version = "0.3.0", installed_ok = true }))
  eq(d.primary, "play")
end)

test("executando -> botão desabilitado", function()
  local d = M.decide(ctx({ installed_version = "0.2.0", installed_ok = true, running = true }))
  eq(d.primary, "running")
  eq(d.enabled, false)
  eq(d.primary_label, "Jogo em execução")
end)

test("baixando -> aguarde", function()
  local d = M.decide(ctx({ installed_version = "0.1.0", installed_ok = true, busy = "update" }))
  eq(d.primary, "wait")
  eq(d.enabled, false)
  eq(d.status_key, "installing")
end)

test("atualizando launcher -> aguarde", function()
  local d = M.decide(ctx({ installed_version = "0.2.0", installed_ok = true, busy = "launcher" }))
  eq(d.primary, "wait")
  eq(d.primary_label, "Atualizando launcher...")
  eq(d.status_text, "Atualizando o launcher...")
end)

test("verificando sem jogo -> aguarde", function()
  local d = M.decide(ctx({ check_state = "checking" }))
  eq(d.primary, "wait")
  eq(d.enabled, false)
end)

test("erro sem jogo -> tentar novamente", function()
  local d = M.decide(ctx({ check_state = "error", check_error = "rate limit", latest_ready = false, has_release = false, latest_version = nil }))
  eq(d.primary, "retry")
  eq(d.enabled, true)
  eq(d.tone, "danger")
  eq(d.status_key, "error")
  eq(d.status_sub, "rate limit")
end)

test("erro com jogo instalado -> jogar com aviso", function()
  local d = M.decide(ctx({ check_state = "error", check_error = "sem rede", latest_ready = false, has_release = false, latest_version = nil, installed_version = "0.2.0", installed_ok = true }))
  eq(d.primary, "play")
  eq(d.enabled, true)
  eq(d.hint, "Sem conexão com o GitHub — usando a versão instalada.")
  eq(d.status_sub, "Usando dados locais")
end)

test("sem releases e sem jogo -> indisponível com dica", function()
  local d = M.decide(ctx({ latest_ready = false, has_release = false, latest_version = nil }))
  eq(d.primary, "unavailable")
  eq(d.enabled, false)
  truthy(d.hint:find("exemplo/mortalha", 1, true), "a dica deve citar o repositório")
end)

test("release sem pacote para a plataforma -> indisponível", function()
  local d = M.decide(ctx({ latest_ready = false }))
  eq(d.primary, "unavailable")
  eq(d.enabled, false)
  eq(d.primary_sub, "A versão publicada não tem pacote para esta plataforma")
end)

test("launcher desatualizado gera aviso e ação", function()
  local d = M.decide(ctx({ installed_version = "0.2.0", installed_ok = true, launcher_latest = "0.2.0" }))
  eq(d.primary, "play")
  eq(d.banner, "Launcher 0.2.0 disponível — você está com o 0.1.0.")
  eq(d.banner_action, "update_launcher")
end)

test("launcher desatualizado sem pacote -> aviso sem ação", function()
  local d = M.decide(ctx({ installed_version = "0.2.0", installed_ok = true, launcher_latest = "0.2.0", launcher_available = false }))
  eq(d.banner_action, "")
  truthy(d.banner:find("sem pacote", 1, true))
end)

test("en: textos traduzidos", function()
  local d = M.decide(ctx({ lang = "en", latest_size = "1.5 MB" }))
  eq(d.primary_label, "Download and play")
  eq(d.primary_sub, "Version 0.2.0 • 1.5 MB")
  eq(d.status_text, "Waiting for install")
end)

print("== configurações e argumentos ==")
test("sanitize_settings aplica padrões e limites", function()
  local s = M.sanitize_settings(nil, cfg)
  eq(s.language, "pt-BR")
  eq(s.check_on_start, true)
  eq(s.minimize_on_play, false)
  eq(s.extra_args, "")

  local s2 = M.sanitize_settings({ language = "xx", check_on_start = false, minimize_on_play = true, extra_args = "  --a   --b  " }, cfg)
  eq(s2.language, "pt-BR")
  eq(s2.check_on_start, false)
  eq(s2.minimize_on_play, true)
  eq(s2.extra_args, "--a   --b")

  local long = string.rep("x", 900)
  local s3 = M.sanitize_settings({ extra_args = long }, cfg)
  eq(#s3.extra_args, 500)

  local s4 = M.sanitize_settings({ language = "en" }, cfg)
  eq(s4.language, "en")
end)

test("parse_extra_args com aspas e escapes", function()
  local a = M.parse_extra_args([[--modo-janela --titulo="Meu Mundo" --nome 'João da Silva' --path C:\Jogos]])
  eq(#a, 6)
  eq(a[1], "--modo-janela")
  eq(a[2], "--titulo=Meu Mundo")
  eq(a[3], "--nome")
  eq(a[4], "João da Silva")
  eq(a[5], "--path")
  eq(a[6], [[C:\Jogos]])
  local b = M.parse_extra_args([[--x="a \"b\" c" --vazio="" ]])
  eq(#b, 2)
  eq(b[1], [[--x=a "b" c]])
  eq(b[2], "--vazio=")
  local c = M.parse_extra_args("   ")
  eq(#c, 0)
end)

test("build_launch_args inclui versão", function()
  local args = M.build_launch_args({ extra_args = "--dev --escala=2" }, "0.2.0")
  eq(#args, 3)
  eq(args[1], "--dev")
  eq(args[2], "--escala=2")
  eq(args[3], "--launcher-version=0.2.0")
end)

test("platform_key", function()
  eq(M.platform_key("linux", "x64"), "linux_x64")
  eq(M.platform_key("windows", "x64"), "windows_x64")
end)

print("== textos ==")
test("pt-BR e en têm exatamente as mesmas chaves", function()
  local pt = M.strings("pt-BR")
  local en = M.strings("en")
  local npt, nen = 0, 0
  for k in pairs(pt) do
    npt = npt + 1
    truthy(en[k] ~= nil, "chave ausente em en: " .. k)
  end
  for k in pairs(en) do
    nen = nen + 1
    truthy(pt[k] ~= nil, "chave ausente em pt-BR: " .. k)
  end
  eq(npt, nen)
  truthy(npt > 100, "esperava mais de 100 textos, veio " .. npt)
end)

test("idioma desconhecido cai para pt-BR", function()
  eq(M.strings("xx").nav_home, "Início")
  eq(M.strings(nil).nav_settings, "Configurações")
end)

test("placeholders {n} são iguais nos dois idiomas", function()
  local pt = M.strings("pt-BR")
  local en = M.strings("en")
  for k, v in pairs(pt) do
    local function ph(s)
      local t = {}
      for n in s:gmatch("{(%d+)}") do
        t[#t + 1] = n
      end
      table.sort(t)
      return table.concat(t, ",")
    end
    eq(ph(v), ph(en[k]), "placeholders diferentes em " .. k)
  end
end)

print(string.format("\n%d teste(s) ok, %d falha(s)", passed, failed))
if failed > 0 then
  os.exit(1)
end
