pub mod models;
pub mod portable;

use arc_swap::ArcSwap;
use models::HomeConfig;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct ConfigStore {
    path: PathBuf,
    current: Arc<ArcSwap<HomeConfig>>,
    save_lock: Arc<Mutex<()>>,
}

impl ConfigStore {
    pub fn load_or_default(path: PathBuf) -> Result<Self, String> {
        let cfg = if path.is_file() {
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("Failed to read config {}: {e}", path.display()))?;
            serde_yaml::from_str::<HomeConfig>(&text)
                .map_err(|e| format!("Failed to parse config {}: {e}", path.display()))?
        } else {
            HomeConfig::default()
        };
        Ok(Self {
            path,
            current: Arc::new(ArcSwap::from_pointee(cfg)),
            save_lock: Arc::new(Mutex::new(())),
        })
    }

    pub fn from_config(path: PathBuf, cfg: HomeConfig) -> Self {
        Self {
            path,
            current: Arc::new(ArcSwap::from_pointee(cfg)),
            save_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn snapshot(&self) -> Arc<HomeConfig> {
        self.current.load_full()
    }

    pub fn get(&self) -> HomeConfig {
        (*self.current.load_full()).clone()
    }

    pub async fn update<F>(&self, f: F) -> Result<HomeConfig, String>
    where
        F: FnOnce(&mut HomeConfig),
    {
        let _guard = self.save_lock.lock().await;
        let mut next = self.get();
        f(&mut next);
        self.write_atomic(&next)?;
        self.current.store(Arc::new(next.clone()));
        Ok(next)
    }

    pub async fn replace(&self, next: HomeConfig) -> Result<(), String> {
        let _guard = self.save_lock.lock().await;
        self.write_atomic(&next)?;
        self.current.store(Arc::new(next));
        Ok(())
    }

    pub fn write_atomic(&self, cfg: &HomeConfig) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create config dir {}: {e}", parent.display()))?;
            }
        }
        let yaml = serde_yaml::to_string(cfg)
            .map_err(|e| format!("Failed to serialize config YAML: {e}"))?;
        let tmp_path = self.path.with_extension("yaml.tmp");
        fs::write(&tmp_path, yaml.as_bytes())
            .map_err(|e| format!("Failed to write temp config {}: {e}", tmp_path.display()))?;
        if let Err(e) = fs::rename(&tmp_path, &self.path) {
            // Windows fallback if destination exists and rename fails
            let _ = fs::remove_file(&self.path);
            fs::rename(&tmp_path, &self.path).map_err(|_| {
                format!(
                    "Failed to replace config {} (initial error: {e})",
                    self.path.display()
                )
            })?;
        }
        Ok(())
    }
}
