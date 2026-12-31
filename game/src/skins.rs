//! Skins do jogador.
//!
//! O jogo traz duas skins embutidas — o esqueleto encapuzado (12 quadros
//! animados) e a "Fanta Sombria" (imagem única animada por código, com 8
//! quadros próprios de corrida para a direita e para a esquerda) — e aceita
//! skins novas importadas pela tela de Skins a partir de:
//!
//! - um `.zip` de export de personagem (ex.: PixelLab) com `.../east.png`
//!   (também aceita `sprite.png` ou outra rotação como reserva);
//! - um `.png` único com fundo transparente e o personagem virado para a direita;
//! - uma pasta com os arquivos acima.
//!
//! Cada skin importada fica em `<pasta de save>/skins/<id>/` com `skin.json`
//! e `sprite.png`; a skin ativa é guardada em `skins/active.txt`. A animação de
//! corrida (opcional) é um `.gif` aplicado à skin ativa e guardado em
//! `skins/run/<id>/run_0.png`, `run_1.png`...

use crate::sprites::Sprite;
use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

pub const DEFAULT_SKIN: &str = "skeleton";
const FANTA_PNG: &[u8] = include_bytes!("../assets/skins/fanta_sombria.png");
const FANTA_RUN: [&[u8]; 8] = [
    include_bytes!("../assets/skins/fanta_run_0.png"),
    include_bytes!("../assets/skins/fanta_run_1.png"),
    include_bytes!("../assets/skins/fanta_run_2.png"),
    include_bytes!("../assets/skins/fanta_run_3.png"),
    include_bytes!("../assets/skins/fanta_run_4.png"),
    include_bytes!("../assets/skins/fanta_run_5.png"),
    include_bytes!("../assets/skins/fanta_run_6.png"),
    include_bytes!("../assets/skins/fanta_run_7.png"),
];

#[derive(Clone)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub builtin: bool,
    /// `None` = esqueleto animado (usa os 12 quadros `player:*` do atlas).
    pub sprite: Option<Sprite>,
    /// Quadros próprios de corrida (virados para a direita; o jogo espelha
    /// para a esquerda). Vazio = corrida procedural sobre a imagem parada.
    pub run: Vec<Sprite>,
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

    /// Chave do quadro `i` da corrida no atlas.
    pub fn run_key(&self, i: usize) -> String {
        format!("skin:{}:run{}", self.id, i)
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
                    run: Vec::new(),
                });
            }
        }
        imported.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        list.extend(imported);

        // corrida própria (embutida ou aplicada depois com um .gif)
        for sk in &mut list {
            let frames = load_run_frames(&dir.join("run").join(&sk.id));
            if !frames.is_empty() {
                sk.run = frames;
            }
        }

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
        let mut out = Vec::new();
        for s in &self.list {
            if let Some(sp) = &s.sprite {
                out.push((s.atlas_key(), sp.clone()));
            }
            for (i, fr) in s.run.iter().enumerate() {
                out.push((s.run_key(i), fr.clone()));
            }
        }
        out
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
            run: Vec::new(),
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

    /// Aplica um `.gif` de corrida à skin indicada (normalmente a skin em uso).
    /// Se o nome do arquivo tiver "west", os quadros são espelhados na hora;
    /// o jogo desenha a corrida para a direita e espelha para a esquerda.
    pub fn apply_run_gif(&mut self, skin_id: &str, path_text: &str) -> Result<String, String> {
        if path_text.trim().is_empty() {
            return Err("digite o caminho do arquivo .gif de corrida".into());
        }
        let path = expand_path(path_text);
        if !path.is_file() {
            return Err(format!("arquivo .gif não encontrado: {}", path.display()));
        }
        let Some(skin) = self.list.iter().find(|s| s.id == skin_id) else {
            return Err("skin não encontrada".into());
        };
        if skin.sprite.is_none() {
            return Err(format!(
                "\"{}\" já tem animação própria (12 quadros). Escolha outra skin, como a Fanta Sombria, para aplicar uma corrida em .gif.",
                skin.name
            ));
        }
        let skin_name = skin.name.clone();
        let bytes = fs::read(&path).map_err(|e| format!("não consegui ler {}: {e}", path.display()))?;
        let frames = decode_gif_frames(&bytes)?;
        let fname = path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let flipped = fname.contains("west") || fname.contains("_w.") || fname.contains("-w.");
        let run = normalize_run_frames(frames, flipped)?;
        let n = run.len();

        let rdir = self.dir.join("run").join(skin_id);
        if rdir.exists() {
            fs::remove_dir_all(&rdir).map_err(|e| format!("não consegui apagar a corrida antiga: {e}"))?;
        }
        fs::create_dir_all(&rdir).map_err(|e| format!("não consegui criar a pasta da corrida: {e}"))?;
        for (i, sp) in run.iter().enumerate() {
            let png = encode_png(sp)?;
            fs::write(rdir.join(format!("run_{i}.png")), png)
                .map_err(|e| format!("não consegui salvar o quadro {i} da corrida: {e}"))?;
        }
        if let Some(sk) = self.list.iter_mut().find(|s| s.id == skin_id) {
            sk.run = run;
        }
        Ok(format!(
            "Corrida de {n} quadros aplicada em \"{skin_name}\" (direita e esquerda)."
        ))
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
        let rdir = self.dir.join("run").join(id);
        if rdir.exists() {
            let _ = fs::remove_dir_all(&rdir);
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
        run: Vec::new(),
    }
}

fn builtin_fanta() -> Skin {
    let sprite = decode_sprite(FANTA_PNG).expect("sprite embutido da Fanta Sombria");
    let run = FANTA_RUN
        .iter()
        .map(|b| decode_png_raw(b).expect("quadro de corrida embutido da Fanta Sombria"))
        .collect();
    Skin {
        id: "fanta_sombria".into(),
        name: "Fanta Sombria".into(),
        desc: "Guerreiro encapuzado de mantos roxos e ornamentos dourados, do pacote A_distinctive_dark_fanta.".into(),
        builtin: true,
        sprite: Some(sprite),
        run,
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
    let crop = image::imageops::crop_imm(&rgba, min_x, min_y, cw, ch).to_image();
    const MAX_H: u32 = 72;
    let crop = if ch > MAX_H {
        let nw = ((cw as f32) * (MAX_H as f32 / ch as f32)).round().max(1.0) as u32;
        image::imageops::resize(&crop, nw, MAX_H, image::imageops::FilterType::Triangle)
    } else {
        crop
    };
    Ok(rgba_to_sprite(&crop))
}

/// Decodifica um PNG sem recortar (usado nos quadros de corrida, que já são
/// guardados com o mesmo enquadramento).
fn decode_png_raw(bytes: &[u8]) -> Result<Sprite, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("imagem inválida: {e}"))?;
    Ok(rgba_to_sprite(&img.to_rgba8()))
}

fn rgba_to_sprite(img: &image::RgbaImage) -> Sprite {
    let (w, h) = img.dimensions();
    let mut px = Vec::with_capacity((w * h) as usize);
    for p in img.pixels() {
        let c = p.0;
        if c[3] <= 8 {
            px.push([0, 0, 0, 0]);
        } else {
            px.push(c);
        }
    }
    Sprite { w, h, px }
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

/// Lê os quadros de um GIF animado (já compostos no canvas inteiro).
fn decode_gif_frames(bytes: &[u8]) -> Result<Vec<image::RgbaImage>, String> {
    use image::AnimationDecoder;
    let dec = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
        .map_err(|e| format!("gif inválido: {e}"))?;
    let frames = dec
        .into_frames()
        .collect_frames()
        .map_err(|e| format!("não consegui ler os quadros do gif: {e}"))?;
    if frames.is_empty() {
        return Err("o gif não tem quadros".into());
    }
    const MAX_FRAMES: usize = 24;
    Ok(frames.into_iter().take(MAX_FRAMES).map(|f| f.into_buffer()).collect())
}

/// Recorta todos os quadros do gif pela mesma caixa (mantendo o quique da
/// corrida) e, se preciso, espelha e reduz para caber no personagem.
fn normalize_run_frames(mut frames: Vec<image::RgbaImage>, flip: bool) -> Result<Vec<Sprite>, String> {
    if flip {
        frames = frames.iter().map(image::imageops::flip_horizontal).collect();
    }
    let (w, h) = frames[0].dimensions();
    if frames.iter().any(|f| f.dimensions() != (w, h)) {
        let mut fixed = Vec::with_capacity(frames.len());
        for f in frames {
            let mut c = image::RgbaImage::new(w, h);
            image::imageops::overlay(&mut c, &f, 0, 0);
            fixed.push(c);
        }
        frames = fixed;
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0u32, 0u32);
    let mut found = false;
    for f in &frames {
        for y in 0..h {
            for x in 0..w {
                if f.get_pixel(x, y)[3] > 8 {
                    found = true;
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
    }
    if !found {
        return Err("o gif é todo transparente (precisa de fundo transparente com o personagem)".into());
    }
    let (cw, ch) = (max_x - min_x + 1, max_y - min_y + 1);
    const MAX_H: u32 = 80;
    let (sw, sh) = if ch > MAX_H {
        let nw = ((cw as f32) * (MAX_H as f32 / ch as f32)).round().max(1.0) as u32;
        (nw, MAX_H)
    } else {
        (cw, ch)
    };
    let mut out = Vec::with_capacity(frames.len());
    for f in &frames {
        let crop = image::imageops::crop_imm(f, min_x, min_y, cw, ch).to_image();
        let img = if ch > MAX_H {
            image::imageops::resize(&crop, sw, sh, image::imageops::FilterType::Triangle)
        } else {
            crop
        };
        out.push(rgba_to_sprite(&img));
    }
    Ok(out)
}

/// Carrega `run_0.png`, `run_1.png`... de uma pasta de corrida.
fn load_run_frames(dir: &Path) -> Vec<Sprite> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<(usize, PathBuf)> = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(rest) = name.strip_prefix("run_").and_then(|r| r.strip_suffix(".png")) else {
            continue;
        };
        let Ok(n) = rest.parse::<usize>() else { continue };
        items.push((n, e.path()));
    }
    items.sort_by_key(|(n, _)| *n);
    let mut out = Vec::new();
    for (_, p) in items.into_iter().take(24) {
        let Ok(bytes) = fs::read(&p) else {
            return Vec::new();
        };
        match decode_png_raw(&bytes) {
            Ok(sp) => out.push(sp),
            Err(_) => return Vec::new(),
        }
    }
    out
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
        // 8 quadros próprios de corrida (direita; a esquerda é espelhada)
        assert_eq!(fanta.run.len(), 8);
        let (rw, rh) = (fanta.run[0].w, fanta.run[0].h);
        assert_eq!((rw, rh), (61, 58));
        for (i, fr) in fanta.run.iter().enumerate() {
            assert_eq!((fr.w, fr.h), (rw, rh), "quadro {i} com tamanho diferente");
            let op = fr.px.iter().filter(|p| p[3] > 0).count();
            assert!(op > 200, "quadro {i} de corrida com poucos pixels: {op}");
        }
        // os quadros são diferentes entre si (é uma animação de verdade)
        assert_ne!(fanta.run[0].px, fanta.run[3].px);
        assert_ne!(fanta.run[3].px, fanta.run[7].px);
        // esqueleto não usa sprite estático; Fanta tem parado + 8 de corrida
        assert_eq!(s.atlas_sprites().len(), 9);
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

    fn build_gif(w: u32, h: u32, frames: usize) -> Vec<u8> {
        use image::codecs::gif::{GifEncoder, Repeat};
        use image::{Delay, Frame, RgbaImage};
        let mut buf = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut buf);
            enc.set_repeat(Repeat::Infinite).unwrap();
            for i in 0..frames {
                let mut img = RgbaImage::new(w, h);
                let x0 = 2 + (i as u32 * 2) % (w - 8);
                for y in 8..h - 2 {
                    for x in x0..x0 + 5 {
                        img.put_pixel(x, y, image::Rgba([200, 30, 60, 255]));
                    }
                }
                enc.encode_frame(Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(100, 1)))
                    .unwrap();
            }
        }
        buf
    }

    #[test]
    fn aplica_gif_de_corrida_ativa_persiste_e_remove() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("skins");
        let mut s = Skins::load(dir.clone());
        let gif_path = tmp.path().join("corrida_east.gif");
        fs::write(&gif_path, build_gif(24, 30, 4)).unwrap();

        // o esqueleto tem animação própria e não aceita .gif de corrida
        assert!(s.apply_run_gif(DEFAULT_SKIN, gif_path.to_str().unwrap()).is_err());
        assert!(!dir.join("run").join(DEFAULT_SKIN).exists());

        // aplica na Fanta Sombria (substitui a corrida embutida pelos quadros do gif)
        let msg = s.apply_run_gif("fanta_sombria", gif_path.to_str().unwrap()).unwrap();
        assert!(msg.contains("4 quadros"), "{msg}");
        let sk = s.list.iter().find(|k| k.id == "fanta_sombria").unwrap();
        assert_eq!(sk.run.len(), 4);
        let (rw, rh) = (sk.run[0].w, sk.run[0].h);
        assert_eq!((rw, rh), (11, 20), "recorte da união dos quadros");
        for fr in &sk.run {
            assert_eq!((fr.w, fr.h), (rw, rh));
        }
        // atlas: parado + 4 quadros
        assert!(s.atlas_sprites().iter().any(|(k, _)| k == "skin:fanta_sombria:run3"));
        assert!(dir.join("run").join("fanta_sombria").join("run_3.png").is_file());

        // recarrega: a corrida aplicada continua
        let again = Skins::load(dir.clone());
        let sk2 = again.list.iter().find(|k| k.id == "fanta_sombria").unwrap();
        assert_eq!(sk2.run.len(), 4);

        // remove a corrida aplicada à skin importada ao remover a skin
        let png = tmp.path().join("Heroi.png");
        fs::write(&png, solid_png(20, 44, [10, 20, 30, 255])).unwrap();
        s.import_from_input(png.to_str().unwrap(), "Heroi").unwrap();
        let id = s.active.clone();
        s.apply_run_gif(&id, gif_path.to_str().unwrap()).unwrap();
        assert_eq!(s.active_skin().run.len(), 4);
        s.remove(&id).unwrap();
        assert!(!dir.join("run").join(&id).exists());

        // erros: arquivo que não é gif e skin inexistente
        let bad = tmp.path().join("nao_e_gif.gif");
        fs::write(&bad, b"isso nao e um gif").unwrap();
        assert!(s.apply_run_gif("fanta_sombria", bad.to_str().unwrap()).is_err());
        assert!(s.apply_run_gif("inexistente", gif_path.to_str().unwrap()).is_err());
        assert!(s.apply_run_gif("fanta_sombria", "   ").is_err());
    }

    #[test]
    fn corrida_west_e_espelhada_e_corrida_fica_na_fanta() {
        // marcador vermelho em cima à esquerda e barra verde embaixo à direita
        let mut img = image::RgbaImage::new(10, 10);
        img.put_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
        for y in 7..10 {
            for x in 7..9 {
                img.put_pixel(x, y, image::Rgba([0, 255, 0, 255]));
            }
        }
        // sem espelhar: vermelho fica na coluna 0 e as linhas de cima
        let normal = normalize_run_frames(vec![img.clone()], false).unwrap();
        assert_eq!((normal[0].w, normal[0].h), (7, 8));
        assert_eq!(normal[0].get(0, 0), [255, 0, 0, 255]);
        assert_eq!(normal[0].get(0, 5)[3], 0);
        // espelhando: o vermelho vai para a última coluna e o verde para a esquerda
        let flipped = normalize_run_frames(vec![img], true).unwrap();
        assert_eq!(flipped[0].get(6, 0), [255, 0, 0, 255]);
        assert_eq!(flipped[0].get(0, 5), [0, 255, 0, 255]);

        // aplicar um gif com "west" no nome na Fanta sobrescreve a corrida dela
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("skins");
        let mut s = Skins::load(dir.clone());
        let west = tmp.path().join("Idle_v3_full_sprinting_west.gif");
        fs::write(&west, build_gif(24, 30, 6)).unwrap();
        s.apply_run_gif("fanta_sombria", west.to_str().unwrap()).unwrap();
        assert_eq!(s.list[1].run.len(), 6);
        // e continua valendo depois de recarregar (override da embutida)
        let again = Skins::load(dir);
        assert_eq!(again.list[1].run.len(), 6);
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
