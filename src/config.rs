use serde::Deserialize;
use std::path::PathBuf;

#[allow(dead_code)]
#[derive(Debug, Deserialize, Default)]
pub struct Config {
    pub provider_priority: Option<Vec<String>>,
    pub sync_interval_hours: Option<u64>,
    pub theme: Option<String>,
}

#[allow(dead_code)]
impl Config {
    pub fn load() -> Self {
        let path = config_path();
        if !path.exists() {
            return Config::default();
        }
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => return Config::default(),
        };
        toml::from_str(&content).unwrap_or_default()
    }

    pub fn provider_order(&self) -> Vec<String> {
        const DEFAULT: &[&str] = &["cargo", "brew", "apt", "pip", "npm", "go"];
        self.provider_priority
            .clone()
            .unwrap_or_else(|| DEFAULT.iter().map(|s| s.to_string()).collect())
    }
}

#[allow(dead_code)]
fn config_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("tui-store");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.toml")
}
