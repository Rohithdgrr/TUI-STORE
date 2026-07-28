use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct App {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub homepage: String,
    pub repository: Option<String>,
    pub author: String,
    pub license: String,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub platforms: Vec<String>,
    pub rating: f32,
    pub review_count: u32,
    pub verified: bool,
    pub install_commands: HashMap<String, String>,
    pub icon_url: Option<String>,
    pub screenshots: Vec<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Review {
    pub id: String,
    pub app_id: String,
    pub user: String,
    pub rating: u8,
    pub body: String,
    pub created_at: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppVersion {
    pub version: String,
    pub changelog: Option<String>,
    pub checksum: Option<String>,
    pub created_at: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub apps: Vec<App>,
    pub total: usize,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppDetail {
    pub app: App,
    pub versions: Vec<AppVersion>,
    pub reviews: Vec<Review>,
    pub installed: bool,
    pub installed_version: Option<String>,
}
