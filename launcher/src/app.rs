//! Estado da aplicação, eventos em segundo plano, título, barra lateral,
//! toasts e o modo de captura de tela (usado para verificação visual).

use crate::game::{self, GameEvent};
use crate::github::GitHub;
use crate::icons::{self, Icon};
use crate::lua_engine::{current_arch, current_os, LuaEngine};
use crate::model::*;
use crate::paths::Paths;
use crate::service::{self, CheckOutcome};
use crate::settings::{self, InstalledState, Settings};
use crate::theme;
use crate::updater::{self, LauncherUpdate, UpdateEvent, UpdatePhase};
use crate::util;
use crate::views;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub const TITLE_H: f32 = 44.0;
pub const SIDEBAR_W: f32 = 240.0;
pub const CONTENT_PAD: f32 = 26.0;

pub const HERO_PNG: &[u8] = include_bytes!("../assets/art/hero.png");
pub const ICON_PNG: &[u8] = include_bytes!("../assets/art/icon.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    News,
    Settings,
    Logs,
}

impl Page {
    pub fn index(self) -> u8 {
        match self {
            Page::Home => 0,
            Page::News => 1,
            Page::Settings => 2,
            Page::Logs => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Idle,
    Checking,
    Done,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    Update,
    Launcher,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogTab {
    Launcher,
    Game,
}

#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub phase: UpdatePhase,
    pub asset: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
    Ok,
    Error,
    Info,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub tone: ToastTone,
    pub created: f64,
    pub expires: f64,
}

#[derive(Clone, Debug)]
pub enum AppEvent {
    CheckDone(CheckOutcome),
    Update(UpdateEvent),
    UpdateDone(Result<InstalledState, String>),
    LauncherEvent(UpdateEvent),
    LauncherDownloaded(Result<(PathBuf, String), String>),
    Game(GameEvent),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureStage {
    WaitCheck,
    Home,
    News,
    Settings,
    Logs,
    StartUpdate,
    Updating { shot_taken: bool },
    HomeDone,
    Done,
    Finished,
}

#[derive(Clone, Debug)]
pub struct Capture {
    pub dir: PathBuf,
    pub do_update: bool,
    pub stage: CaptureStage,
    pub entered: f64,
    pub shot_pending: bool,
    pub pending_name: Option<String>,
    pub after_shot: Option<CaptureStage>,
}

#[derive(Clone, Debug, Default)]
pub struct CaptureOptions {
    pub dir: PathBuf,
    pub do_update: bool,
}

pub struct AppOptions {
    pub paths: Paths,
    pub repo_override: Option<String>,
    pub api_base_override: Option<String>,
    pub capture: Option<CaptureOptions>,
}

pub struct App {
    pub paths: Paths,
    pub lua: LuaEngine,
    pub cfg: LuaConfig,
    pub strings: Strings,
    pub settings: Settings,
    pub gh: GitHub,
    pub platform_key: String,

    pub installed: Option<InstalledState>,
    pub page: Page,
    pub page_changed_at: f64,

    pub check_state: CheckState,
    pub check_error: String,
    pub checked_at: Option<u64>,
    pub raw_releases: Vec<Release>,
    pub releases: Vec<NormalizedRelease>,
    pub manifest: Option<Manifest>,

    pub decision: Decision,
    pub launcher_update: Option<LauncherUpdate>,
    pub busy: Option<Busy>,
    pub progress: Progress,
    pub running_pid: Option<u32>,

    pub logs_launcher: VecDeque<String>,
    pub logs_game: VecDeque<String>,
    pub log_tab: LogTab,

    pub toasts: Vec<Toast>,
    pub tx: Sender<AppEvent>,
    pub rx: Receiver<AppEvent>,

    pub tex_hero: egui::TextureHandle,
    pub tex_icon: egui::TextureHandle,

    pub extra_args_buf: String,
    pub settings_saved_until: f64,
    pub capture: Option<Capture>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: AppOptions) -> Result<Self, String> {
        theme::setup(&cc.egui_ctx);

        let lua = LuaEngine::new().map_err(|e| format!("falha ao carregar o Lua embutido: {e}"))?;
        let mut cfg = lua.config().map_err(|e| format!("config.lua inválido: {e}"))?;

        // Prioridade: opção de linha de comando > ambiente > config.lua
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
        if let Some(repo) = &opts.repo_override {
            cfg.app.repo = repo.clone();
        }
        if let Some(api) = &opts.api_base_override {
            cfg.app.api_base = api.clone();
        }
        cfg.app.repo = cfg.app.repo.trim().trim_matches('/').to_string();
        cfg.app.api_base = cfg.app.api_base.trim_end_matches('/').to_string();

        let loaded = settings::load_settings(&opts.paths);
        let settings = settings::sanitize_settings(&lua, &cfg, loaded);
        let strings = lua.strings(&settings.language).map_err(|e| format!("textos inválidos: {e}"))?;

        let (tx, rx) = mpsc::channel();
        let gh = GitHub::from_env(&cfg.app.api_base, &cfg.app.repo);
        let platform_key = lua
            .platform_key(current_os(), current_arch())
            .unwrap_or_else(|_| format!("{}_{}", current_os(), current_arch()));

        // Texturas (arte do herói e emblema)
        let hero = load_texture_from_png(&cc.egui_ctx, "hero", HERO_PNG, egui::TextureOptions::LINEAR)?;
        let icon = load_texture_from_png(&cc.egui_ctx, "icon", ICON_PNG, egui::TextureOptions::LINEAR)?;

        let mut app = Self {
            paths: opts.paths.clone(),
            lua,
            cfg,
            strings,
            settings,
            gh,
            platform_key,
            installed: None,
            page: Page::Home,
            page_changed_at: 0.0,
            check_state: CheckState::Idle,
            check_error: String::new(),
            checked_at: None,
            raw_releases: Vec::new(),
            releases: Vec::new(),
            manifest: None,
            decision: Decision::default(),
            launcher_update: None,
            busy: None,
            progress: Progress::default(),
            running_pid: None,
            logs_launcher: VecDeque::new(),
            logs_game: VecDeque::new(),
            log_tab: LogTab::Launcher,
            toasts: Vec::new(),
            tx,
            rx,
            tex_hero: hero,
            tex_icon: icon,
            extra_args_buf: String::new(),
            settings_saved_until: 0.0,
            capture: opts.capture.map(|c| Capture {
                dir: c.dir,
                do_update: c.do_update,
                stage: CaptureStage::WaitCheck,
                entered: 0.0,
                shot_pending: false,
                pending_name: None,
                after_shot: None,
            }),
        };
        app.extra_args_buf = app.settings.extra_args.clone();

        let _ = app.paths.ensure();
        app.log("INFO", format!("Mortalha Launcher v{} iniciado", env!("CARGO_PKG_VERSION")));
        app.log(
            "INFO",
            format!(
                "repositório: {} | plataforma: {} | pasta de dados: {}",
                app.cfg.app.repo,
                app.platform_key,
                app.paths.data_dir.display()
            ),
        );

        // Estado da instalação
        if let Some(state) = settings::load_state(&app.paths) {
            if state.is_ok(&app.paths) {
                app.log("INFO", format!("versão {} instalada encontrada", state.version));
                app.installed = Some(state);
            } else {
                app.log("AVISO", format!("state.json aponta para uma instalação ausente (versão {})", state.version));
                let _ = settings::clear_state(&app.paths);
            }
        }

        // Cache da última verificação (novidades offline)
        if let Some(cache) = service::load_cache(&app.paths) {
            app.checked_at = Some(cache.checked_at);
            app.apply_releases(cache.raw_releases, cache.manifest);
            app.log("INFO", format!("cache local carregado: {} release(s)", app.raw_releases.len()));
        }

        app.decision = app.compute_decision();
        app.launcher_update = app.compute_launcher_update();

        // Verificação inicial
        if app.capture.is_some() || app.settings.check_on_start {
            app.spawn_check();
        }
        Ok(app)
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Logs e toasts
    // ─────────────────────────────────────────────────────────────────────────

    pub fn cap_logs(&self) -> usize {
        self.cfg.limits.log_lines.max(50)
    }

    pub fn log(&mut self, level: &str, msg: impl Into<String>) {
        let msg = msg.into();
        let line = format!("[{}] {} {}", util::utc_hms(util::now_unix()), level, msg);
        if self.logs_launcher.len() >= self.cap_logs() {
            self.logs_launcher.pop_front();
        }
        self.logs_launcher.push_back(line.clone());
        let path = self.paths.launcher_log();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            use std::io::Write;
            let _ = writeln!(f, "{line}");
        }
    }

    pub fn push_game_line(&mut self, line: String) {
        if self.logs_game.len() >= self.cap_logs() {
            self.logs_game.pop_front();
        }
        self.logs_game.push_back(line);
    }

    pub fn toast(&mut self, text: impl Into<String>, tone: ToastTone, now: f64) {
        if self.capture.is_some() {
            // No modo de captura os toasts duram menos para não aparecerem em todas as fotos.
        }
        let text = text.into();
        self.toasts.push(Toast {
            text,
            tone,
            created: now,
            expires: now + 4.2,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Releases e decisão
    // ─────────────────────────────────────────────────────────────────────────

    pub fn apply_releases(&mut self, raw: Vec<Release>, manifest: Option<Manifest>) {
        match self
            .lua
            .normalize_releases(&raw, current_os(), current_arch(), &self.cfg, &self.settings.language)
        {
            Ok(list) => {
                self.raw_releases = raw;
                self.releases = list;
                self.manifest = manifest;
            }
            Err(e) => {
                self.log("ERRO", format!("falha ao interpretar releases: {e}"));
            }
        }
    }

    pub fn compute_decision(&self) -> Decision {
        let installed_ok = self
            .installed
            .as_ref()
            .map(|s| s.is_ok(&self.paths))
            .unwrap_or(false);
        let installed_version = if installed_ok {
            self.installed.as_ref().map(|s| s.version.clone())
        } else {
            None
        };
        let latest = self.releases.first();
        let latest_ready = self.check_state == CheckState::Done
            && self.manifest.is_some()
            && latest.map(|l| l.ready).unwrap_or(false);
        let launcher_latest = self
            .manifest
            .as_ref()
            .and_then(|m| m.launcher.as_ref())
            .map(|l| l.version.clone())
            .filter(|v| !v.is_empty());
        let launcher_available = latest.map(|l| l.launcher_asset.is_some()).unwrap_or(false)
            && self
                .manifest
                .as_ref()
                .and_then(|m| m.launcher.as_ref())
                .map(|l| l.sha256.trim().len() == 64)
                .unwrap_or(false);
        let check_state = match self.check_state {
            CheckState::Idle => "idle",
            CheckState::Checking => "checking",
            CheckState::Done => "done",
            CheckState::Error => "error",
        };
        let busy = match self.busy {
            Some(Busy::Update) => "update",
            Some(Busy::Launcher) => "launcher",
            None => "",
        };
        let ctx = DecideCtx {
            lang: self.settings.language.clone(),
            launcher_version: env!("CARGO_PKG_VERSION").into(),
            installed_version,
            installed_ok,
            latest_version: latest.map(|l| l.version.clone()),
            latest_title: latest.map(|l| l.title.clone()).unwrap_or_default(),
            latest_date: latest.map(|l| l.date.clone()).unwrap_or_default(),
            latest_size: latest.map(|l| l.size_label.clone()).unwrap_or_default(),
            latest_ready,
            has_release: latest.is_some(),
            has_news: latest.map(|l| !l.sections.is_empty()).unwrap_or(false),
            launcher_latest,
            launcher_available,
            check_state: check_state.into(),
            check_error: self.check_error.clone(),
            busy: busy.into(),
            running: self.running_pid.is_some(),
            repo: self.cfg.app.repo.clone(),
        };
        match self.lua.decide(&ctx) {
            Ok(d) => d,
            Err(e) => self.fallback_decision(&e.to_string()),
        }
    }

    fn fallback_decision(&self, err: &str) -> Decision {
        let s = &self.strings;
        let installed = self.installed.as_ref().filter(|st| st.is_ok(&self.paths));
        let d = Decision {
            primary: if installed.is_some() { "play".into() } else { "retry".into() },
            enabled: true,
            tone: if installed.is_some() { "play".into() } else { "danger".into() },
            primary_label: if installed.is_some() { s.btn_play.clone() } else { s.btn_retry.clone() },
            primary_sub: installed
                .map(|st| views::fmt(&s.btn_play_sub, &[&st.version]))
                .unwrap_or_else(|| s.btn_retry_sub.clone()),
            badge: if installed.is_some() { s.badge_installed.clone() } else { String::new() },
            hero_title: self
                .releases
                .first()
                .map(|r| r.title.clone())
                .unwrap_or_else(|| s.hero_default_title.clone()),
            hero_subtitle: s.hero_sub.clone(),
            status_key: if installed.is_some() { "ready".into() } else { "error".into() },
            status_text: if installed.is_some() { s.status_ready.clone() } else { s.status_error.clone() },
            status_sub: err.to_string(),
            status_tone: if installed.is_some() { "ok".into() } else { "bad".into() },
            version_installed: installed.map(|st| st.version.clone()).unwrap_or_else(|| s.no_value.clone()),
            version_latest: self.releases.first().map(|r| r.version.clone()).unwrap_or_else(|| s.no_value.clone()),
            card_installed_sub: if installed.is_some() { s.card_installed_sub_ok.clone() } else { s.card_installed_sub_none.clone() },
            card_latest_sub: s.card_latest_sub_none.clone(),
            card_status_sub: err.to_string(),
            latest_notes_title: s.latest_notes_generic.clone(),
            ..Default::default()
        };
        d
    }

    pub fn compute_launcher_update(&self) -> Option<LauncherUpdate> {
        if self.check_state != CheckState::Done {
            return None;
        }
        let latest = self.releases.first()?;
        let lua = &self.lua;
        updater::launcher_update_info(self.manifest.as_ref(), latest, env!("CARGO_PKG_VERSION"), |a, b| {
            lua.version_compare(a, b).unwrap_or(0)
        })
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Ações em segundo plano
    // ─────────────────────────────────────────────────────────────────────────

    pub fn spawn_check(&mut self) {
        if self.check_state == CheckState::Checking {
            return;
        }
        self.check_state = CheckState::Checking;
        self.check_error.clear();
        self.log("INFO", format!("verificando atualizações em {}", self.cfg.app.repo));
        let cfg = self.cfg.clone();
        let gh = self.gh.clone();
        let lang = self.settings.language.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let outcome = match LuaEngine::new() {
                Ok(lua) => service::run_check(&cfg, &lang, &gh, &lua),
                Err(e) => CheckOutcome::failed(e.to_string()),
            };
            let _ = tx.send(AppEvent::CheckDone(outcome));
        });
    }

    pub fn start_update(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let Some(latest) = self.releases.first().cloned() else {
            return;
        };
        let Some(manifest) = self.manifest.clone() else {
            self.log("ERRO", "não há manifesto para instalar a versão");
            return;
        };
        if !latest.ready || self.check_state != CheckState::Done {
            self.log("ERRO", "a release mais recente ainda não está pronta para instalação");
            return;
        }
        self.busy = Some(Busy::Update);
        self.progress = Progress {
            phase: UpdatePhase::Starting,
            asset: String::new(),
        };
        self.log("INFO", format!("iniciando download da versão {}...", latest.version));
        let paths = self.paths.clone();
        let gh = self.gh.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut cb = |ev: UpdateEvent| {
                let _ = tx.send(AppEvent::Update(ev));
            };
            let res = updater::install_release(&paths, &gh, &latest, &manifest, &mut cb);
            let _ = tx.send(AppEvent::UpdateDone(res));
        });
    }

    pub fn start_launcher_update(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let Some(upd) = self.launcher_update.clone() else {
            return;
        };
        self.busy = Some(Busy::Launcher);
        self.progress = Progress {
            phase: UpdatePhase::Starting,
            asset: upd.asset.name.clone(),
        };
        self.log("INFO", format!("baixando o launcher {}...", upd.version));
        let paths = self.paths.clone();
        let gh = self.gh.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut cb = |ev: UpdateEvent| {
                let _ = tx.send(AppEvent::LauncherEvent(ev));
            };
            let res = updater::download_launcher_update(&paths, &gh, &upd, &mut cb)
                .map(|p| (p, upd.version.clone()));
            let _ = tx.send(AppEvent::LauncherDownloaded(res));
        });
    }

    pub fn start_game(&mut self, ctx: &egui::Context, now: f64) {
        let Some(installed) = self.installed.clone() else {
            return;
        };
        if !installed.is_ok(&self.paths) {
            self.log("ERRO", "executável do jogo não encontrado; reinstale a versão");
            self.installed = None;
            return;
        }
        let (gtx, grx) = mpsc::channel::<GameEvent>();
        let app_tx = self.tx.clone();
        thread::spawn(move || {
            while let Ok(ev) = grx.recv() {
                if app_tx.send(AppEvent::Game(ev)).is_err() {
                    break;
                }
            }
        });
        match game::launch_game(&installed, &self.paths, &self.settings, &self.lua, gtx) {
            Ok(pid) => {
                self.running_pid = Some(pid);
                self.log(
                    "OK",
                    format!("Mortalha {} iniciada (pid {pid})", installed.version),
                );
                self.toast(self.strings.toast_game_started.clone(), ToastTone::Ok, now);
                if self.settings.minimize_on_play {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            Err(e) => {
                self.log("ERRO", format!("falha ao iniciar o jogo: {e}"));
                let msg = views::fmt(&self.strings.toast_game_failed, &[&e]);
                self.toast(msg, ToastTone::Error, now);
            }
        }
    }

    /// Executa a ação principal decidida pelo Lua (botão grande da tela inicial).
    pub fn trigger_primary(&mut self, ctx: &egui::Context, now: f64) {
        if !self.decision.enabled {
            return;
        }
        match self.decision.primary.as_str() {
            "play" => self.start_game(ctx, now),
            "install" | "update" => self.start_update(),
            "retry" => self.spawn_check(),
            "update_launcher" => self.start_launcher_update(),
            _ => {}
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Eventos
    // ─────────────────────────────────────────────────────────────────────────

    fn drain_events(&mut self, ctx: &egui::Context, now: f64) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::CheckDone(outcome) => self.on_check_done(outcome, now),
                AppEvent::Update(upd) | AppEvent::LauncherEvent(upd) => self.on_update_event(upd),
                AppEvent::UpdateDone(res) => self.on_update_done(res, now),
                AppEvent::LauncherDownloaded(res) => self.on_launcher_downloaded(res, now),
                AppEvent::Game(gev) => self.on_game_event(gev, now),
            }
        }
        // Capturas de tela pedidas pelo modo de captura
        let shots: Vec<Arc<egui::ColorImage>> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
                .collect()
        });
        for image in shots {
            self.on_screenshot(image);
        }
    }

    fn on_check_done(&mut self, outcome: CheckOutcome, now: f64) {
        self.checked_at = outcome.checked_at.or(Some(util::now_unix()));
        match outcome.error {
            None => {
                self.check_state = CheckState::Done;
                self.check_error.clear();
                let raw = outcome.raw_releases;
                let manifest = outcome.manifest;
                self.apply_releases(raw.clone(), manifest.clone());
                if let Some(at) = self.checked_at {
                    service::save_cache(&self.paths, &raw, self.manifest.as_ref(), at);
                }
                let count = self.releases.len();
                match self.releases.first() {
                    Some(latest) => self.log(
                        "OK",
                        format!(
                            "verificação concluída: {} release(s); mais recente: {} ({})",
                            count, latest.version, latest.date
                        ),
                    ),
                    None => self.log("INFO", "verificação concluída: nenhuma release publicada ainda"),
                }
                self.auto_check_toast(now);
            }
            Some(err) => {
                self.check_state = CheckState::Error;
                self.check_error = err.clone();
                // Pode haver releases, mas o manifesto falhou: mantém as novidades.
                if !outcome.raw_releases.is_empty() {
                    self.apply_releases(outcome.raw_releases, outcome.manifest);
                }
                self.log("ERRO", format!("falha na verificação: {err}"));
                if self.capture.is_none() {
                    let msg = views::fmt(&self.strings.toast_check_failed, &[&err]);
                    self.toast(msg, ToastTone::Error, now);
                }
            }
        }
    }

    fn auto_check_toast(&mut self, now: f64) {
        if self.capture.is_some() {
            return;
        }
        let installed_ok = self.installed.as_ref().map(|s| s.is_ok(&self.paths)).unwrap_or(false);
        if let Some(latest) = self.releases.first().cloned() {
            let newer = installed_ok
                && self
                    .installed
                    .as_ref()
                    .map(|st| self.lua.version_compare(&latest.version, &st.version).unwrap_or(0) > 0)
                    .unwrap_or(false);
            if latest.ready && (newer || (!installed_ok && self.check_state == CheckState::Done)) {
                let msg = views::fmt(&self.strings.toast_check_found, &[&latest.version]);
                self.toast(msg, ToastTone::Info, now);
                return;
            }
            if installed_ok {
                self.toast(self.strings.toast_check_nothing_new.clone(), ToastTone::Ok, now);
            }
        } else if installed_ok {
            self.toast(self.strings.toast_check_nothing_new.clone(), ToastTone::Ok, now);
        }
    }

    fn on_update_event(&mut self, ev: UpdateEvent) {
        match ev {
            UpdateEvent::Phase(phase) => {
                if let UpdatePhase::Downloading { asset, .. } = &phase {
                    self.progress.asset = asset.clone();
                }
                self.progress.phase = phase;
            }
            UpdateEvent::Log(msg) => self.log("INFO", msg),
        }
    }

    fn on_update_done(&mut self, res: Result<InstalledState, String>, now: f64) {
        self.busy = None;
        match res {
            Ok(state) => {
                if let Err(e) = settings::save_state(&self.paths, &state) {
                    self.log("ERRO", format!("não foi possível salvar state.json: {e}"));
                }
                updater::prune_old_versions(&self.paths, &state.dir);
                self.log(
                    "OK",
                    format!(
                        "versão {} instalada em {}",
                        state.version,
                        self.paths.version_dir(&state.dir).display()
                    ),
                );
                let msg = views::fmt(&self.strings.toast_update_installed, &[&state.version]);
                self.toast(msg, ToastTone::Ok, now);
                self.installed = Some(state);
            }
            Err(e) => {
                self.log("ERRO", format!("falha na atualização: {e}"));
                let msg = views::fmt(&self.strings.toast_update_failed, &[&e]);
                self.toast(msg, ToastTone::Error, now);
            }
        }
    }

    fn on_launcher_downloaded(&mut self, res: Result<(PathBuf, String), String>, now: f64) {
        match res {
            Ok((path, version)) => {
                self.log("OK", format!("launcher {version} baixado; aplicando atualização"));
                let msg = views::fmt(&self.strings.toast_launcher_downloaded, &[&version]);
                self.toast(msg, ToastTone::Info, now);
                match updater::apply_launcher_update(&path) {
                    Ok(()) => {
                        std::process::exit(0);
                    }
                    Err(e) => {
                        self.busy = None;
                        self.progress = Progress::default();
                        self.log("ERRO", format!("falha ao aplicar o launcher: {e}"));
                        let msg = views::fmt(&self.strings.toast_launcher_download_failed, &[&e]);
                        self.toast(msg, ToastTone::Error, now);
                    }
                }
            }
            Err(e) => {
                self.busy = None;
                self.progress = Progress::default();
                self.log("ERRO", format!("falha ao baixar o launcher: {e}"));
                let msg = views::fmt(&self.strings.toast_launcher_download_failed, &[&e]);
                self.toast(msg, ToastTone::Error, now);
            }
        }
    }

    fn on_game_event(&mut self, ev: GameEvent, now: f64) {
        match ev {
            GameEvent::Output(line) => self.push_game_line(line),
            GameEvent::Exited { code, success } => {
                self.running_pid = None;
                let code_str = code.map(|c| c.to_string()).unwrap_or_else(|| "?".into());
                self.log(
                    if success { "INFO" } else { "AVISO" },
                    format!("jogo encerrado (código {code_str})"),
                );
                let msg = views::fmt(&self.strings.toast_game_exited, &[&code_str]);
                self.toast(msg, if success { ToastTone::Info } else { ToastTone::Error }, now);
                if let Some(cap) = &self.capture {
                    let _ = cap;
                }
            }
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Preferências
    // ─────────────────────────────────────────────────────────────────────────

    pub fn save_settings_now(&mut self, now: f64) {
        self.settings = settings::sanitize_settings(&self.lua, &self.cfg, self.settings.clone());
        if let Err(e) = settings::save_settings(&self.paths, &self.settings) {
            self.log("ERRO", format!("não foi possível salvar as configurações: {e}"));
        } else {
            self.settings_saved_until = now + 2.4;
        }
    }

    pub fn set_language(&mut self, lang: &str, now: f64) {
        if self.settings.language == lang {
            return;
        }
        self.settings.language = lang.to_string();
        self.save_settings_now(now);
        match self.lua.strings(lang) {
            Ok(s) => self.strings = s,
            Err(e) => self.log("ERRO", format!("falha ao carregar textos de {lang}: {e}")),
        }
        let raw = self.raw_releases.clone();
        let manifest = self.manifest.clone();
        self.apply_releases(raw, manifest);
        self.log("INFO", format!("idioma alterado para {lang}"));
    }

    pub fn set_page(&mut self, page: Page, now: f64) {
        if self.page != page {
            self.page = page;
            self.page_changed_at = now;
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Modo de captura de tela
    // ─────────────────────────────────────────────────────────────────────────

    fn set_capture_stage(&mut self, stage: CaptureStage, now: f64) {
        let page = match &stage {
            CaptureStage::Home | CaptureStage::StartUpdate | CaptureStage::Updating { .. } | CaptureStage::HomeDone => {
                Some(Page::Home)
            }
            CaptureStage::News => Some(Page::News),
            CaptureStage::Settings => Some(Page::Settings),
            CaptureStage::Logs => Some(Page::Logs),
            _ => None,
        };
        if let Some(p) = page {
            if self.page != p {
                self.page = p;
                self.page_changed_at = now;
            }
        }
        if let Some(cap) = self.capture.as_mut() {
            cap.stage = stage;
            cap.entered = now;
        }
    }

    fn capture_tick(&mut self, ctx: &egui::Context, now: f64) {
        let Some(cap) = self.capture.as_ref() else {
            return;
        };
        let stage = cap.stage.clone();
        let entered = cap.entered;
        let shot_pending = cap.shot_pending;
        let after = cap.after_shot.clone();
        let do_update = cap.do_update;

        let mut next: Option<CaptureStage> = None;
        let mut request: Option<&'static str> = None;
        let mut after_for_request: Option<CaptureStage> = None;
        let mut mark_shot = false;
        let mut trigger_update = false;
        let mut close = false;

        match stage {
            CaptureStage::WaitCheck => {
                if self.check_state != CheckState::Checking && !shot_pending && now - entered > 0.05 {
                    next = Some(CaptureStage::Home);
                }
            }
            CaptureStage::Home if !shot_pending && after.is_none() && now - entered > 0.50 => {
                request = Some("01-inicio.png");
                after_for_request = Some(CaptureStage::News);
            }
            CaptureStage::News if !shot_pending && after.is_none() && now - entered > 0.50 => {
                request = Some("02-novidades.png");
                after_for_request = Some(CaptureStage::Settings);
            }
            CaptureStage::Settings if !shot_pending && after.is_none() && now - entered > 0.50 => {
                request = Some("03-configuracoes.png");
                after_for_request = Some(CaptureStage::Logs);
            }
            CaptureStage::Logs if !shot_pending && after.is_none() && now - entered > 0.50 => {
                request = Some("04-registros.png");
                after_for_request = Some(if do_update {
                    CaptureStage::StartUpdate
                } else {
                    CaptureStage::Done
                });
            }
            CaptureStage::StartUpdate if !shot_pending && after.is_none() && now - entered > 0.05 => {
                trigger_update = true;
                next = Some(CaptureStage::Updating { shot_taken: false });
            }
            CaptureStage::Updating { shot_taken } => {
                // Espera o download passar de ~30% para a captura mostrar a barra em movimento;
                // se o pacote for pequeno/rápido demais, tira a foto depois de 2,5 s.
                let progressed = matches!(
                    &self.progress.phase,
                    UpdatePhase::Downloading { done, total, .. } if *total > 0 && *done * 10 >= *total * 3
                );
                if !shot_taken && !shot_pending && (progressed || now - entered > 2.5) {
                    request = Some("05-atualizando.png");
                    mark_shot = true;
                } else if shot_taken && !shot_pending && self.busy.is_none() && now - entered > 0.45 {
                    next = Some(CaptureStage::HomeDone);
                }
            }
            CaptureStage::HomeDone if !shot_pending && after.is_none() && now - entered > 0.50 => {
                request = Some("06-inicio-atualizado.png");
                after_for_request = Some(CaptureStage::Done);
            }
            CaptureStage::Done if now - entered > 0.25 => {
                close = true;
            }
            _ => {}
        }

        if request.is_some() || mark_shot {
            if let Some(cap) = self.capture.as_mut() {
                cap.shot_pending = true;
                cap.pending_name = request.map(str::to_string);
                cap.after_shot = after_for_request;
                if mark_shot {
                    if let CaptureStage::Updating { shot_taken } = &mut cap.stage {
                        *shot_taken = true;
                    }
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }

        if let Some(cap) = self.capture.as_mut() {
            if !cap.shot_pending {
                if let Some(next_after) = cap.after_shot.take() {
                    next = Some(next_after);
                }
            }
        }

        if trigger_update {
            self.trigger_primary(ctx, now);
        }
        if let Some(stage) = next {
            self.set_capture_stage(stage, now);
        }
        if close {
            if let Some(cap) = self.capture.as_mut() {
                cap.stage = CaptureStage::Finished;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn on_screenshot(&mut self, image: Arc<egui::ColorImage>) {
        let mut saved: Option<Result<PathBuf, String>> = None;
        if let Some(cap) = self.capture.as_mut() {
            if cap.shot_pending {
                let name = cap.pending_name.take().unwrap_or_else(|| "captura.png".into());
                let path = cap.dir.join(&name);
                let [w, h] = image.size;
                let mut buf = Vec::with_capacity(w * h * 4);
                for px in &image.pixels {
                    buf.extend_from_slice(&px.to_array());
                }
                let res = std::fs::create_dir_all(&cap.dir)
                    .map_err(|e| e.to_string())
                    .and_then(|_| {
                        image::save_buffer(&path, &buf, w as u32, h as u32, image::ExtendedColorType::Rgba8)
                            .map_err(|e| e.to_string())
                    });
                if res.is_ok() {
                    cap.shot_pending = false;
                } else {
                    cap.shot_pending = false;
                }
                saved = Some(match res {
                    Ok(()) => Ok(path),
                    Err(e) => Err(e),
                });
            }
        }
        match saved {
            Some(Ok(path)) => self.log("INFO", format!("captura salva: {}", path.display())),
            Some(Err(e)) => self.log("ERRO", format!("falha ao salvar captura: {e}")),
            None => {}
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Desenho: barra de título, barra lateral, toasts
    // ─────────────────────────────────────────────────────────────────────────

    fn paint_titlebar(&mut self, ui: &mut egui::Ui, full: Rect) {
        let rect = Rect::from_min_size(full.min, vec2(full.width(), TITLE_H));
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, theme::BG_DEEP);
        painter.line_segment(
            [pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)],
            Stroke::new(1.0_f32, theme::BORDER_SOFT),
        );

        // Marca
        let logo = Rect::from_min_size(pos2(rect.left() + 14.0, rect.top() + 8.0), vec2(28.0, 28.0));
        painter.image(
            self.tex_icon.id(),
            logo,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let g1 = painter.layout_no_wrap("MORTALHA".into(), theme::f_pixel(15.0), theme::GOLD);
        let tx = logo.right() + 10.0;
        let ty = rect.center().y - g1.size().y * 0.5 - 1.0;
        painter.galley(pos2(tx, ty), g1.clone(), theme::GOLD);
        let g2 = painter.layout_no_wrap(self.strings.title_launcher.clone(), theme::f_pixel(10.5), theme::FAINT);
        let ty2 = rect.center().y - g2.size().y * 0.5 + 1.0;
        painter.galley(pos2(tx + g1.size().x + 10.0, ty2), g2, theme::FAINT);

        // Botões da janela
        let btn = vec2(40.0, 30.0);
        let close_rect = Rect::from_min_size(pos2(rect.right() - 10.0 - btn.x, rect.top() + 7.0), btn);
        let min_rect = close_rect.translate(vec2(-(btn.x + 4.0), 0.0));
        let close_resp = ui.interact(close_rect, ui.id().with("tb_close"), Sense::click());
        let min_resp = ui.interact(min_rect, ui.id().with("tb_min"), Sense::click());

        let close_t = ui
            .ctx()
            .animate_bool_with_time(ui.id().with("tb_close_anim"), close_resp.hovered(), 0.12);
        if close_t > 0.0 {
            painter.rect_filled(close_rect, CornerRadius::same(8), theme::mix(Color32::TRANSPARENT, theme::CRIMSON, close_t * 0.9));
        }
        icons::paint(
            &painter,
            Icon::Close,
            close_rect.shrink(11.0),
            theme::mix(theme::MUTED, Color32::WHITE, close_t),
            1.6,
        );

        let min_t = ui
            .ctx()
            .animate_bool_with_time(ui.id().with("tb_min_anim"), min_resp.hovered(), 0.12);
        if min_t > 0.0 {
            painter.rect_filled(min_rect, CornerRadius::same(8), theme::mix(Color32::TRANSPARENT, theme::PANEL_3, min_t));
        }
        icons::paint(
            &painter,
            Icon::Minimize,
            min_rect.shrink(11.0),
            theme::mix(theme::MUTED, theme::TEXT, min_t),
            1.6,
        );

        // Arrastar / duplo clique
        let drag_rect = Rect::from_min_max(
            pos2(rect.left(), rect.top()),
            pos2(min_rect.left() - 8.0, rect.bottom()),
        );
        let drag = ui.interact(drag_rect, ui.id().with("tb_drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }

        if close_resp.clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if min_resp.clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
    }

    fn paint_sidebar(&mut self, ui: &mut egui::Ui, rect: Rect, now: f64) {
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, theme::SIDEBAR);
        painter.line_segment(
            [pos2(rect.right() - 0.5, rect.top()), pos2(rect.right() - 0.5, rect.bottom())],
            Stroke::new(1.0_f32, theme::BORDER_SOFT),
        );
        // brilho quente no topo da lateral
        views::paint_glow(&painter, pos2(rect.left() + 60.0, rect.top() + 10.0), 190.0, theme::alpha(theme::CRIMSON, 0.10));

        // Marca
        let logo = Rect::from_min_size(pos2(rect.left() + 22.0, rect.top() + 24.0), vec2(48.0, 48.0));
        painter.image(
            self.tex_icon.id(),
            logo,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let name_galley = painter.layout_no_wrap("MORTALHA".into(), theme::f_pixel(21.0), theme::TEXT);
        painter.galley(pos2(logo.right() + 12.0, logo.top() + 3.0), name_galley.clone(), theme::TEXT);
        let sub_galley = painter.layout_no_wrap(self.strings.title_launcher.clone(), theme::f_pixel(11.0), theme::GOLD);
        painter.galley(pos2(logo.right() + 13.0, logo.top() + 31.0), sub_galley, theme::GOLD);

        // Lema
        let tag_galley = painter.layout(
            self.strings.tagline.clone(),
            theme::f_text(12.0),
            theme::MUTED,
            rect.width() - 48.0,
        );
        painter.galley(pos2(rect.left() + 24.0, rect.top() + 88.0), tag_galley, theme::MUTED);

        // Navegação
        let nav_home = self.strings.nav_home.clone();
        let nav_news = self.strings.nav_news.clone();
        let nav_settings = self.strings.nav_settings.clone();
        let nav_logs = self.strings.nav_logs.clone();
        let items: [(Page, Icon, &str); 4] = [
            (Page::Home, Icon::Home, &nav_home),
            (Page::News, Icon::News, &nav_news),
            (Page::Settings, Icon::Settings, &nav_settings),
            (Page::Logs, Icon::Logs, &nav_logs),
        ];
        let mut y = rect.top() + 148.0;
        for (page, icon, label) in items {
            let item_rect = Rect::from_min_size(pos2(rect.left() + 14.0, y), vec2(rect.width() - 28.0, 46.0));
            let resp = ui.interact(item_rect, ui.id().with(("nav", page.index())), Sense::click());
            let active = self.page == page;
            let hover_t = ui
                .ctx()
                .animate_bool_with_time(ui.id().with(("nav_h", page.index())), resp.hovered(), 0.12);
            if active {
                painter.rect_filled(item_rect, CornerRadius::same(11), theme::alpha(theme::CRIMSON, 0.20));
                painter.rect_stroke(
                    item_rect,
                    CornerRadius::same(11),
                    Stroke::new(1.0_f32, theme::alpha(theme::CRIMSON_BRIGHT, 0.38)),
                    StrokeKind::Inside,
                );
                let bar = Rect::from_min_size(pos2(item_rect.left() + 1.0, item_rect.center().y - 10.0), vec2(3.0, 20.0));
                painter.rect_filled(bar, CornerRadius::same(2), theme::GOLD);
            } else if hover_t > 0.0 {
                painter.rect_filled(item_rect, CornerRadius::same(11), theme::alpha(Color32::WHITE, 0.045 * hover_t));
            }
            let fg_icon = if active {
                theme::GOLD_BRIGHT
            } else {
                theme::mix(theme::MUTED, theme::TEXT, hover_t)
            };
            let icon_rect = Rect::from_min_size(pos2(item_rect.left() + 15.0, item_rect.center().y - 10.0), vec2(20.0, 20.0));
            icons::paint(&painter, icon, icon_rect, fg_icon, 1.7);
            let fg_text = if active {
                theme::TEXT
            } else {
                theme::mix(theme::MUTED, theme::TEXT, hover_t)
            };
            painter.text(
                pos2(item_rect.left() + 48.0, item_rect.center().y),
                Align2::LEFT_CENTER,
                label,
                theme::f_medium(14.5),
                fg_text,
            );
            if resp.clicked() {
                self.set_page(page, now);
            }
            y += 46.0 + 6.0;
        }

        // Rodapé: versão + estado da conexão
        let version_text = format!("{} v{}", self.strings.sidebar_version_prefix, env!("CARGO_PKG_VERSION"));
        painter.text(
            pos2(rect.left() + 24.0, rect.bottom() - 18.0),
            Align2::LEFT_BOTTOM,
            version_text,
            theme::f_text(11.5),
            theme::FAINT,
        );

        let status_rect = Rect::from_min_size(
            pos2(rect.left() + 14.0, rect.bottom() - 18.0 - 24.0 - 58.0),
            vec2(rect.width() - 28.0, 58.0),
        );
        painter.rect_filled(status_rect, CornerRadius::same(12), theme::alpha(theme::PANEL, 0.75));
        painter.rect_stroke(
            status_rect,
            CornerRadius::same(12),
            Stroke::new(1.0_f32, theme::BORDER),
            StrokeKind::Inside,
        );
        let (dot, label, sub) = match self.check_state {
            CheckState::Checking => {
                let pulse = 0.55 + 0.45 * ((now * 3.2).sin() * 0.5 + 0.5) as f32;
                (theme::alpha(theme::WARN, pulse), self.strings.sidebar_checking.clone(), "GitHub".to_string())
            }
            CheckState::Error => (theme::BAD, self.strings.sidebar_offline.clone(), self.cfg.app.repo.clone()),
            CheckState::Idle if self.check_error.is_empty() => {
                (theme::FAINT, self.strings.sidebar_offline.clone(), self.cfg.app.repo.clone())
            }
            _ => (theme::OK, self.strings.sidebar_online.clone(), self.cfg.app.repo.clone()),
        };
        let dot_center = pos2(status_rect.left() + 18.0, status_rect.top() + 20.0);
        painter.circle_filled(dot_center, 4.5, dot);
        if matches!(self.check_state, CheckState::Done) {
            painter.circle_stroke(dot_center, 7.5, Stroke::new(1.0_f32, theme::alpha(theme::OK, 0.30)));
        }
        painter.text(
            pos2(status_rect.left() + 33.0, status_rect.top() + 20.0),
            Align2::LEFT_CENTER,
            label,
            theme::f_medium(12.5),
            theme::TEXT,
        );
        let sub_galley = painter.layout_no_wrap(views::elide(&sub, 26), theme::f_text(11.0), theme::FAINT);
        painter.galley(pos2(status_rect.left() + 14.0, status_rect.top() + 35.0), sub_galley, theme::FAINT);
    }

    fn paint_toasts(&mut self, ui: &mut egui::Ui, full: Rect, now: f64) {
        if self.toasts.is_empty() {
            return;
        }
        let painter = ui.painter().clone();
        let width = 380.0;
        let mut bottom = full.bottom() - 22.0;
        let toasts: Vec<Toast> = self.toasts.clone();
        for toast in toasts.iter().rev() {
            let (accent, icon) = match toast.tone {
                ToastTone::Ok => (theme::OK, Icon::Check),
                ToastTone::Error => (theme::BAD, Icon::Alert),
                ToastTone::Info => (theme::GOLD, Icon::Sparkles),
            };
            let galley = painter.layout(toast.text.clone(), theme::f_medium(13.0), theme::TEXT, width - 78.0);
            let h = (galley.size().y + 30.0).max(52.0);
            let rect = Rect::from_min_size(pos2(full.right() - 22.0 - width, bottom - h), vec2(width, h));
            let appear = ((now - toast.created) / 0.18).clamp(0.0, 1.0) as f32;
            let fade = ((toast.expires - now) / 0.35).clamp(0.0, 1.0) as f32;
            let a = appear.min(fade);
            let slide = (1.0 - appear) * 14.0;
            let rect = rect.translate(vec2(0.0, slide));
            painter.rect_filled(rect, CornerRadius::same(12), theme::alpha(theme::PANEL_2, 0.97 * a));
            painter.rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(1.0_f32, theme::alpha(theme::BORDER_STRONG, a)),
                StrokeKind::Inside,
            );
            let accent_bar = Rect::from_min_size(pos2(rect.left(), rect.top() + 10.0), vec2(3.0, rect.height() - 20.0));
            painter.rect_filled(accent_bar, CornerRadius::same(2), theme::alpha(accent, a));
            let icon_rect = Rect::from_center_size(pos2(rect.left() + 30.0, rect.center().y), vec2(18.0, 18.0));
            icons::paint(&painter, icon, icon_rect, theme::alpha(accent, a), 1.8);
            painter.galley(
                pos2(rect.left() + 50.0, rect.center().y - galley.size().y * 0.5),
                galley.clone(),
                theme::alpha(theme::TEXT, a),
            );
            let _ = galley;
            bottom -= h + 10.0;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);

        self.drain_events(ctx, now);
        self.toasts.retain(|t| t.expires > now);

        self.decision = self.compute_decision();
        self.launcher_update = self.compute_launcher_update();

        if self.capture.is_some() {
            self.capture_tick(ctx, now);
        }

        let mut primary_clicked = false;
        let mut banner_clicked = false;
        let mut refresh_clicked = false;

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let painter = ui.painter().clone();
                painter.rect_filled(full, 0.0, theme::BG);

                self.paint_titlebar(ui, full);

                let body = Rect::from_min_max(pos2(full.left(), full.top() + TITLE_H), full.max);
                let sidebar = Rect::from_min_size(body.min, vec2(SIDEBAR_W, body.height()));
                let content = Rect::from_min_max(pos2(body.left() + SIDEBAR_W, body.top()), body.max);
                self.paint_sidebar(ui, sidebar, now);

                let out = views::paint_content(self, ui, content, now);
                primary_clicked = out.primary_clicked;
                banner_clicked = out.banner_clicked;
                refresh_clicked = out.refresh_clicked;

                self.paint_toasts(ui, full, now);
            });

        if primary_clicked {
            self.trigger_primary(ctx, now);
        }
        if banner_clicked {
            self.start_launcher_update();
        }
        if refresh_clicked {
            self.spawn_check();
        }

        // Repaint contínuo enquanto algo está em andamento
        let animating = self.busy.is_some()
            || self.check_state == CheckState::Checking
            || self.capture.is_some()
            || !self.toasts.is_empty()
            || self.running_pid.is_some()
            || now - self.page_changed_at < 0.30
            || now < self.settings_saved_until;
        if animating {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
}

/// Carrega um PNG embutido como textura do egui.
pub fn load_texture_from_png(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
    options: egui::TextureOptions,
) -> Result<egui::TextureHandle, String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("imagem {name} inválida: {e}"))?
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Ok(ctx.load_texture(name, color, options))
}
