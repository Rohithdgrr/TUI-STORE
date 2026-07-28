use crate::models::App;
use anyhow::Result;
use rusqlite::Connection;
use std::path::PathBuf;

pub struct Cache {
    conn: Connection,
}

impl Cache {
    pub fn open() -> Result<Self> {
        let path = cache_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)?;
        let cache = Cache { conn };
        cache.migrate()?;
        Ok(cache)
    }

    fn migrate(&self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS apps (
                id          TEXT PRIMARY KEY,
                name        TEXT NOT NULL,
                summary     TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                homepage    TEXT NOT NULL DEFAULT '',
                author      TEXT NOT NULL DEFAULT '',
                license     TEXT NOT NULL DEFAULT '',
                categories  TEXT NOT NULL DEFAULT '[]',
                keywords    TEXT NOT NULL DEFAULT '[]',
                platforms   TEXT NOT NULL DEFAULT '[]',
                rating      REAL NOT NULL DEFAULT 0.0,
                review_count INTEGER NOT NULL DEFAULT 0,
                verified    INTEGER NOT NULL DEFAULT 0,
                install_commands TEXT NOT NULL DEFAULT '{}',
                icon_url    TEXT,
                screenshots TEXT NOT NULL DEFAULT '[]',
                installed   INTEGER NOT NULL DEFAULT 0,
                installed_version TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_apps_name ON apps(name);
            CREATE INDEX IF NOT EXISTS idx_apps_installed ON apps(installed);
            CREATE VIRTUAL TABLE IF NOT EXISTS apps_fts USING fts5(
                name, summary, description, keywords,
                content='apps', content_rowid='rowid'
            );",
        )?;
        Ok(())
    }

    pub fn search(&self, query: &str, category: Option<&str>) -> Result<Vec<App>> {
        if query.is_empty() {
            let mut stmt = self.conn.prepare(
                "SELECT * FROM apps ORDER BY rating DESC"
            )?;
            let apps = stmt.query_map([], |row| row_to_app(row))?
                .filter_map(|r| r.ok())
                .collect();
            return Ok(apps);
        }
        let mut sql = String::from(
            "SELECT a.* FROM apps a WHERE a.rowid IN (
                SELECT rowid FROM apps_fts WHERE apps_fts MATCH ?1
            )"
        );
        let params: Vec<Box<dyn rusqlite::types::ToSql>> = if let Some(cat) = category {
            sql.push_str(" AND a.categories LIKE ?2 ORDER BY a.rating DESC");
            vec![
                Box::new(query.to_string()) as Box<dyn rusqlite::types::ToSql>,
                Box::new(format!("%{}%", cat)),
            ]
        } else {
            sql.push_str(" ORDER BY a.rating DESC");
            vec![Box::new(query.to_string())]
        };

        let mut stmt = self.conn.prepare(&sql)?;
        let apps = stmt.query_map(
            rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
            |row| row_to_app(row),
        )?
        .filter_map(|r| r.ok())
        .collect();
        Ok(apps)
    }

    pub fn get_app(&self, id: &str) -> Result<Option<App>> {
        let mut stmt = self.conn.prepare(
            "SELECT * FROM apps WHERE id = ?1"
        )?;
        let mut rows = stmt.query_map([id], |row| row_to_app(row))?;
        match rows.next() {
            Some(Ok(app)) => Ok(Some(app)),
            _ => Ok(None),
        }
    }

    pub fn get_installed(&self) -> Result<Vec<App>> {
        let mut stmt = self.conn.prepare(
            "SELECT * FROM apps WHERE installed = 1"
        )?;
        let apps = stmt.query_map([], |row| row_to_app(row))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(apps)
    }

    pub fn upsert_apps(&self, apps: &[App]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM apps", [])?;
        tx.execute("DELETE FROM apps_fts", [])?;
        for app in apps {
            tx.execute(
                "INSERT INTO apps (id, name, summary, description, homepage, author,
                    license, categories, keywords, platforms, rating, review_count,
                    verified, install_commands, icon_url, screenshots)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                rusqlite::params![
                    app.id, app.name, app.summary, app.description, app.homepage,
                    app.author, app.license, serde_json::to_string(&app.categories).unwrap(),
                    serde_json::to_string(&app.keywords).unwrap(),
                    serde_json::to_string(&app.platforms).unwrap(),
                    app.rating, app.review_count, app.verified as i32,
                    serde_json::to_string(&app.install_commands).unwrap(),
                    app.icon_url, serde_json::to_string(&app.screenshots).unwrap(),
                ],
            )?;
            tx.execute(
                "INSERT INTO apps_fts (rowid, name, summary, description, keywords)
                VALUES (last_insert_rowid(), ?1, ?2, ?3, ?4)",
                rusqlite::params![
                    app.name, app.summary, app.description,
                    app.keywords.join(" "),
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_installed(&self, id: &str, version: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE apps SET installed = 1, installed_version = ?1 WHERE id = ?2",
            [version, Some(id)],
        )?;
        Ok(())
    }

    pub fn set_uninstalled(&self, id: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE apps SET installed = 0, installed_version = NULL WHERE id = ?1",
            [id],
        )?;
        Ok(())
    }

    pub fn app_count(&self) -> Result<u32> {
        self.conn
            .query_row("SELECT COUNT(*) FROM apps", [], |r| r.get(0))
            .map_err(Into::into)
    }
}

fn row_to_app(row: &rusqlite::Row) -> rusqlite::Result<App> {
    Ok(App {
        id: row.get("id")?,
        name: row.get("name")?,
        summary: row.get("summary")?,
        description: row.get("description")?,
        homepage: row.get("homepage")?,
        repository: None,
        author: row.get("author")?,
        license: row.get("license")?,
        categories: serde_json::from_str(&row.get::<_, String>("categories")?).unwrap_or_default(),
        keywords: serde_json::from_str(&row.get::<_, String>("keywords")?).unwrap_or_default(),
        platforms: serde_json::from_str(&row.get::<_, String>("platforms")?).unwrap_or_default(),
        rating: row.get("rating")?,
        review_count: row.get("review_count")?,
        verified: row.get::<_, i32>("verified")? != 0,
        install_commands: serde_json::from_str(&row.get::<_, String>("install_commands")?).unwrap_or_default(),
        icon_url: row.get("icon_url")?,
        screenshots: serde_json::from_str(&row.get::<_, String>("screenshots")?).unwrap_or_default(),
    })
}

fn cache_path() -> PathBuf {
    let base = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("tui-store").join("apps.db")
}
