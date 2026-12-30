//! Ponte Rust ↔ Lua. Todo o código Lua fica embutido no binário
//! (`lua/config.lua` e `lua/launcher.lua`), então o launcher é um executável único.

use crate::model::*;
use crate::settings::Settings;
use mlua::{Function, Lua, LuaSerdeExt, Value};
use serde::{de::DeserializeOwned, Serialize};

fn lua_err(e: mlua::Error) -> String {
    format!("erro no Lua: {e}")
}

pub const CONFIG_SRC: &str = include_str!("../lua/config.lua");
pub const LOGIC_SRC: &str = include_str!("../lua/launcher.lua");

pub struct LuaEngine {
    lua: Lua,
}

impl LuaEngine {
    pub fn new() -> Result<Self, String> {
        Self::with_sources(CONFIG_SRC, LOGIC_SRC)
    }

    pub fn with_sources(config_src: &str, logic_src: &str) -> Result<Self, String> {
        let lua = Lua::new();
        let bootstrap = r#"
            local cfg_chunk = assert(load(__MORTALHA_CONFIG, "config.lua"))
            local logic_chunk = assert(load(__MORTALHA_LOGIC, "launcher.lua"))
            MORTALHA = { config = cfg_chunk(), logic = logic_chunk() }
        "#;
        lua.globals().set("__MORTALHA_CONFIG", config_src).map_err(lua_err)?;
        lua.globals().set("__MORTALHA_LOGIC", logic_src).map_err(lua_err)?;
        lua.load(bootstrap).set_name("bootstrap.lua").exec().map_err(lua_err)?;
        Ok(Self { lua })
    }

    fn function(&self, name: &str) -> Result<Function, String> {
        let module: mlua::Table = self.lua.globals().get("MORTALHA").map_err(lua_err)?;
        let logic: mlua::Table = module.get("logic").map_err(lua_err)?;
        let func: Function = logic.get(name).map_err(lua_err)?;
        Ok(func)
    }

    fn to_val<T: Serialize + ?Sized>(&self, v: &T) -> Result<Value, String> {
        self.lua.to_value(v).map_err(lua_err)
    }

    fn call<R: DeserializeOwned>(&self, name: &str, args: Vec<Value>) -> Result<R, String> {
        let func = self.function(name)?;
        let result: Value = func.call(mlua::MultiValue::from_vec(args)).map_err(lua_err)?;
        self.lua.from_value(result).map_err(lua_err)
    }

    pub fn config(&self) -> Result<LuaConfig, String> {
        let module: mlua::Table = self.lua.globals().get("MORTALHA").map_err(lua_err)?;
        let cfg: mlua::Value = module.get("config").map_err(lua_err)?;
        self.lua.from_value(cfg).map_err(lua_err)
    }

    pub fn strings(&self, lang: &str) -> Result<Strings, String> {
        let lang = self.to_val(lang)?;
        self.call("strings", vec![lang])
    }

    pub fn normalize_release(
        &self,
        raw: &Release,
        os: &str,
        arch: &str,
        cfg: &LuaConfig,
        lang: &str,
    ) -> Result<NormalizedRelease, String> {
        // (raw, os_name, arch, cfg, lang)
        let raw_json = serde_json::to_value(raw).map_err(|e| format!("serialização: {e}"))?;
        let args = vec![
            self.to_val(&raw_json)?,
            self.to_val(os)?,
            self.to_val(arch)?,
            self.to_val(cfg)?,
            self.to_val(lang)?,
        ];
        self.call("normalize_release", args)
    }

    pub fn normalize_releases(
        &self,
        list: &[Release],
        os: &str,
        arch: &str,
        cfg: &LuaConfig,
        lang: &str,
    ) -> Result<Vec<NormalizedRelease>, String> {
        let list_json = serde_json::to_value(list).map_err(|e| format!("serialização: {e}"))?;
        let args = vec![
            self.to_val(&list_json)?,
            self.to_val(os)?,
            self.to_val(arch)?,
            self.to_val(cfg)?,
            self.to_val(lang)?,
        ];
        self.call("normalize_releases", args)
    }

    pub fn decide(&self, ctx: &DecideCtx) -> Result<Decision, String> {
        let ctx = self.to_val(ctx)?;
        self.call("decide", vec![ctx])
    }

    pub fn sanitize_settings(&self, settings: &Settings, cfg: &LuaConfig) -> Result<Settings, String> {
        let a = self.to_val(settings)?;
        let b = self.to_val(cfg)?;
        self.call("sanitize_settings", vec![a, b])
    }

    pub fn build_launch_args(&self, settings: &Settings, version: &str) -> Result<Vec<String>, String> {
        let a = self.to_val(settings)?;
        let b = self.to_val(version)?;
        self.call("build_launch_args", vec![a, b])
    }

    pub fn version_compare(&self, a: &str, b: &str) -> Result<i32, String> {
        let va = self.to_val(a)?;
        let vb = self.to_val(b)?;
        let n: f64 = self.call("version_compare", vec![va, vb])?;
        Ok(n as i32)
    }

    pub fn platform_key(&self, os: &str, arch: &str) -> Result<String, String> {
        let a = self.to_val(os)?;
        let b = self.to_val(arch)?;
        self.call("platform_key", vec![a, b])
    }
}

/// Sistema operacional no formato usado por config.lua ("linux", "windows").
pub fn current_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

/// Arquitetura no formato usado por config.lua ("x64", "arm64").
pub fn current_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> LuaEngine {
        LuaEngine::new().expect("lua embutido deve carregar")
    }

    #[test]
    fn config_carrega() {
        let cfg = engine().config().unwrap();
        assert_eq!(cfg.app.game, "Mortalha");
        assert!(!cfg.app.languages.is_empty());
        assert_eq!(cfg.assets.manifest, "manifest.json");
        assert!(cfg.limits.extra_args >= 100);
    }

    #[test]
    fn strings_pt_e_en_completos() {
        let lua = engine();
        let pt = lua.strings("pt-BR").unwrap();
        let en = lua.strings("en").unwrap();
        assert_eq!(pt.nav_home, "Início");
        assert_eq!(en.nav_home, "Home");
        assert_eq!(pt.title_close, "Fechar");
        assert_eq!(en.title_close, "Close");
        // idioma desconhecido cai para pt-BR
        let xx = lua.strings("xx").unwrap();
        assert_eq!(xx.nav_home, "Início");
    }

    #[test]
    fn versoes() {
        let lua = engine();
        assert_eq!(lua.version_compare("0.2.0", "0.1.9").unwrap(), 1);
        assert_eq!(lua.version_compare("0.2.0", "0.2.0").unwrap(), 0);
        assert_eq!(lua.version_compare("0.2.0-beta.1", "0.2.0").unwrap(), -1);
    }

    fn fake_release() -> Release {
        serde_json::from_value(serde_json::json!({
            "tag_name": "v0.2.0",
            "name": "Atualização 0.2.0 — O Despertar",
            "body": "## Novidades\n- Novo bioma: Cripta\n- Chefe: Ceifador\n## Correções\n- Ajustes de desempenho",
            "draft": false,
            "prerelease": false,
            "published_at": "2026-12-29T10:00:00Z",
            "html_url": "https://github.com/exemplo/mortalha/releases/tag/v0.2.0",
            "assets": [
                {"name": "mortalha-linux-x64.tar.gz", "browser_download_url": "https://exemplo/mortalha-linux-x64.tar.gz", "size": 1572864},
                {"name": "manifest.json", "browser_download_url": "https://exemplo/manifest.json", "size": 512},
                {"name": "mortalha-launcher-linux-x64", "browser_download_url": "https://exemplo/mortalha-launcher-linux-x64", "size": 8388608}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn normaliza_release() {
        let lua = engine();
        let cfg = lua.config().unwrap();
        let n = lua.normalize_release(&fake_release(), "linux", "x64", &cfg, "pt-BR").unwrap();
        assert_eq!(n.version, "0.2.0");
        assert_eq!(n.title, "Atualização 0.2.0 — O Despertar");
        assert_eq!(n.date, "29/12/2026");
        assert!(n.ready);
        assert_eq!(n.game_asset.as_ref().unwrap().name, "mortalha-linux-x64.tar.gz");
        assert_eq!(n.game_asset.as_ref().unwrap().size_label, "1,5 MB");
        assert_eq!(n.manifest_asset.as_ref().unwrap().name, "manifest.json");
        assert_eq!(n.launcher_asset.as_ref().unwrap().name, "mortalha-launcher-linux-x64");
        assert_eq!(n.sections.len(), 2);
        assert_eq!(n.sections[0].title, "Novidades");
        assert_eq!(n.sections[0].items.len(), 2);
        assert_eq!(n.sections[1].items[0], "Ajustes de desempenho");

        let en = lua.normalize_release(&fake_release(), "linux", "x64", &cfg, "en").unwrap();
        assert_eq!(en.game_asset.as_ref().unwrap().size_label, "1.5 MB");
        assert_eq!(en.date, "2026-12-29");
    }

    #[test]
    fn normaliza_lista_e_ignora_rascunho() {
        let lua = engine();
        let cfg = lua.config().unwrap();
        let mut draft = fake_release();
        draft.draft = true;
        draft.tag_name = "v9.9.9".into();
        let out = lua
            .normalize_releases(&[fake_release(), draft], "linux", "x64", &cfg, "pt-BR")
            .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].version, "0.2.0");
    }

    #[test]
    fn decide_integra_com_lua() {
        let lua = engine();
        let ctx = DecideCtx {
            lang: "pt-BR".into(),
            launcher_version: "0.1.0".into(),
            installed_version: None,
            installed_ok: false,
            latest_version: Some("0.2.0".into()),
            latest_title: "Atualização 0.2.0 — O Despertar".into(),
            latest_date: "29/12/2026".into(),
            latest_size: "1,5 MB".into(),
            latest_ready: true,
            has_release: true,
            has_news: true,
            launcher_latest: Some("0.1.0".into()),
            launcher_available: true,
            check_state: "done".into(),
            check_error: String::new(),
            busy: String::new(),
            running: false,
            repo: "exemplo/mortalha".into(),
        };
        let d = lua.decide(&ctx).unwrap();
        assert_eq!(d.primary, "install");
        assert!(d.enabled);
        assert_eq!(d.primary_label, "Baixar e jogar");
        assert_eq!(d.badge, "NOVA VERSÃO • 0.2.0");
        assert_eq!(d.version_installed, "—");
        assert_eq!(d.version_latest, "0.2.0");
        assert_eq!(d.hero_title, "Atualização 0.2.0 — O Despertar");

        let mut ctx2 = ctx.clone();
        ctx2.installed_version = Some("0.1.0".into());
        ctx2.installed_ok = true;
        let d2 = lua.decide(&ctx2).unwrap();
        assert_eq!(d2.primary, "update");
        assert_eq!(d2.primary_label, "Atualizar para 0.2.0");
    }

    #[test]
    fn settings_e_argumentos() {
        let lua = engine();
        let cfg = lua.config().unwrap();
        let s = lua.sanitize_settings(&Settings::default(), &cfg).unwrap();
        assert_eq!(s.language, "pt-BR");
        assert!(s.check_on_start);
        assert!(!s.minimize_on_play);

        let mut s2 = Settings::default();
        s2.minimize_on_play = true;
        s2.extra_args = "--dev --titulo=\"Meu Mundo\"".into();
        let clean = lua.sanitize_settings(&s2, &cfg).unwrap();
        assert!(clean.minimize_on_play);
        let args = lua.build_launch_args(&clean, "0.2.0").unwrap();
        assert_eq!(args, vec!["--dev", "--titulo=Meu Mundo", "--launcher-version=0.2.0"]);
    }
}
