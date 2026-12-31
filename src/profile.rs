//! A single writer for JSON. Lua works on a copy of the settings and
//! never owns their lifetime. The worker reloads external edits independently.
use crate::config::{self, DEFAULTS, Match, Settings};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

static PROFILE: OnceLock<Mutex<Profile>> = OnceLock::new();

struct Profile {
    path: PathBuf,
    raw: Option<String>,
    full: String,
    active: Option<Settings>,
    revision: i64,
    error: Option<String>,
}

fn atomic_write(path: &Path, text: &str) -> io::Result<()> {
    let stage = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&stage)?;
    let write = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let complete = write.and_then(|()| fs::rename(&stage, path));
    if complete.is_err() {
        let _ = fs::remove_file(stage);
    }
    complete
}

fn read(path: &Path) -> Result<String, String> {
    let size = fs::metadata(path)
        .map_err(|_| "找不到 SF6SteamPresence.json")?
        .len();
    if size > 128 * 1024 {
        return Err("JSON 文件超过 128 KiB".into());
    }
    fs::read_to_string(path).map_err(|e| format!("读取 JSON 失败 {e}"))
}

impl Profile {
    fn open(path: PathBuf) -> Self {
        let mut p = Self {
            path,
            raw: None,
            full: DEFAULTS.into(),
            active: None,
            revision: 0,
            error: None,
        };
        if !p.path.exists()
            && let Err(e) = p.create()
        {
            p.error = Some(e);
            return p;
        }
        p.reload();
        p
    }

    fn create(&self) -> Result<(), String> {
        let legacy = self.path.with_extension("toml");
        let initial = match fs::read_to_string(&legacy) {
            Ok(old) => config::migrate(&old)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => "{}\n".into(),
            Err(e) => return Err(format!("旧配置读取失败 {e}")),
        };
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if self.path.exists() {
            return Ok(());
        }
        atomic_write(&self.path, &initial).map_err(|e| format!("创建 JSON 失败 {e}"))
    }

    fn update(&mut self, text: &str) -> Result<(), String> {
        let full = config::document(text)?;
        let settings = Settings::from_document(&full)?;
        self.full = full.to_string();
        self.active = Some(settings);
        self.revision = self.revision.wrapping_add(1);
        self.error = None;
        Ok(())
    }

    fn reload(&mut self) {
        match read(&self.path) {
            Ok(text) => {
                if Some(&text) == self.raw.as_ref() {
                    return;
                }
                if let Err(err) = self.update(&text) {
                    self.error = Some(err);
                }
                self.raw = Some(text);
            }
            Err(e) => {
                // Don't keep advertising if the user removes the file.
                self.raw = None;
                self.active = None;
                if self.error.is_none() {
                    self.error = Some(e);
                }
            }
        }
    }

    fn save(&mut self, payload: &str) -> Result<(), String> {
        let full = config::document(payload)?;
        let settings = Settings::from_document(&full)?;
        let raw = config::compact(&full)?;
        if raw.len() > 128 * 1024 {
            return Err("JSON 文件过大".into());
        }
        if read(&self.path).ok() != self.raw {
            self.reload();
            return Err("检测到外部修改，请重新载入。".into());
        }
        if self.error.is_some() && self.path.exists() {
            return Err("请先修复 JSON 文件，再重新载入。".into());
        }
        atomic_write(&self.path, &raw).map_err(|e| format!("保存失败 {e}"))?;
        self.full = full.to_string();
        self.active = Some(settings);
        self.raw = Some(raw);
        self.revision = self.revision.wrapping_add(1);
        self.error = None;
        Ok(())
    }
}

pub fn init(path: PathBuf) {
    PROFILE.get_or_init(|| Mutex::new(Profile::open(path)));
}

fn lock() -> Option<std::sync::MutexGuard<'static, Profile>> {
    PROFILE.get()?.lock().ok()
}

pub fn settings() -> String {
    lock()
        .map(|p| p.full.clone())
        .unwrap_or_else(|| DEFAULTS.to_owned())
}
pub fn revision() -> i64 {
    lock().map_or(0, |p| p.revision)
}
pub fn save(text: &str) -> Result<(), String> {
    lock().ok_or("配置未初始化")?.save(text)
}
pub fn error() -> Option<String> {
    lock().and_then(|p| p.error.clone())
}
pub fn target(state: Option<Match>, reload: bool) -> (Option<String>, &'static str, bool) {
    let Some(mut p) = lock() else {
        return (None, "配置不可用", false);
    };
    if reload {
        p.reload();
    }
    if let Some(cfg) = &p.active {
        crate::overlay::options(cfg.debug_overlay, cfg.debug_details);
    }
    match (&p.active, state) {
        (None, _) => (None, "配置不可用", false),
        (Some(cfg), _) if !cfg.enabled => (None, "插件已关闭", false),
        (_, None) => (None, "空闲 · 原游戏名", true),
        (Some(cfg), Some(m)) => (cfg.render(m), "该模式已关闭", true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_once_save_reload_and_protect_external_edits() {
        let dir = std::env::temp_dir().join(format!(
            "sf6-presence-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("Presence.json");
        let legacy = path.with_extension("toml");
        fs::write(&legacy, "game_name = 'SF6'\nshow_p2 = true\n").unwrap();
        let mut p = Profile::open(path.clone());
        let m = Match::new(24, 26, 2).unwrap();
        assert_eq!(
            p.active.as_ref().unwrap().render(m).unwrap(),
            "SF6 - 回放 | 维嘉 vs 卢克"
        );
        p.save(r#"{"enabled":false}"#).unwrap();
        assert!(!Profile::open(path.clone()).active.unwrap().enabled);
        fs::write(&path, "{").unwrap();
        assert!(p.save("{}").is_err());
        assert!(p.error.is_some() && !p.active.as_ref().unwrap().enabled);
        assert_eq!(read(&path).unwrap(), "{");
        fs::write(&path, r#"{"game_name":"街霸"}"#).unwrap();
        p.reload();
        assert!(p.error.is_none());
        assert_eq!(
            p.active.as_ref().unwrap().render(m).unwrap(),
            "街霸 - 回放 | 维嘉"
        );
        fs::remove_file(&path).unwrap();
        p.reload();
        assert!(p.active.is_none());
        fs::remove_file(&legacy).unwrap();
        fs::remove_dir(&dir).unwrap();
    }
}
