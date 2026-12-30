use std::path::{Path, PathBuf};

/// Diretórios usados pelo launcher.
///
/// Padrão no Linux (XDG):
///   config: ~/.config/mortalha
///   dados:  ~/.local/share/mortalha   (versões do jogo e logs)
///   cache:  ~/.cache/mortalha         (downloads e atualizações do launcher)
///
/// `MORTALHA_HOME` sobrescreve tudo (útil para testes e instalações portáteis).
#[derive(Clone, Debug)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl Paths {
    pub fn resolve() -> Self {
        if let Some(home) = std::env::var_os("MORTALHA_HOME").filter(|s| !s.is_empty()) {
            return Self::from_root(PathBuf::from(home));
        }
        let dirs = directories::ProjectDirs::from("", "", "mortalha");
        match dirs {
            Some(d) => Self {
                config_dir: d.config_dir().to_path_buf(),
                data_dir: d.data_dir().to_path_buf(),
                cache_dir: d.cache_dir().to_path_buf(),
            },
            None => Self::from_root(PathBuf::from(".mortalha")),
        }
    }

    /// Raiz explícita (usada com `--home` e nos testes).
    pub fn from_root(root: PathBuf) -> Self {
        Self {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
        }
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.config_dir)?;
        std::fs::create_dir_all(self.versions_dir())?;
        std::fs::create_dir_all(self.logs_dir())?;
        std::fs::create_dir_all(&self.cache_dir)?;
        Ok(())
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }

    pub fn state_file(&self) -> PathBuf {
        self.data_dir.join("state.json")
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.data_dir.join("versions")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    pub fn launcher_log(&self) -> PathBuf {
        self.logs_dir().join("launcher.log")
    }

    pub fn game_log(&self) -> PathBuf {
        self.logs_dir().join("game.log")
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.cache_dir.join("downloads")
    }

    pub fn updates_dir(&self) -> PathBuf {
        self.cache_dir.join("updates")
    }

    pub fn last_check_file(&self) -> PathBuf {
        self.cache_dir.join("last_check.json")
    }

    /// Caminho da versão instalada: `<dados>/versions/<dir>`.
    pub fn version_dir(&self, dir: &str) -> PathBuf {
        self.versions_dir().join(dir)
    }

    /// Caminho de um arquivo relativo dentro de uma pasta, recusando travessias.
    pub fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
        if rel.starts_with('/') || rel.starts_with('\\') {
            return None;
        }
        let rel = rel.replace('\\', "/");
        let mut out = base.to_path_buf();
        for part in rel.split('/') {
            if part.is_empty() || part == "." {
                continue;
            }
            if part == ".." || part.contains(':') {
                return None;
            }
            out.push(part);
        }
        if out == base {
            return None;
        }
        Some(out)
    }
}
