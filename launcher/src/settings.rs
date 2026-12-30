//! Preferências do usuário e estado da instalação (arquivos JSON).

use crate::model::LuaConfig;
use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    pub check_on_start: bool,
    pub minimize_on_play: bool,
    pub extra_args: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "pt-BR".into(),
            check_on_start: true,
            minimize_on_play: false,
            extra_args: String::new(),
        }
    }
}

/// Jogo instalado atualmente (gravado em `<dados>/state.json`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct InstalledState {
    /// Versão normalizada, ex.: "0.1.0" (também é o nome da pasta em versions/).
    pub version: String,
    /// Tag da release no GitHub, ex.: "v0.1.0".
    #[serde(default)]
    pub tag: String,
    /// Nome da pasta dentro de versions/.
    pub dir: String,
    /// Executável relativo à pasta da versão.
    pub executable: String,
    /// Argumentos padrão definidos no manifesto.
    #[serde(default)]
    pub args: Vec<String>,
    /// Tamanho somado dos arquivos instalados, em bytes.
    #[serde(default)]
    pub size: u64,
    /// Quando foi instalada (segundos desde a época Unix).
    #[serde(default)]
    pub installed_at: u64,
    /// Pasta versions/ usada na instalação (informativo; o caminho real vem de Paths).
    #[serde(default)]
    pub source: String,
}

impl InstalledState {
    pub fn version_dir(&self, paths: &Paths) -> PathBuf {
        paths.version_dir(&self.dir)
    }

    pub fn exe_path(&self, paths: &Paths) -> PathBuf {
        let base = self.version_dir(paths);
        Paths::safe_join(&base, &self.executable).unwrap_or_else(|| base.join(&self.executable))
    }

    /// Confere se o executável ainda está no disco.
    pub fn is_ok(&self, paths: &Paths) -> bool {
        self.exe_path(paths).is_file()
    }
}

pub fn load_settings(paths: &Paths) -> Settings {
    std::fs::read_to_string(paths.settings_file())
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(paths: &Paths, settings: &Settings) -> std::io::Result<()> {
    write_json_atomic(&paths.settings_file(), settings)
}

pub fn load_state(paths: &Paths) -> Option<InstalledState> {
    let raw = std::fs::read_to_string(paths.state_file()).ok()?;
    let state: InstalledState = serde_json::from_str(&raw).ok()?;
    if state.dir.is_empty() || state.executable.is_empty() {
        return None;
    }
    Some(state)
}

pub fn save_state(paths: &Paths, state: &InstalledState) -> std::io::Result<()> {
    write_json_atomic(&paths.state_file(), state)
}

pub fn clear_state(paths: &Paths) -> std::io::Result<()> {
    match std::fs::remove_file(paths.state_file()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Escreve JSON de forma atômica (arquivo temporário + rename).
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let data = serde_json::to_vec_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Valida as configurações pelo Lua (idioma, limites de texto, padrões).
pub fn sanitize_settings(
    lua: &crate::lua_engine::LuaEngine,
    cfg: &LuaConfig,
    settings: Settings,
) -> Settings {
    lua.sanitize_settings(&settings, cfg).unwrap_or_else(|_| {
        let mut s = settings;
        if !cfg.app.languages.iter().any(|l| l == &s.language) {
            s.language = cfg.app.default_language.clone();
        }
        let max = cfg.limits.extra_args;
        if s.extra_args.chars().count() > max {
            s.extra_args = s.extra_args.chars().take(max).collect();
        }
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_e_padroes() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::from_root(dir.path().to_path_buf());
        paths.ensure().unwrap();
        assert_eq!(load_settings(&paths), Settings::default());
        let s = Settings {
            language: "en".into(),
            check_on_start: false,
            minimize_on_play: true,
            extra_args: "--dev".into(),
        };
        save_settings(&paths, &s).unwrap();
        assert_eq!(load_settings(&paths), s);
        // arquivo parcial usa padrões
        std::fs::write(paths.settings_file(), r#"{"language":"en"}"#).unwrap();
        let partial = load_settings(&paths);
        assert_eq!(partial.language, "en");
        assert!(partial.check_on_start);
    }

    #[test]
    fn state_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::from_root(dir.path().to_path_buf());
        paths.ensure().unwrap();
        assert!(load_state(&paths).is_none());
        let st = InstalledState {
            version: "0.1.0".into(),
            tag: "v0.1.0".into(),
            dir: "0.1.0".into(),
            executable: "mortalha".into(),
            args: vec![],
            size: 1234,
            installed_at: 42,
            source: "teste".into(),
        };
        save_state(&paths, &st).unwrap();
        assert_eq!(load_state(&paths).unwrap(), st);
        clear_state(&paths).unwrap();
        assert!(load_state(&paths).is_none());
    }

    #[test]
    fn safe_join_recusa_travessia() {
        let base = Path::new("/tmp/base");
        assert_eq!(
            Paths::safe_join(base, "lua/main.lua"),
            Some(PathBuf::from("/tmp/base/lua/main.lua"))
        );
        assert_eq!(Paths::safe_join(base, "../fora"), None);
        assert_eq!(Paths::safe_join(base, "a/../../b"), None);
        assert_eq!(Paths::safe_join(base, "/etc/passwd"), None);
        assert_eq!(Paths::safe_join(base, ""), None);
        assert_eq!(Paths::safe_join(base, "C:\\x"), None);
    }
}
