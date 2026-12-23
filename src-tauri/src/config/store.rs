use crate::config::models::AppSettings;
use crate::engine::userscripts::parse_userscript;
use std::fs;
use std::path::{Path, PathBuf};

pub const STARTER_COSMETIC_SCRIPT: &str =
    include_str!("../../assets/userscripts/cosmetic_helper.user.js");
pub const STARTER_CLEAN_READER_SCRIPT: &str =
    include_str!("../../assets/userscripts/clean_reader.user.js");

pub fn resolve_data_dir() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("com", "AdGod", "AdGod") {
        let dir = proj.data_dir().to_path_buf();
        let _ = ensure_subdirs(&dir);
        return dir;
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("AdGod");
        let _ = ensure_subdirs(&dir);
        return dir;
    }
    let dir = PathBuf::from(".adgod_data");
    let _ = ensure_subdirs(&dir);
    dir
}

pub fn ensure_subdirs(data_dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(data_dir)?;
    fs::create_dir_all(data_dir.join("filters"))?;
    fs::create_dir_all(data_dir.join("certs"))?;
    fs::create_dir_all(data_dir.join("userscripts"))?;
    Ok(())
}

pub fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

pub fn load_settings(data_dir: &Path) -> AppSettings {
    let path = settings_path(data_dir);
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
            return parsed;
        }
    }
    let mut settings = AppSettings::default();
    // Pre-seed two clean example userscripts
    settings.extensions = vec![
        parse_userscript(
            "builtin-cosmetic-helper".into(),
            STARTER_COSMETIC_SCRIPT,
            None,
            true,
        ),
        parse_userscript(
            "builtin-clean-reader".into(),
            STARTER_CLEAN_READER_SCRIPT,
            None,
            false,
        ),
    ];
    let _ = save_settings(data_dir, &settings);
    settings
}

pub fn save_settings(data_dir: &Path, settings: &AppSettings) -> std::io::Result<()> {
    ensure_subdirs(data_dir)?;
    let path = settings_path(data_dir);
    let tmp = data_dir.join("settings.json.tmp");
    let content = serde_json::to_string_pretty(settings)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    fs::write(&tmp, content)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}
