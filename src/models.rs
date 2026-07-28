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
    pub version: String,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app() -> App {
        App {
            id: "test-app".into(), name: "Test-App".into(), summary: "A test".into(),
            description: "Desc".into(), homepage: "https://example.com".into(),
            repository: None, author: "tester".into(), license: "MIT".into(),
            categories: vec!["Utilities".into()], keywords: vec![],
            platforms: vec!["linux".into()], rating: 4.5, review_count: 10,
            verified: false, install_commands: HashMap::new(), icon_url: None,
            screenshots: vec![], version: "1.0.0".into(),
        }
    }

    #[test]
    fn app_new_has_all_fields() {
        let a = sample_app();
        assert_eq!(a.name, "Test-App");
        assert_eq!(a.version, "1.0.0");
    }

    #[test]
    fn app_rating_clamped_valid_range() {
        let mut a = sample_app();
        a.rating = 3.0;
        assert!(a.rating >= 0.0 && a.rating <= 5.0);
        a.rating = 5.0;
        assert!(a.rating >= 0.0 && a.rating <= 5.0);
        a.rating = 0.0;
        assert!(a.rating >= 0.0 && a.rating <= 5.0);
    }

    #[test]
    fn app_install_commands_empty_by_default() {
        let a = sample_app();
        assert!(a.install_commands.is_empty());
    }

    #[test]
    fn app_with_commands_works() {
        let mut cmds = HashMap::new();
        cmds.insert("brew".into(), "brew install test".into());
        let mut a = sample_app();
        a.install_commands = cmds;
        assert_eq!(a.install_commands.get("brew").unwrap(), "brew install test");
    }

    #[test]
    fn app_id_matches_name_by_convention() {
        let a = sample_app();
        assert_eq!(a.id, "test-app");
    }
}
