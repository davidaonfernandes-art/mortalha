//! Cliente mínimo da API do GitHub (releases) e downloads.

use crate::model::Release;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

pub const USER_AGENT: &str = concat!("MortalhaLauncher/", env!("CARGO_PKG_VERSION"));
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
const MAX_TEXT_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct HttpError {
    pub status: Option<u16>,
    pub message: String,
}

impl HttpError {
    fn new(status: Option<u16>, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

#[derive(Clone)]
pub struct GitHub {
    pub api_base: String,
    pub repo: String,
    pub token: Option<String>,
    agent: ureq::Agent,
}

impl GitHub {
    pub fn new(api_base: &str, repo: &str, token: Option<String>) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(12))
            .timeout(Duration::from_secs(45))
            .user_agent(USER_AGENT)
            .build();
        Self {
            api_base: api_base.trim_end_matches('/').to_string(),
            repo: repo.trim().trim_matches('/').to_string(),
            token: token.filter(|t| !t.trim().is_empty()),
            agent,
        }
    }

    pub fn from_env(api_base: &str, repo: &str) -> Self {
        Self::new(api_base, repo, std::env::var("GITHUB_TOKEN").ok())
    }

    fn prepare(&self, url: &str, accept: &str) -> ureq::Request {
        let mut req = self
            .agent
            .get(url)
            .set("Accept", accept)
            .set("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = &self.token {
            req = req.set("Authorization", &format!("Bearer {token}"));
        }
        req
    }

    fn send(&self, req: ureq::Request) -> Result<ureq::Response, HttpError> {
        match req.call() {
            Ok(r) => Ok(r),
            Err(ureq::Error::Status(code, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                let api_msg = serde_json::from_str::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(str::to_string))
                    .unwrap_or_default();
                Err(HttpError::new(Some(code), friendly_http_error(code, &api_msg)))
            }
            Err(ureq::Error::Transport(t)) => Err(HttpError::new(
                None,
                format!("sem conexão com o GitHub ({t})"),
            )),
        }
    }

    /// Lista as releases (mais recentes primeiro). Repositório sem releases → lista vazia.
    pub fn releases(&self) -> Result<Vec<Release>, HttpError> {
        let url = format!(
            "{}/repos/{}/releases?per_page=30",
            self.api_base, self.repo
        );
        let req = self.prepare(&url, "application/vnd.github+json");
        let resp = match self.send(req) {
            Ok(r) => r,
            Err(e) if e.status == Some(404) => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let body = resp
            .into_string()
            .map_err(|e| HttpError::new(None, format!("resposta inválida do GitHub ({e})")))?;
        let list: Vec<Release> = serde_json::from_str(&body)
            .map_err(|e| HttpError::new(None, format!("resposta inesperada do GitHub ({e})")))?;
        Ok(list.into_iter().filter(|r| !r.draft).collect())
    }

    /// Baixa um texto pequeno (ex.: manifest.json).
    pub fn fetch_text(&self, url: &str) -> Result<String, HttpError> {
        let req = self.prepare(url, "application/octet-stream");
        let resp = self.send(req)?;
        let mut text = String::new();
        resp.into_reader()
            .take(MAX_TEXT_BYTES)
            .read_to_string(&mut text)
            .map_err(|e| HttpError::new(None, format!("falha ao ler resposta ({e})")))?;
        Ok(text)
    }

    /// Baixa um arquivo para `dest`, informando progresso (bytes baixados, total).
    ///
    /// O total é 0 quando o servidor não envia Content-Length.
    pub fn download_to_file(
        &self,
        url: &str,
        dest: &Path,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<u64, HttpError> {
        let req = self.prepare(url, "application/octet-stream");
        let resp = self.send(req)?;
        let total = resp
            .header("Content-Length")
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| HttpError::new(None, format!("não foi possível criar {}: {e}", parent.display())))?;
        }
        let mut file = std::fs::File::create(dest)
            .map_err(|e| HttpError::new(None, format!("não foi possível gravar {}: {e}", dest.display())))?;
        let mut reader = resp.into_reader();
        let mut buf = [0u8; 64 * 1024];
        let mut done: u64 = 0;
        progress(0, total);
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| HttpError::new(None, format!("download interrompido ({e})")))?;
            if n == 0 {
                break;
            }
            done += n as u64;
            if done > MAX_DOWNLOAD_BYTES {
                return Err(HttpError::new(None, "arquivo grande demais para o launcher"));
            }
            file.write_all(&buf[..n])
                .map_err(|e| HttpError::new(None, format!("falha ao gravar o download ({e})")))?;
            progress(done, total);
        }
        file.flush()
            .map_err(|e| HttpError::new(None, format!("falha ao finalizar o download ({e})")))?;
        Ok(if total > 0 { total } else { done })
    }
}

fn friendly_http_error(code: u16, api_msg: &str) -> String {
    let lower = api_msg.to_lowercase();
    if lower.contains("rate limit") {
        return format!(
            "limite de requisições do GitHub atingido (HTTP {code}). Tente novamente mais tarde ou defina GITHUB_TOKEN. [{api_msg}]"
        );
    }
    match code {
        404 => "recurso não encontrado no GitHub (404)".to_string(),
        401 => "credencial do GitHub inválida (401)".to_string(),
        403 => format!("acesso negado pelo GitHub (403) [{api_msg}]"),
        500..=599 => format!("o GitHub está com problemas (HTTP {code}). Tente novamente em instantes."),
        _ => {
            if api_msg.is_empty() {
                format!("erro HTTP {code}")
            } else {
                format!("erro HTTP {code}: {api_msg}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mensagens_amigaveis() {
        assert!(friendly_http_error(403, "API rate limit exceeded for 1.2.3.4").contains("limite de requisições"));
        assert!(friendly_http_error(500, "").contains("problemas"));
        assert_eq!(friendly_http_error(404, "Not Found"), "recurso não encontrado no GitHub (404)");
    }

    #[test]
    fn agente_e_repo_normalizados() {
        let gh = GitHub::new("http://127.0.0.1:9/", "/dono/repo/", Some("  ".into()));
        assert_eq!(gh.api_base, "http://127.0.0.1:9");
        assert_eq!(gh.repo, "dono/repo");
        assert!(gh.token.is_none());
    }
}
