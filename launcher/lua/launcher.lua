-- Mortalha Launcher — lógica em Lua.
-- Este módulo é puro: recebe tabelas, devolve tabelas. O Rust cuida de rede,
-- disco e interface; aqui ficam idiomas, decisões de atualização, comparação
-- de versões, leitura das notas de atualização e argumentos de inicialização.
--
-- Testes: launcher/lua/tests/test_launcher.lua

local M = {}

M._VERSION = "0.1.0"

-- ─────────────────────────────────────────────────────────────────────────────
-- Textos (pt-BR e en)
-- ─────────────────────────────────────────────────────────────────────────────

local STRINGS = {
  ["pt-BR"] = {
    nav_home = "Início",
    nav_news = "Novidades",
    nav_settings = "Configurações",
    nav_logs = "Registros",

    title_launcher = "LAUNCHER",
    tagline = "Sob a mortalha, o mundo se refaz.",
    window_title = "Mortalha Launcher",
    sidebar_online = "Conectado ao GitHub",
    sidebar_offline = "Sem conexão",
    sidebar_checking = "Verificando...",
    sidebar_version_prefix = "Launcher",

    page_home_eyebrow = "INÍCIO",
    page_home_title = "Início",
    page_home_sub = "Seu portal para o mundo de Mortalha.",
    page_news_eyebrow = "DIÁRIO DE ATUALIZAÇÕES",
    page_news_title = "Novidades",
    page_news_sub = "Notas de atualização publicadas no GitHub Releases.",
    page_settings_eyebrow = "PREFERÊNCIAS",
    page_settings_title = "Configurações",
    page_settings_sub = "Ajuste como o launcher baixa, atualiza e inicia o jogo.",
    page_logs_eyebrow = "DIAGNÓSTICO",
    page_logs_title = "Registros",
    page_logs_sub = "Acompanhe o que o launcher e o jogo estão fazendo.",

    card_installed = "VERSÃO INSTALADA",
    card_latest = "ÚLTIMA VERSÃO",
    card_status = "ESTADO",
    card_installed_sub_ok = "Executável verificado",
    card_installed_sub_none = "Baixe para começar",
    card_latest_sub = "Publicada em {0}",
    card_latest_sub_none = "Aguardando publicação",

    status_ready = "Pronto para jogar",
    status_update = "Atualização disponível",
    status_not_installed = "Aguardando instalação",
    status_checking = "Verificando atualizações",
    status_error = "Não foi possível verificar",
    status_installing = "Instalando...",
    status_running = "Jogo em execução",
    status_unavailable = "Sem versão publicada",
    status_launcher_updating = "Atualizando o launcher...",
    status_ready_sub = "Tudo em dia",
    status_update_sub = "Pacote com {0}",
    status_installing_sub = "Logo o botão Jogar aparece",
    status_running_sub = "Aproveite a exploração",
    status_offline_sub = "Usando dados locais",
    status_not_installed_sub = "Baixe pelo botão principal",
    status_unavailable_sub = "Aguardando primeira publicação",
    status_checking_sub = "Consultando o GitHub",
    status_launcher_sub = "O launcher vai reiniciar",
    not_installed = "Não instalado",
    no_value = "—",

    btn_play = "Jogar",
    btn_play_sub = "Versão {0}",
    btn_install = "Baixar e jogar",
    btn_install_sub = "Versão {0} • {1}",
    btn_update = "Atualizar para {0}",
    btn_update_sub = "Novidades e correções • {0}",
    btn_running = "Jogo em execução",
    btn_running_sub = "Boa sorte nas profundezas",
    btn_wait = "Aguarde...",
    btn_wait_sub = "Preparando os arquivos",
    btn_launcher_wait = "Atualizando launcher...",
    btn_launcher_wait_sub = "O launcher vai reiniciar sozinho",
    btn_checking = "Verificando...",
    btn_checking_sub = "Buscando a versão mais recente",
    btn_retry = "Tentar novamente",
    btn_retry_sub = "Verificar atualizações",
    btn_unavailable = "Indisponível",
    btn_unavailable_sub = "Nenhuma versão publicada ainda",
    btn_no_asset_sub = "A versão publicada não tem pacote para esta plataforma",

    hint_offline = "Sem conexão com o GitHub — usando a versão instalada.",
    hint_offline_retry = "Verifique sua internet e tente de novo.",
    hint_no_release = "Assim que a primeira versão for publicada em {0}, ela aparece aqui.",

    badge_new = "NOVA VERSÃO • {0}",
    badge_installed = "INSTALADO",
    badge_ready = "PRONTO",
    badge_installing = "INSTALANDO",
    badge_running = "EM JOGO",
    badge_unavailable = "SEM VERSÃO",

    hero_default_title = "Mortalha",
    hero_sub = "Cave, construa, forje e sobreviva até o Inferno.",

    launcher_banner = "Launcher {0} disponível — você está com o {1}.",
    launcher_banner_no_asset = "Launcher {0} disponível, mas ainda sem pacote para esta plataforma.",
    banner_update_launcher = "Atualizar launcher",

    check_updates = "Verificar atualizações",
    checking = "Verificando...",
    checked_at = "Verificado às {0}",
    see_all_news = "Ver todas as novidades",
    latest_notes = "NOVIDADES DA VERSÃO {0}",
    latest_notes_generic = "NOVIDADES",
    latest_notes_empty = "Esta versão ainda não tem notas publicadas.",

    progress_downloading = "Baixando {0}",
    progress_downloading_launcher = "Baixando o launcher {0}",
    progress_verifying = "Verificando integridade dos arquivos...",
    progress_extracting = "Extraindo arquivos...",
    progress_finishing = "Finalizando instalação...",
    progress_starting = "Iniciando...",
    progress_bytes = "{0} de {1}",

    news_empty_title = "Nada por aqui ainda",
    news_empty_text = "Quando uma versão for publicada no GitHub Releases, as notas de atualização aparecem nesta página.",
    news_current = "ATUAL",
    news_open_github = "Abrir no GitHub",
    news_prerelease = "PRÉVIA",
    news_notes_empty = "Sem notas para esta versão.",
    news_section_default = "Novidades",
    offline_news = "Sem conexão — mostrando as últimas novidades carregadas.",

    settings_check_on_start = "Verificar atualizações ao abrir",
    settings_check_on_start_hint = "Consulta o GitHub Releases assim que o launcher inicia.",
    settings_minimize = "Minimizar o launcher ao jogar",
    settings_minimize_hint = "O jogo ganha a tela inteira e o launcher vai para a barra de tarefas.",
    settings_extra_args = "Argumentos extras do jogo",
    settings_extra_args_hint = "Repassados ao executável do jogo. Separe por espaços; use aspas para argumentos com espaço.",
    settings_extra_args_placeholder = "--modo-janela --escala=2",
    settings_language = "Idioma",
    settings_language_hint = "Muda os textos do launcher na hora.",
    settings_folder = "Pasta de instalação",
    settings_folder_hint = "Onde as versões do jogo são baixadas e guardadas.",
    settings_open_folder = "Abrir pasta",
    settings_copy_path = "Copiar caminho",
    settings_saved = "Configurações salvas.",
    settings_saved_hint = "As alterações são salvas automaticamente.",
    settings_section_general = "GERAL",
    settings_section_game = "JOGO E INSTALAÇÃO",
    settings_section_about = "SOBRE",

    logs_tab_launcher = "Launcher",
    logs_tab_game = "Jogo",
    logs_empty_launcher = "Nada registrado ainda. Verificações e atualizações aparecem aqui.",
    logs_empty_game = "O jogo ainda não foi iniciado por este launcher.",
    logs_copy = "Copiar",
    logs_open_folder = "Abrir pasta de logs",
    logs_clear = "Limpar visualização",
    logs_lines = "{0} linhas",
    logs_game_hint = "A saída do jogo também é gravada em game.log.",

    toast_update_installed = "Versão {0} instalada. Bom jogo!",
    toast_update_failed = "Falha na atualização: {0}",
    toast_check_nothing_new = "Tudo em dia — nenhuma versão nova.",
    toast_check_found = "Nova versão disponível: {0}",
    toast_check_failed = "Não foi possível verificar atualizações: {0}",
    toast_game_started = "Mortalha iniciada.",
    toast_game_exited = "Jogo encerrado (código {0}).",
    toast_game_failed = "Não foi possível iniciar o jogo: {0}",
    toast_launcher_downloaded = "Launcher {0} baixado. Reiniciando...",
    toast_launcher_download_failed = "Falha ao atualizar o launcher: {0}",
    toast_launcher_applied = "Launcher atualizado para {0}.",
    toast_copied = "Copiado para a área de transferência.",
    toast_folder_open_failed = "Não foi possível abrir a pasta: {0}",

    title_minimize = "Minimizar",
    title_close = "Fechar",
    footer_made = "Rust + Lua • atualizações via GitHub Releases",
    repo_label = "Repositório",
    release_notes_of = "Notas de {0}",
    unknown_error = "erro desconhecido",
  },
  ["en"] = {
    nav_home = "Home",
    nav_news = "What's new",
    nav_settings = "Settings",
    nav_logs = "Logs",

    title_launcher = "LAUNCHER",
    tagline = "Beneath the shroud, the world is remade.",
    window_title = "Mortalha Launcher",
    sidebar_online = "Connected to GitHub",
    sidebar_offline = "Offline",
    sidebar_checking = "Checking...",
    sidebar_version_prefix = "Launcher",

    page_home_eyebrow = "HOME",
    page_home_title = "Home",
    page_home_sub = "Your gateway into the world of Mortalha.",
    page_news_eyebrow = "UPDATE JOURNAL",
    page_news_title = "What's new",
    page_news_sub = "Release notes published on GitHub Releases.",
    page_settings_eyebrow = "PREFERENCES",
    page_settings_title = "Settings",
    page_settings_sub = "Tune how the launcher downloads, updates and starts the game.",
    page_logs_eyebrow = "DIAGNOSTICS",
    page_logs_title = "Logs",
    page_logs_sub = "Follow what the launcher and the game are doing.",

    card_installed = "INSTALLED VERSION",
    card_latest = "LATEST VERSION",
    card_status = "STATUS",
    card_installed_sub_ok = "Executable verified",
    card_installed_sub_none = "Download to begin",
    card_latest_sub = "Published on {0}",
    card_latest_sub_none = "Waiting for a release",

    status_ready = "Ready to play",
    status_update = "Update available",
    status_not_installed = "Waiting for install",
    status_checking = "Checking for updates",
    status_error = "Could not check",
    status_installing = "Installing...",
    status_running = "Game running",
    status_unavailable = "No release published",
    status_launcher_updating = "Updating the launcher...",
    status_ready_sub = "All up to date",
    status_update_sub = "Package with {0}",
    status_installing_sub = "The Play button shows up soon",
    status_running_sub = "Enjoy the exploration",
    status_offline_sub = "Using local data",
    status_not_installed_sub = "Download with the main button",
    status_unavailable_sub = "Waiting for the first release",
    status_checking_sub = "Asking GitHub",
    status_launcher_sub = "The launcher will restart",
    not_installed = "Not installed",
    no_value = "—",

    btn_play = "Play",
    btn_play_sub = "Version {0}",
    btn_install = "Download and play",
    btn_install_sub = "Version {0} • {1}",
    btn_update = "Update to {0}",
    btn_update_sub = "News and fixes • {0}",
    btn_running = "Game running",
    btn_running_sub = "Good luck in the depths",
    btn_wait = "Please wait...",
    btn_wait_sub = "Preparing files",
    btn_launcher_wait = "Updating launcher...",
    btn_launcher_wait_sub = "The launcher will restart by itself",
    btn_checking = "Checking...",
    btn_checking_sub = "Looking for the latest version",
    btn_retry = "Try again",
    btn_retry_sub = "Check for updates",
    btn_unavailable = "Unavailable",
    btn_unavailable_sub = "No release published yet",
    btn_no_asset_sub = "The published release has no package for this platform",

    hint_offline = "No connection to GitHub — using the installed version.",
    hint_offline_retry = "Check your connection and try again.",
    hint_no_release = "As soon as the first release is published in {0}, it shows up here.",

    badge_new = "NEW VERSION • {0}",
    badge_installed = "INSTALLED",
    badge_ready = "READY",
    badge_installing = "INSTALLING",
    badge_running = "IN GAME",
    badge_unavailable = "NO RELEASE",

    hero_default_title = "Mortalha",
    hero_sub = "Dig, build, craft and survive all the way to Hell.",

    launcher_banner = "Launcher {0} is available — you are on {1}.",
    launcher_banner_no_asset = "Launcher {0} is available, but there is no package for this platform yet.",
    banner_update_launcher = "Update launcher",

    check_updates = "Check for updates",
    checking = "Checking...",
    checked_at = "Checked at {0}",
    see_all_news = "See all news",
    latest_notes = "WHAT'S NEW IN {0}",
    latest_notes_generic = "WHAT'S NEW",
    latest_notes_empty = "This release has no notes yet.",

    progress_downloading = "Downloading {0}",
    progress_downloading_launcher = "Downloading launcher {0}",
    progress_verifying = "Verifying file integrity...",
    progress_extracting = "Extracting files...",
    progress_finishing = "Finishing installation...",
    progress_starting = "Starting...",
    progress_bytes = "{0} of {1}",

    news_empty_title = "Nothing here yet",
    news_empty_text = "Once a release is published on GitHub Releases, its notes show up on this page.",
    news_current = "CURRENT",
    news_open_github = "Open on GitHub",
    news_prerelease = "PREVIEW",
    news_notes_empty = "No notes for this release.",
    news_section_default = "Highlights",
    offline_news = "Offline — showing the last loaded news.",

    settings_check_on_start = "Check for updates on startup",
    settings_check_on_start_hint = "Queries GitHub Releases as soon as the launcher starts.",
    settings_minimize = "Minimize the launcher while playing",
    settings_minimize_hint = "The game gets the full screen and the launcher goes to the taskbar.",
    settings_extra_args = "Extra game arguments",
    settings_extra_args_hint = "Passed through to the game executable. Separate with spaces; quote arguments that contain spaces.",
    settings_extra_args_placeholder = "--windowed --scale=2",
    settings_language = "Language",
    settings_language_hint = "Changes the launcher texts instantly.",
    settings_folder = "Installation folder",
    settings_folder_hint = "Where game versions are downloaded and stored.",
    settings_open_folder = "Open folder",
    settings_copy_path = "Copy path",
    settings_saved = "Settings saved.",
    settings_saved_hint = "Changes are saved automatically.",
    settings_section_general = "GENERAL",
    settings_section_game = "GAME AND INSTALLATION",
    settings_section_about = "ABOUT",

    logs_tab_launcher = "Launcher",
    logs_tab_game = "Game",
    logs_empty_launcher = "Nothing logged yet. Checks and updates show up here.",
    logs_empty_game = "The game has not been started by this launcher yet.",
    logs_copy = "Copy",
    logs_open_folder = "Open logs folder",
    logs_clear = "Clear view",
    logs_lines = "{0} lines",
    logs_game_hint = "Game output is also written to game.log.",

    toast_update_installed = "Version {0} installed. Have fun!",
    toast_update_failed = "Update failed: {0}",
    toast_check_nothing_new = "All up to date — no new version.",
    toast_check_found = "New version available: {0}",
    toast_check_failed = "Could not check for updates: {0}",
    toast_game_started = "Mortalha started.",
    toast_game_exited = "Game closed (code {0}).",
    toast_game_failed = "Could not start the game: {0}",
    toast_launcher_downloaded = "Launcher {0} downloaded. Restarting...",
    toast_launcher_download_failed = "Launcher update failed: {0}",
    toast_launcher_applied = "Launcher updated to {0}.",
    toast_copied = "Copied to the clipboard.",
    toast_folder_open_failed = "Could not open the folder: {0}",

    title_minimize = "Minimize",
    title_close = "Close",
    footer_made = "Rust + Lua • updates via GitHub Releases",
    repo_label = "Repository",
    release_notes_of = "Notes for {0}",
    unknown_error = "unknown error",
  },
}

local function normalize_lang(lang)
  if type(lang) == "string" and STRINGS[lang] then
    return lang
  end
  return "pt-BR"
end

-- Devolve uma cópia da tabela de textos do idioma pedido (pt-BR como reserva).
function M.strings(lang)
  lang = normalize_lang(lang)
  local out = {}
  for k, v in pairs(STRINGS["pt-BR"]) do
    out[k] = v
  end
  for k, v in pairs(STRINGS[lang]) do
    out[k] = v
  end
  return out
end

-- ─────────────────────────────────────────────────────────────────────────────
-- Utilidades
-- ─────────────────────────────────────────────────────────────────────────────

-- Substitui {0}, {1}, ... pelos argumentos extras (índice a partir de zero).
local function fmt(template, ...)
  local args = { ... }
  local out = tostring(template or "")
  out = out:gsub("{(%d+)}", function(i)
    local idx = tonumber(i) + 1
    local v = args[idx]
    if v == nil then
      return "{" .. i .. "}"
    end
    return tostring(v)
  end)
  return out
end

local function trim(s)
  s = tostring(s or "")
  return (s:gsub("^%s+", ""):gsub("%s+$", ""))
end

local function decimal_sep(lang)
  if normalize_lang(lang) == "en" then
    return "."
  end
  return ","
end

-- 1536 -> "1,5 KB" (pt-BR) / "1.5 KB" (en)
function M.format_bytes(n, lang)
  n = tonumber(n) or 0
  if n < 0 then
    n = 0
  end
  local units = { "B", "KB", "MB", "GB", "TB" }
  local i = 1
  local value = n
  while value >= 1024 and i < #units do
    value = value / 1024
    i = i + 1
  end
  if i == 1 then
    return string.format("%d %s", math.floor(value + 0.5), units[i])
  end
  local text
  if value >= 100 then
    text = string.format("%.0f", value)
  else
    text = string.format("%.1f", value)
  end
  if decimal_sep(lang) == "," then
    text = text:gsub("%.", ",")
  end
  return text .. " " .. units[i]
end

-- "2026-12-29T15:04:05Z" -> "29/12/2026" (pt-BR) / "2026-12-29" (en)
function M.format_date(iso, lang)
  local y, m, d = tostring(iso or ""):match("^(%d%d%d%d)%-(%d%d)%-(%d%d)")
  if not y then
    return ""
  end
  if normalize_lang(lang) == "en" then
    return y .. "-" .. m .. "-" .. d
  end
  return d .. "/" .. m .. "/" .. y
end

-- ─────────────────────────────────────────────────────────────────────────────
-- Versões
-- ─────────────────────────────────────────────────────────────────────────────

-- Extrai a versão de tags como "v0.2.0", "game-v0.2.0", "release/1.4.0-beta.1".
function M.extract_version(tag)
  local s = trim(tag)
  local found = s:match("([vV]?%d[%w%.%-%+]*)%s*$")
  if not found then
    return s
  end
  return (found:gsub("^[vV]", ""))
end

local function parse_version(v)
  local s = trim(v):gsub("^[vV]", "")
  local core, pre = s:match("^([^%-%+]+)%-?([^%+]*)")
  local nums = {}
  for n in tostring(core or ""):gmatch("%d+") do
    nums[#nums + 1] = tonumber(n)
  end
  while #nums < 3 do
    nums[#nums + 1] = 0
  end
  if pre == "" then
    pre = nil
  end
  return nums, pre
end

local function compare_prerelease(a, b)
  if a == nil and b == nil then
    return 0
  end
  if a == nil then
    return 1 -- sem pré-lançamento vem depois
  end
  if b == nil then
    return -1
  end
  local ai, bi = {}, {}
  for part in a:gmatch("[^%.]+") do
    ai[#ai + 1] = part
  end
  for part in b:gmatch("[^%.]+") do
    bi[#bi + 1] = part
  end
  local n = math.max(#ai, #bi)
  for i = 1, n do
    local x, y = ai[i], bi[i]
    if x == nil then
      return -1
    end
    if y == nil then
      return 1
    end
    local xn, yn = tonumber(x), tonumber(y)
    if xn and yn then
      if xn ~= yn then
        return xn < yn and -1 or 1
      end
    elseif xn then
      return -1 -- identificador numérico tem precedência menor
    elseif yn then
      return 1
    elseif x ~= y then
      return x < y and -1 or 1
    end
  end
  return 0
end

-- Compara versões no estilo semver. Devolve -1, 0 ou 1.
function M.version_compare(a, b)
  local an, ap = parse_version(a)
  local bn, bp = parse_version(b)
  for i = 1, math.max(#an, #bn) do
    local x, y = an[i] or 0, bn[i] or 0
    if x ~= y then
      return x < y and -1 or 1
    end
  end
  return compare_prerelease(ap, bp)
end

-- ─────────────────────────────────────────────────────────────────────────────
-- Notas de atualização (markdown simples)
-- ─────────────────────────────────────────────────────────────────────────────

local function clean_inline(s)
  s = tostring(s or "")
  s = s:gsub("<!%-%-.-%-%->", "")
  s = s:gsub("%[([^%]]+)%]%([^%)]+%)", "%1")
  s = s:gsub("%*%*(.-)%*%*", "%1")
  s = s:gsub("__(.-)__", "%1")
  s = s:gsub("`(.-)`", "%1")
  s = s:gsub("~~(.-)~~", "%1")
  s = trim(s)
  return s
end

-- Converte o corpo markdown de uma release em seções com itens.
--   "## Novidades\n- item\n## Correções\n- item" -> seções
function M.parse_notes(body, default_title)
  local sections = {}
  local current = nil
  local paragraph = nil

  local function flush_paragraph()
    if paragraph then
      local text = clean_inline(table.concat(paragraph, " "))
      if text ~= "" then
        current.items[#current.items + 1] = text
      end
      paragraph = nil
    end
  end

  local function ensure_section(title)
    if current and #current.items == 0 and not paragraph then
      current.title = title
      return current
    end
    if current and trim(current.title) == trim(title) then
      return current
    end
    flush_paragraph()
    current = { title = title, items = {} }
    sections[#sections + 1] = current
    return current
  end

  for raw_line in (tostring(body or "") .. "\n"):gmatch("(.-)\r?\n") do
    local line = trim(raw_line)
    if line == "" then
      flush_paragraph()
    elseif line:match("^<!%-%-") then -- comentário HTML: ignora
      flush_paragraph()
    elseif line:match("^#+%s*") then
      flush_paragraph()
      local heading = clean_inline(line:gsub("^#+%s*", ""))
      heading = heading:gsub("[:%s]+$", "")
      if heading ~= "" then
        if current and #current.items == 0 and not paragraph and current.title == default_title then
          current.title = heading
        else
          current = { title = heading, items = {} }
          sections[#sections + 1] = current
        end
      end
    elseif line:match("^[%-%*%+]%s+") or line:match("^%d+[%.%)]%s+") then
      flush_paragraph()
      if not current then
        ensure_section(default_title)
      end
      local item = clean_inline(line:gsub("^[%-%*%+]%s+", ""):gsub("^%d+[%.%)]%s+", ""))
      if item ~= "" then
        current.items[#current.items + 1] = item
      end
    else
      if not current then
        ensure_section(default_title)
      end
      paragraph = paragraph or {}
      paragraph[#paragraph + 1] = line
    end
  end
  flush_paragraph()

  local out = {}
  for _, sec in ipairs(sections) do
    if #sec.items > 0 then
      out[#out + 1] = { title = sec.title, items = sec.items }
    end
  end
  return out
end

-- ─────────────────────────────────────────────────────────────────────────────
-- Releases
-- ─────────────────────────────────────────────────────────────────────────────

local function platform_key(os_name, arch)
  return tostring(os_name or "linux") .. "_" .. tostring(arch or "x64")
end

local function index_assets(assets)
  local by_name = {}
  for _, a in ipairs(assets or {}) do
    if type(a) == "table" and type(a.name) == "string" then
      by_name[a.name] = a
    end
  end
  return by_name
end

local function pick_asset(by_name, name, lang)
  if type(name) ~= "string" then
    return nil
  end
  local a = by_name[name]
  if not a then
    return nil
  end
  local size = tonumber(a.size) or 0
  return {
    name = a.name,
    url = a.browser_download_url or a.url or "",
    size = size,
    size_label = M.format_bytes(size, lang),
    digest = a.digest,
  }
end

-- Normaliza uma release crua da API do GitHub para o formato usado pela interface.
function M.normalize_release(raw, os_name, arch, cfg, lang)
  lang = normalize_lang(lang)
  local S = M.strings(lang)
  local r = raw or {}
  local by_name = index_assets(r.assets)
  local assets = (cfg and cfg.assets) or {}
  local pkey = platform_key(os_name, arch)
  local game_name = assets.game and assets.game[pkey]
  local launcher_name = assets.launcher and assets.launcher[pkey]
  local version = M.extract_version(r.tag_name)
  local tag = trim(r.tag_name)
  local title = trim(r.name)
  if title == "" then
    title = S.hero_default_title .. " " .. version
  end
  local sections = M.parse_notes(r.body or "", S.news_section_default)
  local game_asset = pick_asset(by_name, game_name, lang)
  local manifest_asset = pick_asset(by_name, assets.manifest, lang)
  local launcher_asset = pick_asset(by_name, launcher_name, lang)
  return {
    tag = tag,
    version = version,
    title = title,
    date = M.format_date(r.published_at, lang),
    published_at = r.published_at or "",
    body = r.body or "",
    url = r.html_url or "",
    prerelease = r.prerelease == true,
    sections = sections,
    game_asset = game_asset,
    manifest_asset = manifest_asset,
    launcher_asset = launcher_asset,
    ready = game_asset ~= nil and manifest_asset ~= nil,
    size_label = game_asset and game_asset.size_label or "",
  }
end

-- Normaliza uma lista de releases. Mantém a ordem recebida, mas coloca as
-- releases com pacote para esta plataforma primeiro (assim uma release só
-- do launcher, por exemplo, não esconde a versão mais recente do jogo).
function M.normalize_releases(list, os_name, arch, cfg, lang)
  local ready, pending = {}, {}
  for _, raw in ipairs(list or {}) do
    if type(raw) == "table" and raw.draft ~= true then
      local n = M.normalize_release(raw, os_name, arch, cfg, lang)
      if n.ready then
        ready[#ready + 1] = n
      else
        pending[#pending + 1] = n
      end
    end
  end
  for _, n in ipairs(pending) do
    ready[#ready + 1] = n
  end
  return ready
end

-- ─────────────────────────────────────────────────────────────────────────────
-- Decisão do botão principal / estado da tela inicial
-- ─────────────────────────────────────────────────────────────────────────────

-- ctx = {
--   lang, launcher_version,
--   installed_version (nil|string), installed_ok (bool),
--   latest_version (nil|string), latest_title, latest_date, latest_size,
--   latest_ready (bool), has_release (bool), has_news (bool),
--   launcher_latest (nil|string), launcher_available (bool),
--   check_state = "idle"|"checking"|"done"|"error", check_error,
--   busy = ""|"update"|"launcher", running (bool), repo,
-- }
-- Devolve tudo o que a tela inicial precisa para desenhar o botão, o selo,
-- os cartões de status e o aviso de launcher desatualizado.
function M.decide(ctx)
  local c = ctx or {}
  local lang = normalize_lang(c.lang)
  local S = M.strings(lang)
  local installed = c.installed_version
  local installed_ok = c.installed_ok == true and type(installed) == "string" and installed ~= ""
  local latest = c.latest_version
  local latest_ready = c.latest_ready == true and type(latest) == "string" and latest ~= ""
  local has_release = c.has_release == true
  local check_state = c.check_state or "idle"
  local busy = c.busy or ""
  local running = c.running == true

  local d = {
    primary = "unavailable",
    enabled = false,
    tone = "idle", -- play | update | danger | idle
    badge = "",
    hero_title = S.hero_default_title,
    hero_subtitle = S.hero_sub,
    status_key = "unavailable",
    status_text = S.status_unavailable,
    status_sub = S.status_unavailable_sub,
    status_tone = "idle", -- ok | warn | bad | idle | info
    hint = "",
    version_installed = installed_ok and installed or S.no_value,
    version_latest = has_release and (latest or S.no_value) or S.no_value,
    card_installed_sub = installed_ok and S.card_installed_sub_ok or S.card_installed_sub_none,
    card_latest_sub = S.card_latest_sub_none,
    card_status_sub = "",
    banner = "",
    banner_action = "",
    latest_notes_title = S.latest_notes_generic,
  }

  if has_release then
    local title = trim(c.latest_title)
    if title ~= "" then
      d.hero_title = title
    end
    d.card_latest_sub = fmt(S.card_latest_sub, c.latest_date ~= "" and c.latest_date or S.no_value)
    d.latest_notes_title = fmt(S.latest_notes, latest or S.no_value)
  end

  -- Aviso de launcher desatualizado (aparece em qualquer estado ocioso).
  local launcher_newer = false
  local launcher_latest = c.launcher_latest or ""
  if launcher_latest ~= "" and M.version_compare(launcher_latest, c.launcher_version or "0.0.0") > 0 then
    launcher_newer = true
  end

  if not running and busy == "" then
    if launcher_newer then
      if c.launcher_available == true then
        d.banner = fmt(S.launcher_banner, launcher_latest, c.launcher_version or "0.0.0")
        d.banner_action = "update_launcher"
      else
        d.banner = fmt(S.launcher_banner_no_asset, launcher_latest)
      end
    end
  end

  local function set_primary(kind, enabled, tone, label, sub, badge)
    d.primary = kind
    d.enabled = enabled
    d.tone = tone
    d.primary_label = label
    d.primary_sub = sub
    if badge then
      d.badge = badge
    end
  end

  -- 1) Processos em andamento
  if running then
    set_primary("running", false, "idle", S.btn_running, S.btn_running_sub, S.badge_running)
    d.status_key, d.status_text, d.status_sub, d.status_tone = "running", S.status_running, S.status_running_sub, "info"
    d.card_status_sub = S.status_running_sub
    return d
  end
  if busy == "update" then
    set_primary("wait", false, "idle", S.btn_wait, S.btn_wait_sub, S.badge_installing)
    d.status_key, d.status_text, d.status_sub, d.status_tone = "installing", S.status_installing, S.status_installing_sub, "info"
    d.card_status_sub = S.status_installing_sub
    return d
  end
  if busy == "launcher" then
    set_primary("wait", false, "idle", S.btn_launcher_wait, S.btn_launcher_wait_sub, S.badge_installing)
    d.status_key, d.status_text, d.status_sub, d.status_tone = "installing", S.status_launcher_updating, S.status_launcher_sub, "info"
    d.card_status_sub = S.status_launcher_sub
    return d
  end

  local needs_update = false
  if installed_ok and latest_ready then
    needs_update = M.version_compare(latest, installed) > 0
  end
  local check_failed = check_state == "error"

  -- 2) Jogo instalado
  if installed_ok then
    if needs_update then
      set_primary("update", true, "update", fmt(S.btn_update, latest), fmt(S.btn_update_sub, c.latest_size or ""), fmt(S.badge_new, latest))
      d.status_key, d.status_text, d.status_tone = "update", S.status_update, "warn"
      d.status_sub = fmt(S.status_update_sub, c.latest_size or "")
      d.hero_subtitle = S.hero_sub
    else
      set_primary("play", true, "play", S.btn_play, fmt(S.btn_play_sub, installed), S.badge_installed)
      d.status_key, d.status_text, d.status_sub, d.status_tone = "ready", S.status_ready, S.status_ready_sub, "ok"
      if check_failed then
        d.hint = S.hint_offline
        d.status_sub = S.status_offline_sub
      elseif check_state == "checking" then
        d.hint = ""
      end
    end
    if check_failed then
      d.status_sub = S.status_offline_sub
    end
    d.card_status_sub = d.status_sub or ""
    return d
  end

  -- 3) Jogo não instalado
  if check_state == "checking" or check_state == "idle" then
    set_primary("wait", false, "idle", S.btn_checking, S.btn_checking_sub, "")
    d.status_key, d.status_text, d.status_sub, d.status_tone = "checking", S.status_checking, S.status_checking_sub, "info"
    d.card_status_sub = S.status_checking_sub
    return d
  end
  if check_failed then
    set_primary("retry", true, "danger", S.btn_retry, S.btn_retry_sub, "")
    d.status_key, d.status_text, d.status_sub, d.status_tone = "error", S.status_error, (trim(c.check_error) ~= "" and trim(c.check_error) or S.unknown_error), "bad"
    d.hint = S.hint_offline_retry
    d.card_status_sub = S.status_offline_sub
    return d
  end
  if latest_ready then
    set_primary("install", true, "play", S.btn_install, fmt(S.btn_install_sub, latest, c.latest_size or ""), fmt(S.badge_new, latest))
    d.status_key, d.status_text, d.status_sub, d.status_tone = "not_installed", S.status_not_installed, S.status_not_installed_sub, "warn"
    d.card_status_sub = S.status_not_installed_sub
    return d
  end
  if has_release then
    set_primary("unavailable", false, "idle", S.btn_unavailable, S.btn_no_asset_sub, S.badge_unavailable)
    d.hint = S.btn_no_asset_sub
  else
    set_primary("unavailable", false, "idle", S.btn_unavailable, S.btn_unavailable_sub, S.badge_unavailable)
    d.hint = fmt(S.hint_no_release, c.repo or "")
  end
  d.status_key, d.status_text, d.status_sub, d.status_tone = "unavailable", S.status_unavailable, S.status_unavailable_sub, "idle"
  d.card_status_sub = S.status_unavailable_sub
  return d
end

-- ─────────────────────────────────────────────────────────────────────────────
-- Configurações e argumentos
-- ─────────────────────────────────────────────────────────────────────────────

-- Limpa e limita as configurações vindas do disco/interface.
function M.sanitize_settings(s, cfg)
  local src = type(s) == "table" and s or {}
  local max_args = 500
  if cfg and cfg.limits and tonumber(cfg.limits.extra_args) then
    max_args = tonumber(cfg.limits.extra_args)
  end
  local lang = normalize_lang(src.language)
  local extra = tostring(src.extra_args or ""):gsub("[%z\1-\8\11\12\14-\31]", "")
  extra = trim(extra)
  if #extra > max_args then
    extra = extra:sub(1, max_args)
  end
  return {
    language = lang,
    check_on_start = src.check_on_start ~= false,
    minimize_on_play = src.minimize_on_play == true,
    extra_args = extra,
  }
end

-- Divide uma linha de argumentos respeitando aspas simples/duplas e '\'.
function M.parse_extra_args(str)
  local args = {}
  local cur = {}
  local quote = nil
  local has_token = false
  local i = 1
  local s = tostring(str or "")
  while i <= #s do
    local ch = s:sub(i, i)
    if quote then
      if ch == quote then
        quote = nil
      elseif ch == "\\" and quote == '"' and i < #s then
        local nxt = s:sub(i + 1, i + 1)
        if nxt == '"' or nxt == "\\" then
          cur[#cur + 1] = nxt
          i = i + 1
        else
          cur[#cur + 1] = ch
        end
      else
        cur[#cur + 1] = ch
      end
    elseif ch == '"' or ch == "'" then
      quote = ch
      has_token = true
    elseif ch == "\\" and i < #s and s:sub(i + 1, i + 1):match("[%s\"'\\]") then
      -- fora de aspas, só escapa espaços, aspas e a própria barra
      -- (assim caminhos como C:\Jogos continuam intactos)
      cur[#cur + 1] = s:sub(i + 1, i + 1)
      has_token = true
      i = i + 1
    elseif ch:match("%s") then
      if has_token or #cur > 0 then
        args[#args + 1] = table.concat(cur)
        cur = {}
        has_token = false
      end
    else
      cur[#cur + 1] = ch
      has_token = true
    end
    i = i + 1
  end
  if has_token or #cur > 0 then
    args[#args + 1] = table.concat(cur)
  end
  return args
end

-- Argumentos finais passados ao executável do jogo.
function M.build_launch_args(settings, version)
  local args = {}
  local s = type(settings) == "table" and settings or {}
  for _, a in ipairs(M.parse_extra_args(s.extra_args or "")) do
    args[#args + 1] = a
  end
  -- O launcher avisa o jogo qual versão foi iniciada (o jogo pode ignorar).
  if type(version) == "string" and version ~= "" then
    args[#args + 1] = "--launcher-version=" .. version
  end
  return args
end

-- Escolhe o atalho/arquivo correto para o sistema operacional.
function M.platform_key(os_name, arch)
  return platform_key(os_name, arch)
end

return M
