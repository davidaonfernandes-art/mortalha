//! Interface de linha de comando do launcher.
//!
//! Modos: interface gráfica (padrão), `--check`, `--update`, `--play`,
//! `--status`, `--lua-test`, `--capture <pasta>` e `--version`.

use crate::app::{App, AppOptions, CaptureOptions};
use crate::game::{self, GameEvent};
use crate::github::GitHub;
use crate::lua_engine::{current_arch, current_os, LuaEngine};
use crate::model::*;
use crate::paths::Paths;
use crate::service;
use crate::settings::{self, Settings};
use crate::updater::{self, UpdateEvent, UpdatePhase};
use crate::util;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::sync::mpsc;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Gui,
    Capture,
    Help,
    Version,
    Check,
    Status,
    Update,
    Play,
    LuaTest,
}

#[derive(Debug, Clone)]
pub struct Args {
    pub mode: Mode,
    pub home: Option<PathBuf>,
    pub repo: Option<String>,
    pub api_base: Option<String>,
    pub capture_dir: Option<PathBuf>,
    pub capture_update: bool,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            mode: Mode::Gui,
            home: None,
            repo: None,
            api_base: None,
            capture_dir: None,
            capture_update: false,
        }
    }
}

pub fn parse_args<I: IntoIterator<Item = String>>(iter: I) -> Result<Args, String> {
    let mut args = Args::default();
    let mut it = iter.into_iter();
    let mut explicit_mode: Option<Mode> = None;
    while let Some(arg) = it.next() {
        let take_value = |name: &str, it: &mut I::IntoIter| -> Result<String, String> {
            it.next()
                .ok_or_else(|| format!("faltou um valor depois de {name}"))
        };
        match arg.as_str() {
            "--help" | "-h" => return Ok(Args { mode: Mode::Help, ..args }),
            "--version" | "-V" => return Ok(Args { mode: Mode::Version, ..args }),
            "--check" => explicit_mode = set_mode(explicit_mode, Mode::Check)?,
            "--status" => explicit_mode = set_mode(explicit_mode, Mode::Status)?,
            "--update" => explicit_mode = set_mode(explicit_mode, Mode::Update)?,
            "--play" => explicit_mode = set_mode(explicit_mode, Mode::Play)?,
            "--lua-test" => explicit_mode = set_mode(explicit_mode, Mode::LuaTest)?,
            "--capture" => {
                let dir = take_value("--capture", &mut it)?;
                args.capture_dir = Some(PathBuf::from(dir));
                explicit_mode = set_mode(explicit_mode, Mode::Capture)?;
            }
            "--capture-update" => args.capture_update = true,
            "--home" => {
                let v = take_value("--home", &mut it)?;
                args.home = Some(PathBuf::from(v));
            }
            "--repo" => {
                let v = take_value("--repo", &mut it)?;
                if !v.contains('/') || v.starts_with('/') || v.ends_with('/') {
                    return Err(format!("--repo espera o formato dono/repositorio (recebido: '{v}')"));
                }
                args.repo = Some(v);
            }
            "--api-base" => {
                args.api_base = Some(take_value("--api-base", &mut it)?);
            }
            other => {
                return Err(format!("opção desconhecida: '{other}' (use --help para ver as opções)"));
            }
        }
    }
    if args.capture_update && args.capture_dir.is_none() {
        return Err("--capture-update só pode ser usado junto com --capture <pasta>".into());
    }
    if let Some(m) = explicit_mode {
        args.mode = m;
    }
    Ok(args)
}

fn set_mode(current: Option<Mode>, new: Mode) -> Result<Option<Mode>, String> {
    match current {
        None => Ok(Some(new)),
        Some(old) if old == new => Ok(Some(old)),
        Some(old) => Err(format!("não é possível combinar {old:?} com {new:?} na mesma execução")),
    }
}

pub fn usage() -> String {
    format!(
        "Mortalha Launcher {APP_VERSION} — baixa, atualiza e inicia Mortalha pelo GitHub Releases.

USO:
    mortalha-launcher [OPÇÕES]

MODOS:
    (sem opções)           Abre a interface gráfica
    --check                Verifica atualizações e mostra o resumo no terminal
    --update               Baixa e instala a versão mais recente (se houver)
    --play                 Inicia o jogo instalado, repassando a saída ao terminal
    --status               Mostra versões, pastas e último cache de verificação
    --lua-test             Executa uma checagem rápida da lógica embutida em Lua
    --capture <pasta>      Abre a interface e salva capturas de todas as telas
    --version, -V          Mostra a versão do launcher
    --help, -h             Mostra esta ajuda

OPÇÕES:
    --home <pasta>         Usa <pasta> como raiz de config/dados/cache
                           (equivale a MORTALHA_HOME)
    --repo <dono/repo>     Sobrescreve o repositório do GitHub (MORTALHA_REPO)
    --api-base <url>       Sobrescreve a API do GitHub (MORTALHA_API_BASE)
    --capture-update       Com --capture: também testa o fluxo de atualização

VARIÁVEIS DE AMBIENTE:
    MORTALHA_REPO          dono/repositorio no GitHub
    MORTALHA_API_BASE      URL base da API (ex.: http://127.0.0.1:8099)
    MORTALHA_HOME          pasta raiz para config/dados/cache
    GITHUB_TOKEN           token opcional (aumenta o limite de requisições)

PASTAS PADRÃO (Linux):
    ~/.config/mortalha    preferências
    ~/.local/share/mortalha/versions   versões do jogo
    ~/.local/share/mortalha/logs       logs do launcher e do jogo
    ~/.cache/mortalha     downloads, cache de verificações e atualizações
"
    )
}

struct Ctx {
    paths: Paths,
    lua: LuaEngine,
    cfg: LuaConfig,
    settings: Settings,
    gh: GitHub,
}

impl Ctx {
    fn build(args: &Args) -> Result<Self, String> {
        if let Some(home) = &args.home {
            std::env::set_var("MORTALHA_HOME", home);
        }
        let paths = Paths::resolve();
        paths.ensure().map_err(|e| format!("não foi possível criar as pastas do launcher: {e}"))?;
        let lua = LuaEngine::new().map_err(|e| format!("falha ao carregar o Lua embutido: {e}"))?;
        let mut cfg = lua.config().map_err(|e| format!("config.lua inválido: {e}"))?;
        if let Ok(repo) = std::env::var("MORTALHA_REPO") {
            if !repo.trim().is_empty() {
                cfg.app.repo = repo;
            }
        }
        if let Ok(api) = std::env::var("MORTALHA_API_BASE") {
            if !api.trim().is_empty() {
                cfg.app.api_base = api;
            }
        }
        if let Some(repo) = &args.repo {
            cfg.app.repo = repo.clone();
        }
        if let Some(api) = &args.api_base {
            cfg.app.api_base = api.clone();
        }
        cfg.app.repo = cfg.app.repo.trim().trim_matches('/').to_string();
        cfg.app.api_base = cfg.app.api_base.trim_end_matches('/').to_string();
        let settings = settings::sanitize_settings(&lua, &cfg, settings::load_settings(&paths));
        let gh = GitHub::from_env(&cfg.app.api_base, &cfg.app.repo);
        Ok(Self {
            paths,
            lua,
            cfg,
            settings,
            gh,
        })
    }

    fn platform(&self) -> String {
        self.lua
            .platform_key(current_os(), current_arch())
            .unwrap_or_else(|_| format!("{}_{}", current_os(), current_arch()))
    }
}

/// Ponto de entrada; devolve o código de saída do processo.
pub fn run() -> i32 {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Erro: {e}");
            return 2;
        }
    };
    match args.mode {
        Mode::Help => {
            print!("{}", usage());
            0
        }
        Mode::Version => {
            println!("mortalha-launcher {APP_VERSION}");
            0
        }
        Mode::Check => with_ctx(&args, cmd_check),
        Mode::Status => with_ctx(&args, cmd_status),
        Mode::Update => with_ctx(&args, cmd_update),
        Mode::Play => with_ctx(&args, cmd_play),
        Mode::LuaTest => cmd_lua_test(),
        Mode::Gui | Mode::Capture => match run_gui(&args) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("Erro: {e}");
                1
            }
        },
    }
}

fn with_ctx(args: &Args, f: impl FnOnce(&Ctx) -> i32) -> i32 {
    match Ctx::build(args) {
        Ok(ctx) => f(&ctx),
        Err(e) => {
            eprintln!("Erro: {e}");
            1
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// --check
// ─────────────────────────────────────────────────────────────────────────────

fn cmd_check(ctx: &Ctx) -> i32 {
    println!(
        "Verificando atualizações de {} ({})...",
        ctx.cfg.app.repo, ctx.cfg.app.api_base
    );
    let outcome = service::run_check(&ctx.cfg, &ctx.settings.language, &ctx.gh, &ctx.lua);
    if let Some(err) = &outcome.error {
        eprintln!("Erro: {err}");
        return 1;
    }
    if let Some(at) = outcome.checked_at {
        service::save_cache(&ctx.paths, &outcome.raw_releases, outcome.manifest.as_ref(), at);
    }
    let installed = settings::load_state(&ctx.paths).filter(|s| s.is_ok(&ctx.paths));
    let lang = &ctx.settings.language;
    println!("Repositório: {}", ctx.cfg.app.repo);
    println!("Plataforma:  {}", ctx.platform());
    match &installed {
        Some(st) => println!("Instalado:   {} ({})", st.version, st.exe_path(&ctx.paths).display()),
        None => println!("Instalado:   nenhum"),
    }
    match outcome.releases.first() {
        None => {
            println!("Releases:    nenhuma publicada ainda");
            return 0;
        }
        Some(latest) => {
            println!("Mais recente: {} — {}", latest.version, latest.title);
            println!(
                "Publicada em: {}{}",
                if latest.date.is_empty() { "?" } else { &latest.date },
                if latest.prerelease { " (prévia)" } else { "" }
            );
            match &latest.game_asset {
                Some(a) => println!("Pacote:      {} ({})", a.name, a.size_label),
                None => println!("Pacote:      (sem pacote para esta plataforma)"),
            }
            println!(
                "Manifesto:   {}",
                match &outcome.manifest {
                    Some(_) => "carregado",
                    None => "ausente",
                }
            );
            let newer = match &installed {
                Some(st) => ctx.lua.version_compare(&latest.version, &st.version).unwrap_or(0) > 0,
                None => true,
            };
            let situation = if !latest.ready {
                "release sem pacote/manifesto para esta plataforma"
            } else if newer && installed.is_some() {
                "atualização disponível — rode --update"
            } else if newer {
                "pronto para instalar — rode --update"
            } else {
                "tudo em dia"
            };
            println!("Situação:    {situation}");
            let _ = lang;
            if let Some(launcher) = outcome.manifest.as_ref().and_then(|m| m.launcher.as_ref()) {
                println!(
                    "Launcher:    manifesto pede {}{}",
                    launcher.version,
                    if latest.launcher_asset.is_some() {
                        ""
                    } else {
                        " (sem binário do launcher nesta release)"
                    }
                );
            }
            let more = outcome.releases.len().saturating_sub(1);
            if more > 0 {
                println!("Outras releases: {more}");
            }
        }
    }
    0
}

// ─────────────────────────────────────────────────────────────────────────────
// --status
// ─────────────────────────────────────────────────────────────────────────────

fn cmd_status(ctx: &Ctx) -> i32 {
    println!("Mortalha Launcher {APP_VERSION}");
    println!("Repositório:  {}", ctx.cfg.app.repo);
    println!("API:          {}", ctx.cfg.app.api_base);
    println!("Plataforma:   {}", ctx.platform());
    println!("Config:       {}", ctx.paths.config_dir.display());
    println!("Dados:        {}", ctx.paths.data_dir.display());
    println!("Cache:        {}", ctx.paths.cache_dir.display());
    println!("Idioma:       {}", ctx.settings.language);
    println!("Extras:       {:?}", ctx.settings.extra_args);
    match settings::load_state(&ctx.paths) {
        Some(st) => {
            println!(
                "Jogo:         {} em {}",
                st.version,
                ctx.paths.version_dir(&st.dir).display()
            );
            println!(
                "Executável:   {} ({})",
                st.exe_path(&ctx.paths).display(),
                if st.is_ok(&ctx.paths) { "ok" } else { "AUSENTE" }
            );
            println!("Tamanho:      {}", util::bytes_label(st.size, &ctx.settings.language));
            println!("Instalado em: {}", util::format_utc(st.installed_at));
        }
        None => println!("Jogo:         nenhum"),
    }
    match service::load_cache(&ctx.paths) {
        Some(cache) => {
            println!(
                "Última verificação: {} ({} release(s) em cache)",
                util::format_utc(cache.checked_at),
                cache.raw_releases.len()
            );
        }
        None => println!("Última verificação: nunca"),
    }
    if let Ok(rd) = std::fs::read_dir(ctx.paths.versions_dir()) {
        let mut dirs: Vec<String> = rd
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        dirs.sort();
        println!("Versões em disco: {}", if dirs.is_empty() { "nenhuma".into() } else { dirs.join(", ") });
    }
    0
}

// ─────────────────────────────────────────────────────────────────────────────
// --update
// ─────────────────────────────────────────────────────────────────────────────

struct ProgressPrinter {
    tty: bool,
    inline: bool,
    last_pct: i32,
}

impl ProgressPrinter {
    fn new() -> Self {
        Self {
            tty: std::io::stdout().is_terminal(),
            inline: false,
            last_pct: -1,
        }
    }

    fn end_inline(&mut self) {
        if self.inline {
            println!();
            self.inline = false;
        }
    }

    fn handle(&mut self, ev: UpdateEvent) {
        match ev {
            UpdateEvent::Log(msg) => {
                self.end_inline();
                println!("  {msg}");
            }
            UpdateEvent::Phase(phase) => match phase {
                UpdatePhase::Starting => {
                    self.end_inline();
                    self.last_pct = -1;
                    println!("  iniciando...");
                }
                UpdatePhase::Downloading { asset, done, total } => {
                    let pct = if total > 0 {
                        ((done as f64 / total as f64) * 100.0).floor() as i32
                    } else {
                        -1
                    };
                    let size = if total > 0 {
                        format!("{} / {}", util::bytes_label(done, "pt-BR"), util::bytes_label(total, "pt-BR"))
                    } else {
                        util::bytes_label(done, "pt-BR")
                    };
                    if self.tty {
                        let step = if total > 0 { 1 } else { 5 };
                        if self.last_pct < 0 || (done == total) || pct >= self.last_pct + step || pct < 0 {
                            if pct >= 0 {
                                print!("\r  baixando {asset}: {pct:3}% ({size})   ");
                                self.last_pct = pct;
                            } else {
                                print!("\r  baixando {asset}: {size}   ");
                            }
                            let _ = std::io::stdout().flush();
                            self.inline = true;
                        }
                    } else if pct < 0 || pct >= self.last_pct + 25 || done == total {
                        self.last_pct = pct;
                        println!("  baixando {asset}: {size}");
                    }
                }
                UpdatePhase::Verifying => {
                    self.end_inline();
                    println!("  verificando hashes...");
                    self.last_pct = -1;
                }
                UpdatePhase::Extracting => {
                    self.end_inline();
                    println!("  extraindo arquivos...");
                    self.last_pct = -1;
                }
                UpdatePhase::Finishing => {
                    self.end_inline();
                    println!("  finalizando instalação...");
                    self.last_pct = -1;
                }
            },
        }
    }
}

fn cmd_update(ctx: &Ctx) -> i32 {
    let installed = settings::load_state(&ctx.paths).filter(|s| s.is_ok(&ctx.paths));
    println!("Verificando atualizações de {}...", ctx.cfg.app.repo);
    let outcome = service::run_check(&ctx.cfg, &ctx.settings.language, &ctx.gh, &ctx.lua);
    if let Some(err) = &outcome.error {
        eprintln!("Erro: {err}");
        return 1;
    }
    if let Some(at) = outcome.checked_at {
        service::save_cache(&ctx.paths, &outcome.raw_releases, outcome.manifest.as_ref(), at);
    }
    let Some(latest) = outcome.releases.first().cloned() else {
        if let Some(st) = &installed {
            println!("Nenhuma release publicada; mantendo a versão instalada {}.", st.version);
            return 0;
        }
        eprintln!("Nenhuma versão publicada em {} ainda.", ctx.cfg.app.repo);
        return 1;
    };
    let newer = match &installed {
        Some(st) => ctx.lua.version_compare(&latest.version, &st.version).unwrap_or(0) > 0,
        None => true,
    };
    if !newer {
        let st = installed.as_ref().unwrap();
        println!("Tudo em dia: versão {} já instalada.", st.version);
        return 0;
    }
    if !latest.ready {
        eprintln!(
            "A release {} não tem pacote para a plataforma {} (ou falta o manifesto).",
            latest.version,
            ctx.platform()
        );
        return 1;
    }
    let Some(manifest) = outcome.manifest.clone() else {
        eprintln!("O manifesto da versão {} não pôde ser lido.", latest.version);
        return 1;
    };
    println!(
        "Instalando Mortalha {} ({}){}...",
        latest.version,
        latest.size_label,
        if installed.is_some() { " — atualização" } else { "" }
    );
    let mut printer = ProgressPrinter::new();
    let mut cb = |ev: UpdateEvent| printer.handle(ev);
    let result = updater::install_release(&ctx.paths, &ctx.gh, &latest, &manifest, &mut cb);
    printer.end_inline();
    match result {
        Ok(state) => {
            if let Err(e) = settings::save_state(&ctx.paths, &state) {
                eprintln!("Erro: não foi possível salvar state.json: {e}");
                return 1;
            }
            updater::prune_old_versions(&ctx.paths, &state.dir);
            println!(
                "Mortalha {} instalada em {} ({}).",
                state.version,
                ctx.paths.version_dir(&state.dir).display(),
                util::bytes_label(state.size, &ctx.settings.language)
            );
            if let Some(lu) = updater::launcher_update_info(
                Some(&manifest),
                &latest,
                APP_VERSION,
                |a, b| ctx.lua.version_compare(a, b).unwrap_or(0),
            ) {
                println!(
                    "Aviso: há também um launcher mais novo ({}); abra a interface para atualizá-lo.",
                    lu.version
                );
            }
            0
        }
        Err(e) => {
            eprintln!("Erro: falha na atualização: {e}");
            1
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// --play
// ─────────────────────────────────────────────────────────────────────────────

fn cmd_play(ctx: &Ctx) -> i32 {
    let Some(installed) = settings::load_state(&ctx.paths).filter(|s| s.is_ok(&ctx.paths)) else {
        eprintln!(
            "Nenhuma versão do jogo instalada em {}. Rode --update primeiro.",
            ctx.paths.versions_dir().display()
        );
        return 1;
    };
    let (tx, rx) = mpsc::channel();
    match game::launch_game(&installed, &ctx.paths, &ctx.settings, &ctx.lua, tx) {
        Ok(pid) => println!("Mortalha {} iniciada (pid {pid}).", installed.version),
        Err(e) => {
            eprintln!("Erro: {e}");
            return 1;
        }
    }
    let mut exit = 0;
    while let Ok(ev) = rx.recv() {
        match ev {
            GameEvent::Output(line) => println!("{line}"),
            GameEvent::Exited { code, success } => {
                println!(
                    "Jogo encerrado (código {}).",
                    code.map(|c| c.to_string()).unwrap_or_else(|| "?".into())
                );
                exit = if success { 0 } else { 1 };
                break;
            }
        }
    }
    exit
}

// ─────────────────────────────────────────────────────────────────────────────
// --lua-test
// ─────────────────────────────────────────────────────────────────────────────

fn cmd_lua_test() -> i32 {
    let mut ok = 0usize;
    let mut fail = 0usize;
    let mut check = |name: &str, cond: bool, detail: &str| {
        if cond {
            ok += 1;
            println!("  ok   {name}");
        } else {
            fail += 1;
            println!("  FALHA {name}: {detail}");
        }
    };

    let lua = match LuaEngine::new() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Falha ao carregar o Lua embutido: {e}");
            return 1;
        }
    };
    let cfg = match lua.config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("config.lua inválido: {e}");
            return 1;
        }
    };
    check("config.app.game == Mortalha", cfg.app.game == "Mortalha", &cfg.app.game);
    check("config.app.repo preenchido", !cfg.app.repo.is_empty(), &cfg.app.repo);
    check(
        "config.assets.manifest == manifest.json",
        cfg.assets.manifest == "manifest.json",
        &cfg.assets.manifest,
    );

    let pt = lua.strings("pt-BR");
    let en = lua.strings("en");
    let pt = match pt {
        Ok(s) => s,
        Err(e) => {
            eprintln!("strings pt-BR inválidos: {e}");
            return 1;
        }
    };
    let en = match en {
        Ok(s) => s,
        Err(e) => {
            eprintln!("strings en inválidos: {e}");
            return 1;
        }
    };
    check("strings pt-BR", pt.nav_home == "Início", &pt.nav_home);
    check("strings en", en.nav_home == "Home", &en.nav_home);
    check("strings desconhecido cai para pt-BR", lua.strings("xx").map(|s| s.nav_home == "Início").unwrap_or(false), "");

    check("versão 0.2.0 > 0.1.9", lua.version_compare("0.2.0", "0.1.9").unwrap_or(0) == 1, "");
    check("pré-lançamento < estável", lua.version_compare("0.2.0-beta.1", "0.2.0").unwrap_or(0) == -1, "");

    let raw: Release = serde_json::from_value(serde_json::json!({
        "tag_name": "v0.2.0",
        "name": "Atualização 0.2.0 — O Despertar",
        "body": "## Novidades\n- Novo bioma: Cripta\n- Chefe: Ceifador\n## Correções\n- Ajustes de desempenho",
        "published_at": "2026-12-29T10:00:00Z",
        "html_url": "https://github.com/exemplo/mortalha/releases/tag/v0.2.0",
        "assets": [
            {"name": "mortalha-linux-x64.tar.gz", "browser_download_url": "https://exemplo/jogo.tar.gz", "size": 1572864},
            {"name": "manifest.json", "browser_download_url": "https://exemplo/manifest.json", "size": 512},
            {"name": "mortalha-launcher-linux-x64", "browser_download_url": "https://exemplo/launcher", "size": 8388608}
        ]
    }))
    .unwrap_or_default();
    let norm = lua.normalize_release(&raw, "linux", "x64", &cfg, "pt-BR");
    match norm {
        Ok(n) => {
            check("normalize: versão", n.version == "0.2.0", &n.version);
            check("normalize: pacote do jogo", n.game_asset.as_ref().map(|a| a.name.as_str()) == Some("mortalha-linux-x64.tar.gz"), "");
            check("normalize: tamanho formatado", n.size_label == "1,5 MB", &n.size_label);
            check("normalize: notas em 2 seções", n.sections.len() == 2, &n.sections.len().to_string());
            check("normalize: pronta para instalar", n.ready, "");
        }
        Err(e) => check("normalize", false, &e.to_string()),
    }

    let ctx = DecideCtx {
        lang: "pt-BR".into(),
        launcher_version: APP_VERSION.into(),
        latest_version: Some("0.2.0".into()),
        latest_title: "Atualização 0.2.0 — O Despertar".into(),
        latest_date: "29/12/2026".into(),
        latest_size: "1,5 MB".into(),
        latest_ready: true,
        has_release: true,
        check_state: "done".into(),
        repo: "exemplo/mortalha".into(),
        ..Default::default()
    };
    match lua.decide(&ctx) {
        Ok(d) => {
            check("decide: instalar quando não instalado", d.primary == "install" && d.enabled, &d.primary);
            check("decide: selo de nova versão", d.badge == "NOVA VERSÃO • 0.2.0", &d.badge);
        }
        Err(e) => check("decide", false, &e.to_string()),
    }
    let mut ctx2 = ctx.clone();
    ctx2.installed_version = Some("0.2.0".into());
    ctx2.installed_ok = true;
    match lua.decide(&ctx2) {
        Ok(d) => check("decide: jogar quando atualizado", d.primary == "play" && d.enabled, &d.primary),
        Err(e) => check("decide", false, &e.to_string()),
    }

    let mut s = Settings::default();
    s.extra_args = "--dev --titulo=\"Meu Mundo\"".into();
    let args = lua.build_launch_args(&s, "0.2.0");
    check(
        "argumentos: aspas respeitadas + --launcher-version",
        args.map(|a| a == vec!["--dev", "--titulo=Meu Mundo", "--launcher-version=0.2.0"]).unwrap_or(false),
        "",
    );
    let clean = lua.sanitize_settings(
        &Settings {
            language: "xx".into(),
            check_on_start: false,
            minimize_on_play: true,
            extra_args: "  --ok  ".into(),
        },
        &cfg,
    );
    check(
        "sanitize: idioma inválido volta para pt-BR",
        clean.map(|c| c.language == "pt-BR" && !c.check_on_start && c.minimize_on_play && c.extra_args == "--ok").unwrap_or(false),
        "",
    );

    println!("\n{ok} verificações ok, {fail} falha(s).");
    if fail == 0 {
        0
    } else {
        1
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Interface gráfica
// ─────────────────────────────────────────────────────────────────────────────

fn run_gui(args: &Args) -> Result<(), String> {
    if let Some(home) = &args.home {
        std::env::set_var("MORTALHA_HOME", home);
    }
    let paths = Paths::resolve();
    let _ = paths.ensure();
    updater::cleanup_old_launcher();

    let capture = args.capture_dir.clone().map(|dir| CaptureOptions {
        dir,
        do_update: args.capture_update,
    });
    let opts = AppOptions {
        paths,
        repo_override: args.repo.clone(),
        api_base_override: args.api_base.clone(),
        capture,
    };

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Mortalha Launcher")
        .with_inner_size([1200.0, 800.0])
        .with_min_inner_size([1000.0, 700.0])
        .with_decorations(false)
        .with_resizable(true)
        .with_app_id("mortalha-launcher");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(crate::app::ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    let native_options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "Mortalha Launcher",
        native_options,
        Box::new(move |cc| {
            let app = App::new(cc, opts).map_err(|e| {
                let boxed: Box<dyn std::error::Error + Send + Sync> =
                    Box::new(std::io::Error::new(std::io::ErrorKind::Other, e));
                boxed
            })?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("falha ao abrir a janela: {e}"))?;
    Ok(())
}
