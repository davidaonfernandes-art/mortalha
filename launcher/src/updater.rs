//! Download, verificação (sha256), extração e instalação das versões do jogo,
//! além da auto-atualização do próprio launcher.

use crate::github::GitHub;
use crate::model::{AssetInfo, Manifest, NormalizedRelease};
use crate::paths::Paths;
use crate::settings::InstalledState;
use crate::util::{now_unix, sha256_file};
use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

const MAX_FILES_IN_PACKAGE: usize = 20_000;

#[derive(Clone, Debug, Default)]
pub enum UpdatePhase {
    #[default]
    Starting,
    Downloading { asset: String, done: u64, total: u64 },
    Verifying,
    Extracting,
    Finishing,
}

#[derive(Clone, Debug)]
pub enum UpdateEvent {
    Phase(UpdatePhase),
    Log(String),
}

/// Transforma um caminho relativo vindo de fora em algo seguro (sem `..`,
/// sem raiz, sem letra de unidade, sem componentes vazios).
pub fn safe_rel(input: &str) -> Option<PathBuf> {
    if input.starts_with('/') || input.starts_with('\\') {
        return None;
    }
    let cleaned = input.replace('\\', "/");
    let mut out = PathBuf::new();
    for part in cleaned.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') || part.contains('\0') {
            return None;
        }
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn valid_version_dir(version: &str) -> bool {
    !version.is_empty()
        && version != "."
        && version != ".."
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

fn base_name(name: &str) -> Option<String> {
    let cleaned = name.replace('\\', "/");
    let last = cleaned.rsplit('/').next()?.trim();
    if last.is_empty() || last == "." || last == ".." {
        None
    } else {
        Some(last.to_string())
    }
}

fn emit_download(cb: &mut dyn FnMut(UpdateEvent), asset: &str, done: u64, total: u64, last: &mut u64, force: bool) {
    // Emite no início, a cada 96 KB e no final, para não inundar a interface.
    if force || done == total || done == 0 || done.saturating_sub(*last) >= 96 * 1024 {
        *last = done;
        cb(UpdateEvent::Phase(UpdatePhase::Downloading {
            asset: asset.to_string(),
            done,
            total,
        }));
    }
}

/// Baixa, confere e instala uma release do jogo. O estado só é gravado pelo
/// chamador (depois de `install_release` devolver Ok).
pub fn install_release(
    paths: &Paths,
    gh: &GitHub,
    release: &NormalizedRelease,
    manifest: &Manifest,
    cb: &mut dyn FnMut(UpdateEvent),
) -> Result<InstalledState, String> {
    let version = release.version.trim().to_string();
    if !valid_version_dir(&version) {
        return Err(format!("versão inválida na release: '{version}'"));
    }
    if !manifest.version.trim().is_empty() && manifest.version.trim() != version {
        return Err(format!(
            "o manifesto é da versão {} mas a release é {version}",
            manifest.version
        ));
    }
    let asset = release
        .game_asset
        .as_ref()
        .ok_or_else(|| "a release não tem pacote do jogo para esta plataforma".to_string())?;
    if asset.url.is_empty() {
        return Err("o pacote do jogo está sem link de download".to_string());
    }
    if manifest.files.is_empty() {
        return Err("o manifesto não lista nenhum arquivo".to_string());
    }
    let exe_rel = safe_rel(manifest.executable.trim())
        .ok_or_else(|| format!("executável inválido no manifesto: '{}'", manifest.executable))?;
    let exe_rel_str = exe_rel.to_string_lossy().replace('\\', "/");

    let file_name = base_name(&asset.name).unwrap_or_else(|| format!("mortalha-{version}.tar.gz"));
    let lower = file_name.to_lowercase();
    let is_zip = lower.ends_with(".zip");
    if !is_zip && !lower.ends_with(".tar.gz") {
        return Err(format!(
            "formato de pacote não suportado: '{file_name}' (esperado .tar.gz ou .zip)"
        ));
    }

    cb(UpdateEvent::Log(format!(
        "iniciando instalação da versão {version} ({})",
        asset.size_label
    )));
    cb(UpdateEvent::Phase(UpdatePhase::Starting));

    // 1) Download
    fs::create_dir_all(paths.downloads_dir()).map_err(|e| format!("não foi possível criar a pasta de downloads: {e}"))?;
    let part_path = paths.downloads_dir().join(format!("{file_name}.part"));
    let _ = fs::remove_file(&part_path);
    let mut last_emit = 0u64;
    let asset_name_for_cb = file_name.clone();
    gh.download_to_file(&asset.url, &part_path, &mut |done, total| {
        let total = if total == 0 { asset.size } else { total };
        emit_download(cb, &asset_name_for_cb, done, total, &mut last_emit, false);
    })
    .map_err(|e| format!("falha no download: {e}"))?;
    cb(UpdateEvent::Log(format!("download concluído: {file_name}")));

    // 2) Hash do pacote (quando o GitHub informa o digest)
    let digest = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(|d| d.trim().to_lowercase())
        .filter(|d| d.len() == 64);
    if let Some(digest) = digest {
        cb(UpdateEvent::Phase(UpdatePhase::Verifying));
        let actual = sha256_file(&part_path)?;
        if actual != digest {
            let _ = fs::remove_file(&part_path);
            return Err(format!(
                "o pacote baixado não confere com o hash publicado (esperado {digest}, obtido {actual})"
            ));
        }
        cb(UpdateEvent::Log("hash do pacote confere com o publicado".into()));
    }

    // 3) Extração em pasta temporária
    cb(UpdateEvent::Phase(UpdatePhase::Extracting));
    fs::create_dir_all(paths.versions_dir()).map_err(|e| format!("não foi possível criar a pasta de versões: {e}"))?;
    let staging = paths
        .versions_dir()
        .join(format!(".staging-{version}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| format!("não foi possível criar a pasta temporária: {e}"))?;

    let extracted = if is_zip {
        extract_zip(&part_path, &staging)
    } else {
        extract_tar_gz(&part_path, &staging)
    };
    if let Err(e) = extracted {
        let _ = fs::remove_dir_all(&staging);
        let _ = fs::remove_file(&part_path);
        return Err(format!("falha ao extrair o pacote: {e}"));
    }

    // 4) Verificação dos hashes do manifesto
    cb(UpdateEvent::Phase(UpdatePhase::Verifying));
    let verify_result = verify_files(&staging, manifest);
    if let Err(e) = verify_result {
        let _ = fs::remove_dir_all(&staging);
        let _ = fs::remove_file(&part_path);
        return Err(format!("pacote corrompido: {e}"));
    }
    let exe_in_staging = staging.join(&exe_rel);
    if !exe_in_staging.is_file() {
        let _ = fs::remove_dir_all(&staging);
        let _ = fs::remove_file(&part_path);
        return Err(format!(
            "o executável '{}' não está no pacote",
            exe_rel_str
        ));
    }
    ensure_executable(&exe_in_staging);

    // 5) Publica a pasta final
    cb(UpdateEvent::Phase(UpdatePhase::Finishing));
    let final_dir = paths.version_dir(&version);
    if final_dir.exists() {
        fs::remove_dir_all(&final_dir).map_err(|e| {
            let _ = fs::remove_dir_all(&staging);
            format!("não foi possível substituir a pasta {}: {e}", final_dir.display())
        })?;
    }
    if let Err(e) = fs::rename(&staging, &final_dir) {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("não foi possível finalizar a instalação: {e}"));
    }
    let _ = fs::remove_file(&part_path);
    cb(UpdateEvent::Log(format!("arquivos verificados e instalados em {}", final_dir.display())));

    let size = manifest
        .files
        .keys()
        .filter_map(|rel| safe_rel(rel))
        .filter_map(|rel| fs::metadata(final_dir.join(rel)).ok())
        .map(|m| m.len())
        .sum();

    Ok(InstalledState {
        version,
        tag: release.tag.clone(),
        dir: release.version.clone(),
        executable: exe_rel_str,
        args: manifest.args.clone(),
        size,
        installed_at: now_unix(),
        source: "github".into(),
    })
}

fn verify_files(dir: &Path, manifest: &Manifest) -> Result<(), String> {
    for (rel, expected) in &manifest.files {
        let rel_path = safe_rel(rel).ok_or_else(|| format!("caminho inválido no manifesto: '{rel}'"))?;
        let full = dir.join(&rel_path);
        if !full.is_file() {
            return Err(format!("arquivo ausente: {rel}"));
        }
        let actual = sha256_file(&full)?;
        if actual != expected.trim().to_lowercase() {
            return Err(format!("hash diferente para {rel}"));
        }
    }
    Ok(())
}

fn extract_tar_gz(archive: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(archive).map_err(|e| e.to_string())?;
    let decoder = GzDecoder::new(BufReader::new(file));
    let mut tar = tar::Archive::new(decoder);
    let entries = tar.entries().map_err(|e| e.to_string())?;
    let mut files = 0usize;
    for entry in entries {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let etype = entry.header().entry_type();
        let raw_path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let rel_str = raw_path.to_string_lossy().replace('\\', "/");
        if etype.is_dir() {
            // Pacotes criados com `tar -cf - .` trazem uma entrada para a raiz
            // ("./"); ela não tem destino próprio e deve ser ignorada.
            let Some(rel) = safe_rel(&rel_str) else {
                if rel_str.chars().all(|c| matches!(c, '.' | '/')) {
                    continue;
                }
                return Err(format!("caminho inválido dentro do pacote: '{rel_str}'"));
            };
            let out = dest.join(&rel);
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        let rel = safe_rel(&rel_str)
            .ok_or_else(|| format!("caminho inválido dentro do pacote: '{rel_str}'"))?;
        let out = dest.join(&rel);
        if !etype.is_file() {
            // Links simbólicos, hardlinks e dispositivos são ignorados de propósito.
            continue;
        }
        files += 1;
        if files > MAX_FILES_IN_PACKAGE {
            return Err("pacote com arquivos demais".into());
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        entry.unpack(&out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn extract_zip(archive: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(BufReader::new(file)).map_err(|e| format!("pacote zip inválido: {e}"))?;
    let mut files = 0usize;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let raw = entry.name().replace('\\', "/");
        if entry.is_dir() {
            let Some(rel) = safe_rel(&raw) else {
                if raw.chars().all(|c| matches!(c, '.' | '/')) {
                    continue;
                }
                return Err(format!("caminho inválido dentro do pacote: '{raw}'"));
            };
            fs::create_dir_all(dest.join(rel)).map_err(|e| e.to_string())?;
            continue;
        }
        let rel = safe_rel(&raw).ok_or_else(|| format!("caminho inválido dentro do pacote: '{raw}'"))?;
        files += 1;
        if files > MAX_FILES_IN_PACKAGE {
            return Err("pacote com arquivos demais".into());
        }
        let out = dest.join(&rel);
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut writer = File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut writer).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&out, fs::Permissions::from_mode(mode));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn ensure_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        let mode = perms.mode();
        // dono: rwx; grupo/outros: rx (mantém bits já existentes de leitura)
        perms.set_mode((mode & 0o777) | 0o755);
        let _ = fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn ensure_executable(_path: &Path) {}

/// Remove versões antigas e pastas temporárias, mantendo apenas `keep_dir`.
pub fn prune_old_versions(paths: &Paths, keep_dir: &str) {
    let Ok(rd) = fs::read_dir(paths.versions_dir()) else {
        return;
    };
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == keep_dir {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        } else {
            let _ = fs::remove_file(&path);
        }
    }
}

/// Lê o manifesto (asset manifest.json) de uma release. `Ok(None)` se a release
/// não tiver o asset.
pub fn fetch_manifest(gh: &GitHub, release: &NormalizedRelease) -> Result<Option<Manifest>, String> {
    let Some(asset) = &release.manifest_asset else {
        return Ok(None);
    };
    if asset.url.is_empty() {
        return Err("o manifesto está sem link de download".into());
    }
    let text = gh.fetch_text(&asset.url).map_err(|e| e.message)?;
    let manifest: Manifest =
        serde_json::from_str(&text).map_err(|e| format!("manifesto inválido: {e}"))?;
    let pkey = format!("{}_{}", crate::lua_engine::current_os(), crate::lua_engine::current_arch());
    Ok(Some(manifest.for_platform(&pkey)))
}

// ─────────────────────────────────────────────────────────────────────────────
// Auto-atualização do launcher
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct LauncherUpdate {
    pub version: String,
    pub asset: AssetInfo,
    pub sha256: String,
}

/// Há uma versão nova do launcher neste release (e o pacote para esta plataforma)?
pub fn launcher_update_info(
    manifest: Option<&Manifest>,
    release: &NormalizedRelease,
    current_version: &str,
    compare: impl Fn(&str, &str) -> i32,
) -> Option<LauncherUpdate> {
    let info = manifest?.launcher.as_ref()?;
    let version = info.version.trim().to_string();
    let sha = info.sha256.trim().to_lowercase();
    if version.is_empty() || sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    if compare(&version, current_version) <= 0 {
        return None;
    }
    let asset = release.launcher_asset.clone()?;
    if asset.url.is_empty() {
        return None;
    }
    Some(LauncherUpdate {
        version,
        asset,
        sha256: sha,
    })
}

/// Baixa e confere o novo binário do launcher; devolve o caminho do arquivo pronto.
pub fn download_launcher_update(
    paths: &Paths,
    gh: &GitHub,
    upd: &LauncherUpdate,
    cb: &mut dyn FnMut(UpdateEvent),
) -> Result<PathBuf, String> {
    let version = upd.version.trim();
    if !valid_version_dir(version) {
        return Err(format!("versão de launcher inválida: '{version}'"));
    }
    fs::create_dir_all(paths.updates_dir()).map_err(|e| format!("não foi possível criar a pasta de atualizações: {e}"))?;
    let part = paths.updates_dir().join(format!("mortalha-launcher-{version}.part"));
    let dest = paths.updates_dir().join(format!("mortalha-launcher-{version}.new"));
    let _ = fs::remove_file(&part);
    let _ = fs::remove_file(&dest);

    cb(UpdateEvent::Phase(UpdatePhase::Starting));
    let mut last_emit = 0u64;
    let name = upd.asset.name.clone();
    gh.download_to_file(&upd.asset.url, &part, &mut |done, total| {
        let total = if total == 0 { upd.asset.size } else { total };
        emit_download(cb, &name, done, total, &mut last_emit, false);
    })
    .map_err(|e| format!("falha no download do launcher: {e}"))?;

    cb(UpdateEvent::Phase(UpdatePhase::Verifying));
    let actual = sha256_file(&part)?;
    if actual != upd.sha256 {
        let _ = fs::remove_file(&part);
        return Err("o launcher baixado não confere com o hash do manifesto".into());
    }
    fs::rename(&part, &dest).map_err(|e| format!("não foi possível preparar o launcher: {e}"))?;
    ensure_executable(&dest);
    Ok(dest)
}

/// Substitui o executável em uso pelo novo binário e abre a nova versão.
/// Em caso de sucesso, o processo atual deve encerrar em seguida.
pub fn apply_launcher_update(new_bin: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        use std::process::{Command, Stdio};

        let exe = std::env::current_exe().map_err(|e| format!("não foi possível localizar o launcher atual: {e}"))?;
        let dir = exe
            .parent()
            .ok_or_else(|| "não foi possível descobrir a pasta do launcher".to_string())?;
        let file_name = exe
            .file_name()
            .ok_or_else(|| "nome do executável inválido".to_string())?
            .to_string_lossy()
            .to_string();
        let staged = dir.join(format!(".{file_name}.new"));
        let old = dir.join(format!(".{file_name}.old"));

        // 1) Copia o novo binário para a mesma pasta do atual (precisa de permissão de escrita)
        fs::copy(new_bin, &staged).map_err(|e| {
            format!(
                "sem permissão para atualizar o launcher em {}: {e}",
                dir.display()
            )
        })?;
        fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("não foi possível marcar o novo launcher como executável: {e}"))?;
        let _ = fs::remove_file(&old);

        // 2) Troca os arquivos (renomear o executável em uso é permitido no Linux)
        fs::rename(&exe, &old).map_err(|e| {
            let _ = fs::remove_file(&staged);
            format!("não foi possível substituir o launcher em uso: {e}")
        })?;
        if let Err(e) = fs::rename(&staged, &exe) {
            let _ = fs::rename(&old, &exe);
            let _ = fs::remove_file(&staged);
            return Err(format!("não foi possível ativar o novo launcher: {e}"));
        }

        // 3) Abre a nova versão
        match Command::new(&exe)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => Ok(()),
            Err(e) => Err(format!(
                "launcher atualizado, mas não foi possível reabri-lo automaticamente: {e}"
            )),
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        // Mesma troca do Linux; no Windows renomear o .exe em uso é permitido
        // (apagar não), então o antigo fica como ".old" e some na próxima vez.
        let exe = std::env::current_exe().map_err(|e| format!("não foi possível localizar o launcher atual: {e}"))?;
        let dir = exe
            .parent()
            .ok_or_else(|| "não foi possível descobrir a pasta do launcher".to_string())?;
        let file_name = exe
            .file_name()
            .ok_or_else(|| "nome do executável inválido".to_string())?
            .to_string_lossy()
            .to_string();
        let staged = dir.join(format!(".{file_name}.new"));
        let old = dir.join(format!(".{file_name}.old"));

        fs::copy(new_bin, &staged).map_err(|e| {
            format!(
                "sem permissão para atualizar o launcher em {}: {e}",
                dir.display()
            )
        })?;
        let _ = fs::remove_file(&old);
        if let Err(e) = fs::rename(&exe, &old) {
            let _ = fs::remove_file(&staged);
            return Err(format!("não foi possível substituir o launcher em uso: {e}"));
        }
        if let Err(e) = fs::rename(&staged, &exe) {
            let _ = fs::rename(&old, &exe);
            let _ = fs::remove_file(&staged);
            return Err(format!("não foi possível ativar o novo launcher: {e}"));
        }
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        match Command::new(&exe)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS)
            .spawn()
        {
            Ok(_) => Ok(()),
            Err(e) => Err(format!(
                "launcher atualizado, mas não foi possível reabri-lo automaticamente: {e}"
            )),
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = new_bin;
        Err("atualização automática do launcher não é suportada nesta plataforma".into())
    }
}

/// Remove sobras de uma auto-atualização anterior (`.old`, `.new`).
pub fn cleanup_old_launcher() {
    if let Ok(exe) = std::env::current_exe() {
        if let (Some(dir), Some(name)) = (exe.parent(), exe.file_name()) {
            let name = name.to_string_lossy();
            let _ = fs::remove_file(dir.join(format!(".{name}.old")));
            let _ = fs::remove_file(dir.join(format!(".{name}.new")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_rel_bloqueia_travessia() {
        assert_eq!(safe_rel("lua/main.lua"), Some(PathBuf::from("lua/main.lua")));
        assert_eq!(safe_rel("./mortalha"), Some(PathBuf::from("mortalha")));
        assert_eq!(safe_rel("a\\b.txt"), Some(PathBuf::from("a/b.txt")));
        assert_eq!(safe_rel("../fora"), None);
        assert_eq!(safe_rel("/etc/passwd"), None);
        assert_eq!(safe_rel("a/../../b"), None);
        assert_eq!(safe_rel("C:/windows"), None);
        assert_eq!(safe_rel(""), None);
        assert_eq!(safe_rel("."), None);
    }

    #[test]
    fn versao_dir_valida() {
        assert!(valid_version_dir("0.2.0"));
        assert!(valid_version_dir("1.0.0-beta.1"));
        assert!(!valid_version_dir(""));
        assert!(!valid_version_dir(".."));
        assert!(!valid_version_dir("a/b"));
        assert!(!valid_version_dir("a b"));
    }

    #[test]
    fn nome_base() {
        assert_eq!(base_name("mortalha-linux-x64.tar.gz"), Some("mortalha-linux-x64.tar.gz".into()));
        assert_eq!(base_name("../../etc/passwd"), Some("passwd".into()));
        assert_eq!(base_name("pasta/"), None);
        assert_eq!(base_name(""), None);
    }

    #[test]
    fn launcher_update_info_valida() {
        let mut m = Manifest::default();
        m.launcher = Some(crate::model::LauncherInfo {
            version: "0.2.0".into(),
            asset: "mortalha-launcher-linux-x64".into(),
            sha256: "a".repeat(64),
        });
        let mut rel = NormalizedRelease {
            version: "0.2.0".into(),
            ..Default::default()
        };
        rel.launcher_asset = Some(AssetInfo {
            name: "mortalha-launcher-linux-x64".into(),
            url: "https://exemplo/launcher".into(),
            size: 10,
            size_label: "10 B".into(),
            digest: None,
        });
        let cmp = |a: &str, b: &str| -> i32 {
            if a == b { 0 } else { 1 }
        };
        assert!(launcher_update_info(Some(&m), &rel, "0.1.0", cmp).is_some());
        assert!(launcher_update_info(Some(&m), &rel, "0.2.0", cmp).is_none());
        assert!(launcher_update_info(None, &rel, "0.1.0", cmp).is_none());
        let mut rel_sem = rel.clone();
        rel_sem.launcher_asset = None;
        assert!(launcher_update_info(Some(&m), &rel_sem, "0.1.0", cmp).is_none());
        m.launcher.as_mut().unwrap().sha256 = "xyz".into();
        assert!(launcher_update_info(Some(&m), &rel, "0.1.0", cmp).is_none());
    }

    #[test]
    fn manifesto_por_plataforma() {
        let json = r#"{
            "version": "0.3.0", "tag": "v0.3.0",
            "executable": "mortalha", "args": [], "files": {"mortalha": "aa"},
            "launcher": {"version": "0.2.0", "asset": "mortalha-launcher-linux-x64", "sha256": "bb"},
            "platforms": {
                "linux_x64": {"executable": "mortalha", "args": [], "files": {"mortalha": "aa"}, "launcher": {"version": "0.2.0", "asset": "mortalha-launcher-linux-x64", "sha256": "bb"}},
                "windows_x64": {"executable": "mortalha.exe", "args": ["--x"], "files": {"mortalha.exe": "cc", "LEIA-ME.txt": "dd"}, "launcher": {"version": "0.2.0", "asset": "mortalha-launcher-windows-x64.exe", "sha256": "ee"}}
            }
        }"#;
        let m: Manifest = serde_json::from_str(json).unwrap();
        let lin = m.for_platform("linux_x64");
        assert_eq!(lin.executable, "mortalha");
        assert!(lin.files.contains_key("mortalha"));
        let win = m.for_platform("windows_x64");
        assert_eq!(win.executable, "mortalha.exe");
        assert!(win.files.contains_key("mortalha.exe"));
        assert_eq!(win.args, vec!["--x".to_string()]);
        assert_eq!(win.launcher.as_ref().unwrap().asset, "mortalha-launcher-windows-x64.exe");
        // plataforma sem entrada própria usa o manifesto padrão (compatível com releases antigas)
        let old: Manifest = serde_json::from_str(r#"{"version":"0.1.0","executable":"mortalha","files":{"mortalha":"aa"}}"#).unwrap();
        assert_eq!(old.for_platform("windows_x64").executable, "mortalha");
        assert!(old.for_platform("windows_x64").launcher.is_none());
    }

    #[test]
    fn extract_zip_extrai_e_recusa_travessia() {
        use std::io::Write as _;
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("pkg.zip");
        {
            let f = File::create(&archive).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            z.start_file("mortalha.exe", opt).unwrap();
            z.write_all(b"binario").unwrap();
            z.start_file("licencas/fonte.txt", opt).unwrap();
            z.write_all(b"lic").unwrap();
            z.finish().unwrap();
        }
        let out = dir.path().join("out");
        extract_zip(&archive, &out).expect("zip simples deve extrair");
        assert_eq!(fs::read(out.join("mortalha.exe")).unwrap(), b"binario");
        assert_eq!(fs::read(out.join("licencas").join("fonte.txt")).unwrap(), b"lic");

        // zip malicioso: entrada com travessia de diretório é recusada
        let evil = dir.path().join("evil.zip");
        {
            let f = File::create(&evil).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opt = zip::write::SimpleFileOptions::default();
            z.start_file("../fora.txt", opt).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
        }
        assert!(extract_zip(&evil, &dir.path().join("out2")).is_err());
    }

    #[test]
    fn verify_files_detecta_hash_errado() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), b"abc").unwrap();
        let mut files = std::collections::BTreeMap::new();
        files.insert("a.txt".into(), crate::util::sha256_bytes(b"abc"));
        let mut m = Manifest { files, ..Default::default() };
        assert!(verify_files(dir.path(), &m).is_ok());
        m.files.insert("a.txt".into(), "0".repeat(64));
        assert!(verify_files(dir.path(), &m).is_err());
        m.files.remove("a.txt");
        m.files.insert("b.txt".into(), "0".repeat(64));
        assert!(verify_files(dir.path(), &m).is_err());
    }

    #[test]
    fn extract_aceita_entrada_raiz_e_recusa_travessia() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        fs::create_dir_all(src.join("licencas")).unwrap();
        fs::write(src.join("mortalha"), b"binario").unwrap();
        fs::write(src.join("licencas").join("fonte.txt"), b"lic").unwrap();
        let archive = dir.path().join("pacote.tar.gz");
        {
            let f = File::create(&archive).unwrap();
            let enc = flate2::write::GzEncoder::new(f, flate2::Compression::default());
            let mut b = tar::Builder::new(enc);
            // como `tar -cf - .` faz: uma entrada de diretório para a raiz "./"
            b.append_dir(".", &src).unwrap();
            b.append_dir_all("licencas", src.join("licencas")).unwrap();
            b.append_path_with_name(src.join("mortalha"), "mortalha").unwrap();
            b.into_inner().unwrap().finish().unwrap();
        }
        let out = dir.path().join("out");
        extract_tar_gz(&archive, &out).expect("pacote com ./ deve extrair");
        assert_eq!(fs::read(out.join("mortalha")).unwrap(), b"binario");
        assert_eq!(fs::read(out.join("licencas").join("fonte.txt")).unwrap(), b"lic");

        // pacote malicioso: arquivo com travessia de diretório é recusado
        let evil = dir.path().join("evil.tar.gz");
        {
            let f = File::create(&evil).unwrap();
            let enc = flate2::write::GzEncoder::new(f, flate2::Compression::default());
            let mut b = tar::Builder::new(enc);
            let mut h = tar::Header::new_gnu();
            h.set_size(7);
            h.set_mode(0o644);
            h.set_entry_type(tar::EntryType::Regular);
            {
                let gnu = h.as_gnu_mut().unwrap();
                let name = b"../fora";
                gnu.name[..name.len()].copy_from_slice(name);
            }
            h.set_cksum();
            b.append(&h, &b"binario"[..]).unwrap();
            b.into_inner().unwrap().finish().unwrap();
        }
        let out2 = dir.path().join("out2");
        assert!(extract_tar_gz(&evil, &out2).is_err());
    }
}
