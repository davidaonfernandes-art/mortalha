//! Skins do jogador.
//!
//! O jogo traz duas skins embutidas — o esqueleto encapuzado (12 quadros
//! animados) e a "Fanta Sombria" (imagem única animada por código) — e aceita
//! skins novas importadas pela tela de Skins a partir de:
//!
//! - um `.zip` de export de personagem (ex.: PixelLab) com `.../east.png`
//!   (também aceita `sprite.png` ou outra rotação como reserva);
//! - um `.png` único com fundo transparente e o personagem virado para a direita;
//! - uma pasta com os arquivos acima.
//!
//! Cada skin importada fica em `<pasta de save>/skins/<id>/` com `skin.json`
//! e `sprite.png`; a skin ativa é guardada em `skins/active.txt`.

use crate::sprites::Sprite;
use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

pub const DEFAULT_SKIN: &str = "skeleton";
const FANTA_PNG: &[u8] = include_bytes!("../assets/skins/fanta_sombria.png");

#[derive(Clone)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub builtin: bool,
    /// `None` = esqueleto animado (usa os 12 quadros `player:*` do atlas).
    pub sprite: Option<Sprite>,
}

impl Skin {
    /// Nome do sprite no atlas (para prévia e para desenhar no jogo).
    pub fn atlas_key(&self) -> String {
        if self.sprite.is_some() {
            format!("skin:{}", self.id)
        } else {
            crate::sprites::PLAYER_KEYS[0].to_string()
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SkinMeta {
    name: String,
    #[serde(default)]
    source: String,
}

/// Pasta onde ficam as skins (dentro da pasta de save, acompanha os mundos).
pub fn skins_dir() -> PathBuf {
    crate::save::save_dir().join("skins")
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()).map(PathBuf::from))
}

/// Expande `~`, `~/...` e tira aspas/espaços em volta do caminho digitado.
pub fn expand_path(input: &str) -> PathBuf {
    let mut s = input.trim();
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s = &s[1..s.len() - 1];
    }
    let s = s.trim();
    if let Some(rest) = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\")) {
        if let Some(home) = home_dir() {
            return home.join(rest);
        }
    }
    if s == "~" {
        if let Some(home) = home_dir() {
            return home;
        }
    }
    PathBuf::from(s)
}

pub struct Skins {
    pub dir: PathBuf,
    pub list: Vec<Skin>,
    pub active: String,
}

impl Skins {
    /// Carrega as skins embutidas e as importadas de `dir`.
    pub fn load(dir: PathBuf) -> Self {
        let mut list = vec![builtin_skeleton(), builtin_fanta()];
        let mut imported: Vec<Skin> = Vec::new();
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_dir() {
                    continue;
                }
                let id = match p.file_name() {
                    Some(n) => n.to_string_lossy().to_string(),
                    None => continue,
                };
                if id.is_empty() || list.iter().any(|s| s.id == id) {
                    continue;
                }
                let (meta, png) = match (fs::read(p.join("skin.json")), fs::read(p.join("sprite.png"))) {
                    (Ok(m), Ok(p)) => (m, p),
                    _ => continue,
                };
                let meta: SkinMeta = match serde_json::from_slice(&meta) {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                let sprite = match decode_sprite(&png) {
                    Ok(s) => s,
                    Err(_) => continue,
                };
                let name = if meta.name.trim().is_empty() {
                    id.clone()
                } else {
                    meta.name.trim().to_string()
                };
                let source = meta.source.trim();
                let desc = if source.is_empty() {
                    "Skin importada.".to_string()
                } else {
                    format!("Importada de {source}.")
                };
                imported.push(Skin {
                    id,
                    name,
                    desc,
                    builtin: false,
                    sprite: Some(sprite),
                });
            }
        }
        imported.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        list.extend(imported);

        let saved = fs::read_to_string(dir.join("active.txt")).unwrap_or_default();
        let saved = saved.trim().to_string();
        let active = if list.iter().any(|s| s.id == saved) {
            saved
        } else {
            DEFAULT_SKIN.to_string()
        };
        Self { dir, list, active }
    }

    /// Sprites das skins estáticas para entrar no atlas.
    pub fn atlas_sprites(&self) -> Vec<(String, Sprite)> {
        self.list
            .iter()
            .filter_map(|s| s.sprite.as_ref().map(|sp| (s.atlas_key(), sp.clone())))
            .collect()
    }

    pub fn active_skin(&self) -> &Skin {
        self.list
            .iter()
            .find(|s| s.id == self.active)
            .unwrap_or(&self.list[0])
    }

    pub fn active_name(&self) -> &str {
        &self.active_skin().name
    }

    /// Marca uma skin como ativa e grava a escolha.
    pub fn set_active(&mut self, id: &str) -> Result<(), String> {
        if !self.list.iter().any(|s| s.id == id) {
            return Err(format!("skin \"{id}\" não encontrada"));
        }
        fs::create_dir_all(&self.dir).map_err(|e| format!("não consegui criar a pasta de skins: {e}"))?;
        fs::write(self.dir.join("active.txt"), format!("{id}\n"))
            .map_err(|e| format!("não consegui salvar a skin ativa: {e}"))?;
        self.active = id.to_string();
        Ok(())
    }

    /// Importa uma skin de um `.zip`, `.png` ou pasta. Se der certo, já a ativa.
    pub fn import_from_input(&mut self, path_text: &str, name_override: &str) -> Result<String, String> {
        if path_text.trim().is_empty() {
            return Err("digite o caminho do arquivo .zip ou .png".into());
        }
        let path = expand_path(path_text);
        if !path.exists() {
            return Err(format!("arquivo não encontrado: {}", path.display()));
        }

        let (png_bytes, stem, source_label): (Vec<u8>, String, String) = if path.is_dir() {
            let Some(png_path) = find_png_in_dir(&path, 4) else {
                return Err("a pasta não tem nenhum arquivo .png com a skin".into());
            };
            let bytes = fs::read(&png_path).map_err(|e| format!("não consegui ler {}: {e}", png_path.display()))?;
            let stem = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "skin".into());
            (bytes, stem.clone(), stem)
        } else {
            let bytes = fs::read(&path).map_err(|e| format!("não consegui ler {}: {e}", path.display()))?;
            let stem = path
                .file_stem()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "skin".into());
            let is_zip = bytes.starts_with(&[0x50, 0x4b, 0x03, 0x04])
                || path
                    .extension()
                    .map(|e| e.to_string_lossy().eq_ignore_ascii_case("zip"))
                    .unwrap_or(false);
            if is_zip {
                let entries = read_zip(&bytes)?;
                let Some((entry_name, png)) = pick_png(&entries) else {
                    return Err("o .zip não tem nenhum .png de personagem (ex.: Idle/rotations/east.png)".into());
                };
                (png.clone(), stem.clone(), entry_name.clone())
            } else {
                (bytes, stem.clone(), stem.clone())
            }
        };

        let sprite = decode_sprite(&png_bytes).map_err(|e| format!("não consegui usar a imagem: {e}"))?;

        let name = if name_override.trim().is_empty() {
            clean_name(&stem)
        } else {
            name_override.trim().to_string()
        };

        // id único: slug do nome, com sufixo se já existir
        let base = slugify(&name);
        let mut id = base.clone();
        let mut n = 2;
        while self.list.iter().any(|s| s.id == id) || self.dir.join(&id).exists() {
            id = format!("{base}_{n}");
            n += 1;
        }

        let dir = self.dir.join(&id);
        fs::create_dir_all(&dir).map_err(|e| format!("não consegui criar a pasta da skin: {e}"))?;
        let png = encode_png(&sprite)?;
        fs::write(dir.join("sprite.png"), &png).map_err(|e| format!("não consegui salvar o sprite: {e}"))?;
        let meta = SkinMeta {
            name: name.clone(),
            source: source_label.clone(),
        };
        let meta_json = serde_json::to_vec_pretty(&meta).map_err(|e| e.to_string())?;
        fs::write(dir.join("skin.json"), meta_json).map_err(|e| format!("não consegui salvar os dados da skin: {e}"))?;

        let desc = format!("Importada de {source_label}.");
        let skin = Skin {
            id: id.clone(),
            name: name.clone(),
            desc,
            builtin: false,
            sprite: Some(sprite),
        };
        // mantém embutidas primeiro e importadas ordenadas por nome
        let builtins = self.list.iter().filter(|s| s.builtin).cloned().collect::<Vec<_>>();
        let mut imported = self.list.iter().filter(|s| !s.builtin).cloned().collect::<Vec<_>>();
        imported.push(skin);
        imported.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        self.list = builtins;
        self.list.extend(imported);

        self.set_active(&id)?;
        Ok(format!("Skin \"{name}\" adicionada e ativada!"))
    }

    /// Remove uma skin importada. Skins embutidas não podem ser removidas.
    pub fn remove(&mut self, id: &str) -> Result<String, String> {
        let Some(pos) = self.list.iter().position(|s| s.id == id) else {
            return Err("skin não encontrada".into());
        };
        if self.list[pos].builtin {
            return Err("skins embutidas não podem ser removidas".into());
        }
        let name = self.list[pos].name.clone();
        let dir = self.dir.join(id);
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| format!("não consegui apagar a skin: {e}"))?;
        }
        self.list.remove(pos);
        if self.active == id {
            self.set_active(DEFAULT_SKIN)?;
        }
        Ok(format!("Skin \"{name}\" removida."))
    }

    /// Abre a pasta de skins no gerenciador de arquivos do sistema.
    pub fn open_folder(&self) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("não consegui criar a pasta de skins: {e}"))?;
        #[cfg(target_os = "windows")]
        let spawned = std::process::Command::new("explorer").arg(&self.dir).spawn();
        #[cfg(target_os = "macos")]
        let spawned = std::process::Command::new("open").arg(&self.dir).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let spawned = std::process::Command::new("xdg-open").arg(&self.dir).spawn();
        spawned
            .map(|_| ())
            .map_err(|e| format!("não consegui abrir a pasta ({}): {e}", self.dir.display()))
    }
}

fn builtin_skeleton() -> Skin {
    Skin {
        id: DEFAULT_SKIN.into(),
        name: "Esqueleto Encapuzado".into(),
        desc: "A skin padrão do Mortalha: capuz roxo, olhos vermelhos e 12 quadros animados.".into(),
        builtin: true,
        sprite: None,
    }
}

fn builtin_fanta() -> Skin {
    let sprite = decode_sprite(FANTA_PNG).expect("sprite embutido da Fanta Sombria");
    Skin {
        id: "fanta_sombria".into(),
        name: "Fanta Sombria".into(),
        desc: "Guerreiro encapuzado de mantos roxos e ornamentos dourados, do pacote A_distinctive_dark_fanta.".into(),
        builtin: true,
        sprite: Some(sprite),
    }
}

// Imagem -------------------------------------------------------------------------

/// Decodifica um PNG e recorta o personagem (caixa dos pixels opacos). Imagens
/// muito altas são reduzidas para caber no tamanho do personagem no jogo.
pub fn decode_sprite(bytes: &[u8]) -> Result<Sprite, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("imagem inválida: {e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return Err("a imagem está vazia".into());
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0u32, 0u32);
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if rgba.get_pixel(x, y)[3] > 8 {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if !found {
        return Err("a imagem é toda transparente (precisa de fundo transparente com o personagem)".into());
    }
    let cw = max_x - min_x + 1;
    let ch = max_y - min_y + 1;
    let mut crop = image::RgbaImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            *crop.get_pixel_mut(x, y) = *rgba.get_pixel(min_x + x, min_y + y);
        }
    }
    const MAX_H: u32 = 72;
    let crop = if ch > MAX_H {
        let nw = ((cw as f32) * (MAX_H as f32 / ch as f32)).round().max(1.0) as u32;
        image::imageops::resize(&crop, nw, MAX_H, image::imageops::FilterType::Triangle)
    } else {
        crop
    };
    let (sw, sh) = crop.dimensions();
    let mut px = Vec::with_capacity((sw * sh) as usize);
    for p in crop.pixels() {
        let c = p.0;
        if c[3] <= 8 {
            px.push([0, 0, 0, 0]);
        } else {
            px.push(c);
        }
    }
    Ok(Sprite { w: sw, h: sh, px })
}

fn encode_png(sp: &Sprite) -> Result<Vec<u8>, String> {
    let raw: Vec<u8> = sp.px.iter().flat_map(|p| p.iter().copied()).collect();
    let img = image::RgbaImage::from_raw(sp.w, sp.h, raw).ok_or_else(|| "sprite inválido".to_string())?;
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Png)
        .map_err(|e| format!("falha ao salvar png: {e}"))?;
    Ok(buf)
}

// Nomes --------------------------------------------------------------------------

fn deaccent(c: char) -> Option<char> {
    Some(match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        _ => return None,
    })
}

fn slugify(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        let c = deaccent(ch).unwrap_or(ch);
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let s = out.trim_matches('_').to_string();
    if s.is_empty() {
        "skin".into()
    } else {
        s
    }
}

/// "A_distinctive_dark_fanta-Idle" → "A Distinctive Dark Fanta"
fn clean_name(stem: &str) -> String {
    let mut s = stem.trim().to_string();
    loop {
        let lower = s.to_ascii_lowercase();
        let trim = ["-idle", "_idle", " idle", "-walk", "_walk", " walk", "-export", "_export"]
            .iter()
            .find(|suf| lower.ends_with(**suf))
            .map(|suf| suf.len());
        match trim {
            Some(n) if n < s.len() => s.truncate(s.len() - n),
            _ => break,
        }
    }
    let s = s.replace(['_', '-'], " ");
    let words: Vec<String> = s
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect();
    let joined = words.join(" ");
    if joined.is_empty() {
        "Minha skin".into()
    } else {
        joined
    }
}

// Pasta --------------------------------------------------------------------------

fn find_png_in_dir(dir: &Path, max_depth: usize) -> Option<PathBuf> {
    let mut queue = vec![dir.to_path_buf()];
    let mut pngs: Vec<PathBuf> = Vec::new();
    let (mut east, mut sprite) = (None, None);
    let mut qi = 0;
    while qi < queue.len() && qi < 64 {
        let d = queue[qi].clone();
        qi += 1;
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                let depth = p.strip_prefix(dir).map(|r| r.components().count()).unwrap_or(usize::MAX);
                if depth < max_depth {
                    queue.push(p);
                }
            } else if p.extension().map(|x| x.to_string_lossy().eq_ignore_ascii_case("png")).unwrap_or(false) {
                let lname = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if lname == "east.png" && east.is_none() {
                    east = Some(p.clone());
                }
                if lname == "sprite.png" && sprite.is_none() {
                    sprite = Some(p.clone());
                }
                pngs.push(p);
            }
        }
    }
    // pasta no formato do jogo tem sprite.png; export de personagem tem east.png
    east.or(sprite).or_else(|| {
        pngs.sort();
        pngs.into_iter().next()
    })
}

// ZIP ----------------------------------------------------------------------------

fn read_zip(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if data.len() < 22 {
        return Err("arquivo .zip inválido (muito pequeno)".into());
    }
    let sig = [0x50u8, 0x4b, 0x05, 0x06];
    let start = data.len().saturating_sub(22 + 65535);
    let eocd = (start..=data.len() - 22)
        .rev()
        .find(|&i| data[i..i + 4] == sig)
        .ok_or_else(|| "arquivo .zip inválido (não achei o diretório central)".to_string())?;
    let count = u16::from_le_bytes([data[eocd + 10], data[eocd + 11]]) as usize;
    let cd_off = u32::from_le_bytes([data[eocd + 16], data[eocd + 17], data[eocd + 18], data[eocd + 19]]) as usize;
    let mut p = cd_off;
    let mut out = Vec::new();
    for _ in 0..count {
        if p + 46 > data.len() || data[p..p + 4] != [0x50, 0x4b, 0x01, 0x02] {
            return Err("arquivo .zip corrompido (diretório central)".into());
        }
        let method = u16::from_le_bytes([data[p + 10], data[p + 11]]);
        let comp_size = u32::from_le_bytes([data[p + 20], data[p + 21], data[p + 22], data[p + 23]]) as usize;
        let name_len = u16::from_le_bytes([data[p + 28], data[p + 29]]) as usize;
        let extra_len = u16::from_le_bytes([data[p + 30], data[p + 31]]) as usize;
        let comment_len = u16::from_le_bytes([data[p + 32], data[p + 33]]) as usize;
        let local_off = u32::from_le_bytes([data[p + 42], data[p + 43], data[p + 44], data[p + 45]]) as usize;
        let name_end = p + 46 + name_len;
        if name_end > data.len() {
            return Err("arquivo .zip corrompido (nome)".into());
        }
        let name = String::from_utf8_lossy(&data[p + 46..name_end]).replace('\\', "/");
        p = name_end + extra_len + comment_len;
        if name.ends_with('/') {
            continue;
        }
        if local_off + 30 > data.len() || data[local_off..local_off + 4] != [0x50, 0x4b, 0x03, 0x04] {
            return Err("arquivo .zip corrompido (cabeçalho local)".into());
        }
        let l_name = u16::from_le_bytes([data[local_off + 26], data[local_off + 27]]) as usize;
        let l_extra = u16::from_le_bytes([data[local_off + 28], data[local_off + 29]]) as usize;
        let d0 = local_off + 30 + l_name + l_extra;
        let d1 = d0.checked_add(comp_size).ok_or_else(|| "arquivo .zip inválido".to_string())?;
        if d1 > data.len() {
            return Err("arquivo .zip corrompido (dados)".into());
        }
        let comp = &data[d0..d1];
        let bytes = match method {
            0 => comp.to_vec(),
            8 => {
                let mut dec = DeflateDecoder::new(comp);
                let mut v = Vec::new();
                dec.read_to_end(&mut v)
                    .map_err(|e| format!("não consegui descompactar {name}: {e}"))?;
                v
            }
            m => return Err(format!("método de compressão {m} não suportado no .zip ({name})")),
        };
        out.push((name, bytes));
    }
    Ok(out)
}

fn pick_png(entries: &[(String, Vec<u8>)]) -> Option<&(String, Vec<u8>)> {
    let pngs: Vec<&(String, Vec<u8>)> = entries
        .iter()
        .filter(|(n, _)| n.to_ascii_lowercase().ends_with(".png"))
        .collect();
    let find = |target: &str| {
        let suffix = format!("/{target}");
        pngs.iter().copied().find(|(n, _)| {
            let l = n.to_ascii_lowercase();
            l == target || l.ends_with(&suffix)
        })
    };
    find("sprite.png")
        .or_else(|| find("east.png"))
        .or_else(|| find("south-east.png"))
        .or_else(|| find("south.png"))
        .or_else(|| find("idle.png"))
        .or_else(|| pngs.iter().copied().max_by_key(|(_, b)| b.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::DeflateEncoder;
    use flate2::Compression;
    use std::io::Write;

    fn solid_png(w: u32, h: u32, col: [u8; 4]) -> Vec<u8> {
        let mut sp = Sprite::new(w, h);
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                sp.set(x, y, col);
            }
        }
        encode_png(&sp).unwrap()
    }

    fn build_zip(files: &[(&str, Vec<u8>, bool)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data, deflate) in files {
            let (method, comp): (u16, Vec<u8>) = if *deflate {
                let mut e = DeflateEncoder::new(Vec::new(), Compression::default());
                e.write_all(data).unwrap();
                (8, e.finish().unwrap())
            } else {
                (0, data.clone())
            };
            let offset = out.len() as u32;
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&comp);

            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let cd_off = out.len() as u32;
        let cd_size = central.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn skins_embutidas_carregam() {
        let s = Skins::load(std::env::temp_dir().join("mortalha-skins-teste-inexistente"));
        assert_eq!(s.list.len(), 2);
        assert_eq!(s.active, "skeleton");
        assert!(s.list[0].sprite.is_none());
        let fanta = &s.list[1];
        assert_eq!(fanta.id, "fanta_sombria");
        let sp = fanta.sprite.as_ref().expect("sprite da Fanta");
        assert!(sp.w >= 20 && sp.h >= 40, "tamanho inesperado: {}x{}", sp.w, sp.h);
        let opaque = sp.px.iter().filter(|p| p[3] > 0).count();
        assert!(opaque > 300, "poucos pixels opacos: {opaque}");
        assert_eq!(s.atlas_sprites().len(), 1);
    }

    #[test]
    fn nome_limpo_e_slug() {
        assert_eq!(clean_name("A_distinctive_dark_fanta-Idle"), "A Distinctive Dark Fanta");
        assert_eq!(slugify("A Distinctive Dark Fanta"), "a_distinctive_dark_fanta");
        assert_eq!(slugify("Coração Verde!"), "coracao_verde");
    }

    #[test]
    fn importa_png_ativa_e_persiste() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("skins");
        let png = tmp.path().join("Meu_Heroi-Idle.png");
        fs::write(&png, solid_png(20, 44, [200, 40, 60, 255])).unwrap();

        let mut s = Skins::load(dir.clone());
        let msg = s.import_from_input(png.to_str().unwrap(), "").unwrap();
        assert!(msg.contains("Meu Heroi"), "{msg}");
        assert_eq!(s.list.len(), 3);
        let added = s.list.iter().find(|k| !k.builtin).unwrap();
        assert_eq!(added.name, "Meu Heroi");
        assert_eq!(s.active, added.id);
        assert_eq!(added.sprite.as_ref().unwrap().w, 20);
        assert_eq!(added.sprite.as_ref().unwrap().h, 44);
        assert!(dir.join(&added.id).join("sprite.png").is_file());
        assert!(dir.join(&added.id).join("skin.json").is_file());

        // recarrega e a skin importada continua ativa
        let again = Skins::load(dir.clone());
        assert_eq!(again.active, added.id);
        assert_eq!(again.list.len(), 3);
        assert_eq!(again.active_name(), "Meu Heroi");

        // remover volta para o esqueleto
        let mut again = again;
        again.remove(&added.id).unwrap();
        assert_eq!(again.list.len(), 2);
        assert_eq!(again.active, DEFAULT_SKIN);
        assert!(!dir.join(&added.id).exists());
        // embutida não pode ser removida
        assert!(again.remove("fanta_sombria").is_err());
    }

    #[test]
    fn importa_zip_estilo_pixellab_prefere_east() {
        let tmp = tempfile::tempdir().unwrap();
        let zip_path = tmp.path().join("A_distinctive_dark_fanta-Idle.zip");
        let east = solid_png(18, 46, [120, 40, 180, 255]);
        let west = solid_png(40, 40, [10, 200, 10, 255]);
        let meta = br#"{"states":[{"character":{"name":"Idle"}}]}"#.to_vec();
        let zip = build_zip(&[
            ("metadata.json", meta, true),
            ("Idle/rotations/east.png", east, true),
            ("Idle/rotations/west.png", west, false),
        ]);
        fs::write(&zip_path, zip).unwrap();

        let mut s = Skins::load(tmp.path().join("skins"));
        let msg = s.import_from_input(zip_path.to_str().unwrap(), "").unwrap();
        assert!(msg.contains("A Distinctive Dark Fanta"), "{msg}");
        let added = s.list.iter().find(|k| !k.builtin).unwrap();
        let sp = added.sprite.as_ref().unwrap();
        // usou east.png (18x46), não west.png (40x40)
        assert_eq!((sp.w, sp.h), (18, 46));
        assert_eq!(s.active, added.id);

        // nome personalizado
        let zip2 = tmp.path().join("outra.zip");
        fs::write(&zip2, build_zip(&[("Idle/rotations/east.png", solid_png(10, 30, [1, 2, 3, 255]), false)])).unwrap();
        s.import_from_input(zip2.to_str().unwrap(), "Minha Skin Nova").unwrap();
        assert!(s.list.iter().any(|k| k.name == "Minha Skin Nova"));
        assert_eq!(s.active_skin().name, "Minha Skin Nova");
    }

    #[test]
    fn importa_pasta_com_rotations_e_erros() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("boneco");
        fs::create_dir_all(folder.join("Idle/rotations")).unwrap();
        fs::write(folder.join("Idle/rotations/east.png"), solid_png(16, 40, [9, 9, 9, 255])).unwrap();
        fs::write(folder.join("Idle/rotations/west.png"), solid_png(30, 30, [9, 9, 9, 255])).unwrap();

        let mut s = Skins::load(tmp.path().join("skins"));
        s.import_from_input(folder.to_str().unwrap(), "Do Zero").unwrap();
        let sp = s.active_skin().sprite.as_ref().unwrap();
        assert_eq!((sp.w, sp.h), (16, 40));

        // imagem toda transparente é recusada
        let empty = tmp.path().join("vazia.png");
        fs::write(&empty, solid_png(8, 8, [0, 0, 0, 0])).unwrap();
        assert!(s.import_from_input(empty.to_str().unwrap(), "").is_err());
        // arquivo inexistente e texto vazio
        assert!(s.import_from_input("/nao/existe/skin.zip", "").is_err());
        assert!(s.import_from_input("   ", "").is_err());
    }

    #[test]
    fn expande_til_no_caminho() {
        if let Some(home) = home_dir() {
            assert_eq!(expand_path("~/Downloads/x.zip"), home.join("Downloads").join("x.zip"));
            assert_eq!(expand_path("  \"~/a b.png\" "), home.join("a b.png"));
        }
        assert_eq!(expand_path("/tmp/skin.png"), PathBuf::from("/tmp/skin.png"));
    }
}
