//! Utilitários pequenos: tempo, hash, abrir pastas.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// "HH:MM:SS" em UTC (suficiente para logs).
pub fn utc_hms(ts: u64) -> String {
    let s = ts % 86_400;
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

/// "HH:MM" em UTC.
pub fn utc_hm(ts: u64) -> String {
    let s = ts % 86_400;
    format!("{:02}:{:02}", s / 3600, (s % 3600) / 60)
}

/// Data/hora UTC legível: "2026-12-29 15:04 UTC".
pub fn format_utc(ts: u64) -> String {
    let days = (ts / 86_400) as i64;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {} UTC", utc_hm(ts))
}

/// Algoritmo de Howard Hinnant: dias desde 1970-01-01 → (ano, mês, dia).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Mesmo formato do `format_bytes` do Lua: 1536 → "1,5 KB" (pt-BR) / "1.5 KB" (en).
pub fn bytes_label(n: u64, lang: &str) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = n as f64;
    let mut idx = 0usize;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        return format!("{} {}", value.round() as u64, UNITS[idx]);
    }
    let mut text = if value >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    if lang != "en" {
        text = text.replace('.', ",");
    }
    format!("{text} {}", UNITS[idx])
}

#[cfg(test)]
pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex(&h.finalize())
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("não foi possível abrir {}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("falha ao ler {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Abre uma pasta no gerenciador de arquivos do sistema.
pub fn open_folder(path: &Path) -> Result<(), String> {
    if !path.exists() {
        std::fs::create_dir_all(path).map_err(|e| e.to_string())?;
    }
    let result = if cfg!(target_os = "windows") {
        std::process::Command::new("explorer").arg(path).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(path).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(path).spawn()
    };
    match result {
        Ok(_) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempo_utc() {
        assert_eq!(utc_hms(0), "00:00:00");
        assert_eq!(utc_hms(3661), "01:01:01");
        assert_eq!(utc_hm(23 * 3600 + 59 * 60), "23:59");
    }

    #[test]
    fn data_utc() {
        assert_eq!(format_utc(0), "1970-01-01 00:00 UTC");
        // 2026-12-29 15:04:05 UTC = 1798556645
        let ts = 1798556645u64;
        assert_eq!(format_utc(ts), "2026-12-29 15:04 UTC");
        // ano bissexto
        assert_eq!(format_utc(1709078400), "2024-02-28 00:00 UTC");
        assert_eq!(format_utc(1709164800), "2024-02-29 00:00 UTC");
        assert_eq!(format_utc(1709251200), "2024-03-01 00:00 UTC");
    }

    #[test]
    fn tamanhos_legiveis() {
        assert_eq!(bytes_label(512, "pt-BR"), "512 B");
        assert_eq!(bytes_label(1536, "pt-BR"), "1,5 KB");
        assert_eq!(bytes_label(1536, "en"), "1.5 KB");
        assert_eq!(bytes_label(1572864, "pt-BR"), "1,5 MB");
        assert_eq!(bytes_label(1572864, "en"), "1.5 MB");
        assert_eq!(bytes_label(120 * 1024 * 1024, "en"), "120 MB");
        assert_eq!(bytes_label(0, "en"), "0 B");
    }

    #[test]
    fn sha256_conhecido() {
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.txt");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(sha256_file(&p).unwrap(), sha256_bytes(b"abc"));
    }
}
