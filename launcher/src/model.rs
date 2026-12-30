//! Tipos de dados compartilhados entre Lua, rede, disco e interface.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ─────────────────────────────────────────────────────────────────────────────
// Configuração vinda de lua/config.lua
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LuaConfig {
    pub app: AppConfig,
    pub assets: AssetsConfig,
    pub limits: Limits,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppConfig {
    pub name: String,
    pub game: String,
    pub repo: String,
    pub api_base: String,
    pub default_language: String,
    pub languages: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AssetsConfig {
    /// plataforma ("linux_x64") -> nome do arquivo do jogo
    pub game: BTreeMap<String, String>,
    pub manifest: String,
    /// plataforma ("linux_x64") -> nome do binário do launcher
    pub launcher: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Limits {
    pub extra_args: usize,
    pub log_lines: usize,
}

// ─────────────────────────────────────────────────────────────────────────────
// Textos da interface (lua/launcher.lua -> strings)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Strings {
    pub nav_home: String,
    pub nav_news: String,
    pub nav_settings: String,
    pub nav_logs: String,

    pub title_launcher: String,
    pub tagline: String,
    pub window_title: String,
    pub sidebar_online: String,
    pub sidebar_offline: String,
    pub sidebar_checking: String,
    pub sidebar_version_prefix: String,

    pub page_home_eyebrow: String,
    pub page_home_title: String,
    pub page_home_sub: String,
    pub page_news_eyebrow: String,
    pub page_news_title: String,
    pub page_news_sub: String,
    pub page_settings_eyebrow: String,
    pub page_settings_title: String,
    pub page_settings_sub: String,
    pub page_logs_eyebrow: String,
    pub page_logs_title: String,
    pub page_logs_sub: String,

    pub card_installed: String,
    pub card_latest: String,
    pub card_status: String,
    pub card_installed_sub_ok: String,
    pub card_installed_sub_none: String,
    pub card_latest_sub: String,
    pub card_latest_sub_none: String,

    pub status_ready: String,
    pub status_update: String,
    pub status_not_installed: String,
    pub status_checking: String,
    pub status_error: String,
    pub status_installing: String,
    pub status_running: String,
    pub status_unavailable: String,
    pub status_launcher_updating: String,
    pub status_ready_sub: String,
    pub status_update_sub: String,
    pub status_installing_sub: String,
    pub status_running_sub: String,
    pub status_offline_sub: String,
    pub status_not_installed_sub: String,
    pub status_unavailable_sub: String,
    pub status_checking_sub: String,
    pub status_launcher_sub: String,
    pub not_installed: String,
    pub no_value: String,

    pub btn_play: String,
    pub btn_play_sub: String,
    pub btn_install: String,
    pub btn_install_sub: String,
    pub btn_update: String,
    pub btn_update_sub: String,
    pub btn_running: String,
    pub btn_running_sub: String,
    pub btn_wait: String,
    pub btn_wait_sub: String,
    pub btn_launcher_wait: String,
    pub btn_launcher_wait_sub: String,
    pub btn_checking: String,
    pub btn_checking_sub: String,
    pub btn_retry: String,
    pub btn_retry_sub: String,
    pub btn_unavailable: String,
    pub btn_unavailable_sub: String,
    pub btn_no_asset_sub: String,

    pub hint_offline: String,
    pub hint_offline_retry: String,
    pub hint_no_release: String,

    pub badge_new: String,
    pub badge_installed: String,
    pub badge_ready: String,
    pub badge_installing: String,
    pub badge_running: String,
    pub badge_unavailable: String,

    pub hero_default_title: String,
    pub hero_sub: String,

    pub launcher_banner: String,
    pub launcher_banner_no_asset: String,
    pub banner_update_launcher: String,

    pub check_updates: String,
    pub checking: String,
    pub checked_at: String,
    pub see_all_news: String,
    pub latest_notes: String,
    pub latest_notes_generic: String,
    pub latest_notes_empty: String,

    pub progress_downloading: String,
    pub progress_downloading_launcher: String,
    pub progress_verifying: String,
    pub progress_extracting: String,
    pub progress_finishing: String,
    pub progress_starting: String,
    pub progress_bytes: String,

    pub news_empty_title: String,
    pub news_empty_text: String,
    pub news_current: String,
    pub news_open_github: String,
    pub news_prerelease: String,
    pub news_notes_empty: String,
    pub news_section_default: String,
    pub offline_news: String,

    pub settings_check_on_start: String,
    pub settings_check_on_start_hint: String,
    pub settings_minimize: String,
    pub settings_minimize_hint: String,
    pub settings_extra_args: String,
    pub settings_extra_args_hint: String,
    pub settings_extra_args_placeholder: String,
    pub settings_language: String,
    pub settings_language_hint: String,
    pub settings_folder: String,
    pub settings_folder_hint: String,
    pub settings_open_folder: String,
    pub settings_copy_path: String,
    pub settings_saved: String,
    pub settings_saved_hint: String,
    pub settings_section_general: String,
    pub settings_section_game: String,
    pub settings_section_about: String,

    pub logs_tab_launcher: String,
    pub logs_tab_game: String,
    pub logs_empty_launcher: String,
    pub logs_empty_game: String,
    pub logs_copy: String,
    pub logs_open_folder: String,
    pub logs_clear: String,
    pub logs_lines: String,
    pub logs_game_hint: String,

    pub toast_update_installed: String,
    pub toast_update_failed: String,
    pub toast_check_nothing_new: String,
    pub toast_check_found: String,
    pub toast_check_failed: String,
    pub toast_game_started: String,
    pub toast_game_exited: String,
    pub toast_game_failed: String,
    pub toast_launcher_downloaded: String,
    pub toast_launcher_download_failed: String,
    pub toast_launcher_applied: String,
    pub toast_copied: String,
    pub toast_folder_open_failed: String,

    pub title_minimize: String,
    pub title_close: String,
    pub footer_made: String,
    pub repo_label: String,
    pub release_notes_of: String,
    pub unknown_error: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// GitHub
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Release {
    #[serde(default)]
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub html_url: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ReleaseAsset {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub digest: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// Releases normalizadas (lua/launcher.lua -> normalize_release)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct AssetInfo {
    pub name: String,
    pub url: String,
    pub size: u64,
    #[serde(default)]
    pub size_label: String,
    /// Digest informado pela API do GitHub, ex.: "sha256:abc...".
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct NotesSection {
    pub title: String,
    pub items: Vec<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct NormalizedRelease {
    pub tag: String,
    pub version: String,
    pub title: String,
    pub date: String,
    pub published_at: String,
    pub body: String,
    pub url: String,
    pub prerelease: bool,
    pub sections: Vec<NotesSection>,
    pub game_asset: Option<AssetInfo>,
    pub manifest_asset: Option<AssetInfo>,
    pub launcher_asset: Option<AssetInfo>,
    pub ready: bool,
    pub size_label: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// Manifesto publicado junto com cada release (asset manifest.json)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Manifest {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// caminho relativo -> sha256 (hex)
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub launcher: Option<LauncherInfo>,
    /// Manifesto por plataforma ("linux_x64", "windows_x64", ...). Quando a
    /// plataforma atual está aqui, ela vale no lugar dos campos acima (que
    /// continuam sendo o padrão para launchers antigos).
    #[serde(default)]
    pub platforms: BTreeMap<String, ManifestPlatform>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ManifestPlatform {
    #[serde(default)]
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub launcher: Option<LauncherInfo>,
}

impl Manifest {
    /// Resolve o manifesto para uma plataforma, caindo nos campos de cima
    /// quando a release só tem o pacote padrão (Linux).
    pub fn for_platform(&self, platform_key: &str) -> Manifest {
        match self.platforms.get(platform_key) {
            Some(p) if !p.executable.trim().is_empty() && !p.files.is_empty() => Manifest {
                version: self.version.clone(),
                tag: self.tag.clone(),
                executable: p.executable.clone(),
                args: p.args.clone(),
                files: p.files.clone(),
                launcher: p.launcher.clone(),
                platforms: BTreeMap::new(),
            },
            _ => {
                let mut m = self.clone();
                m.platforms.clear();
                m
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct LauncherInfo {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub asset: String,
    #[serde(default)]
    pub sha256: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// Decisão da tela inicial (lua/launcher.lua -> decide)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct DecideCtx {
    pub lang: String,
    pub launcher_version: String,
    pub installed_version: Option<String>,
    pub installed_ok: bool,
    pub latest_version: Option<String>,
    pub latest_title: String,
    pub latest_date: String,
    pub latest_size: String,
    pub latest_ready: bool,
    pub has_release: bool,
    pub has_news: bool,
    pub launcher_latest: Option<String>,
    pub launcher_available: bool,
    pub check_state: String,
    pub check_error: String,
    pub busy: String,
    pub running: bool,
    pub repo: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Decision {
    pub primary: String,
    pub enabled: bool,
    pub tone: String,
    pub primary_label: String,
    pub primary_sub: String,
    pub badge: String,
    pub hero_title: String,
    pub hero_subtitle: String,
    pub status_key: String,
    pub status_text: String,
    pub status_sub: String,
    pub status_tone: String,
    pub hint: String,
    pub version_installed: String,
    pub version_latest: String,
    pub card_installed_sub: String,
    pub card_latest_sub: String,
    pub card_status_sub: String,
    pub banner: String,
    pub banner_action: String,
    pub latest_notes_title: String,
}
