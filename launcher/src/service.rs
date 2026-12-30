//! Verificação de atualizações (compartilhada entre interface e CLI) e cache local.

use crate::github::GitHub;
use crate::lua_engine::{current_arch, current_os, LuaEngine};
use crate::model::{LuaConfig, Manifest, NormalizedRelease, Release};
use crate::paths::Paths;
use crate::updater::fetch_manifest;
use crate::util::now_unix;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default)]
pub struct CheckOutcome {
    pub raw_releases: Vec<Release>,
    pub releases: Vec<NormalizedRelease>,
    pub manifest: Option<Manifest>,
    pub error: Option<String>,
    pub checked_at: Option<u64>,
}

impl CheckOutcome {
    pub fn failed(message: impl Into<String>) -> Self {
        Self {
            error: Some(message.into()),
            ..Default::default()
        }
    }
}

/// Busca as releases no GitHub, normaliza tudo pelo Lua e lê o manifesto da mais recente.
pub fn run_check(cfg: &LuaConfig, lang: &str, gh: &GitHub, lua: &LuaEngine) -> CheckOutcome {
    let raw = match gh.releases() {
        Ok(r) => r,
        Err(e) => return CheckOutcome::failed(e.message),
    };
    let releases = match lua.normalize_releases(&raw, current_os(), current_arch(), cfg, lang) {
        Ok(r) => r,
        Err(e) => return CheckOutcome::failed(format!("falha ao interpretar as releases: {e}")),
    };
    let mut manifest = None;
    let mut error = None;
    if let Some(latest) = releases.first() {
        if latest.manifest_asset.is_some() {
            match fetch_manifest(gh, latest) {
                Ok(m) => manifest = m,
                Err(e) => error = Some(format!("manifesto da versão {}: {e}", latest.version)),
            }
        }
    }
    CheckOutcome {
        raw_releases: raw,
        releases,
        manifest,
        error,
        checked_at: Some(now_unix()),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Cache da última verificação (para mostrar novidades e permitir jogar offline)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CheckCache {
    #[serde(default)]
    pub raw_releases: Vec<Release>,
    #[serde(default)]
    pub manifest: Option<Manifest>,
    #[serde(default)]
    pub checked_at: u64,
}

pub fn load_cache(paths: &Paths) -> Option<CheckCache> {
    let raw = std::fs::read_to_string(paths.last_check_file()).ok()?;
    let cache: CheckCache = serde_json::from_str(&raw).ok()?;
    if cache.raw_releases.is_empty() {
        return None;
    }
    Some(cache)
}

pub fn save_cache(paths: &Paths, raw_releases: &[Release], manifest: Option<&Manifest>, checked_at: u64) {
    let cache = CheckCache {
        raw_releases: raw_releases.to_vec(),
        manifest: manifest.cloned(),
        checked_at,
    };
    let _ = crate::settings::write_json_atomic(&paths.last_check_file(), &cache);
}
