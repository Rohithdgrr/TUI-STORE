mod cache;
mod config;
mod data;
mod manifest;
mod models;
mod providers;

use cache::Cache;
use clap::{Parser, Subcommand};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;
use std::collections::HashSet;
use std::io;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "tui-store")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    Tui,
    Search { query: String, #[arg(short, long)] category: Option<String> },
    Install { name: String },
    Uninstall { name: String },
    Update { #[arg(long)] all: bool, name: Option<String> },
    ListInstalled,
    Publish { path: String },
    Init { name: String },
    Help,
    Sync,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        None | Some(Commands::Tui) => run_tui()?,
        Some(cmd) => run_cli(cmd)?,
    }
    Ok(())
}

fn run_cli(cmd: Commands) -> anyhow::Result<()> {
    let cache = Cache::open()?;
    let config = config::Config::load();
    let order = config.provider_order();
    match cmd {
        Commands::Search { query, category } => {
            for app in cache.search(&query, category.as_deref())? {
                println!("{}  {}  {}  {}", app.name, format_rating(app.rating), app.summary, app.license);
            }
        }
        Commands::Install { name } => {
            let app = cache.get_app(&name)?.ok_or_else(|| anyhow::anyhow!("'{}' not found", name))?;
            for p in providers::detect_providers(Some(&order)) {
                if let Some(cmd) = app.install_commands.get(p.name()) {
                    println!("Installing {} via {}...", app.name, p.name());
                    p.install(&cmd)?;
                    cache.set_installed(&app.id, Some("latest"))?;
                    let _ = cache.record_version(&app.id, &app.version);
                    println!("✓ {} installed", app.name);
                    return Ok(());
                }
            }
            anyhow::bail!("no compatible package manager");
        }
        Commands::Uninstall { name } => {
            for p in providers::detect_providers(Some(&order)) {
                if p.list_installed()?.iter().any(|i| i == &name) {
                    p.uninstall(&name)?; cache.set_uninstalled(&name)?;
                    println!("✓ {} uninstalled", name); return Ok(());
                }
            }
            println!("'{}' not found", name);
        }
        Commands::Update { all, name } => {
            for p in providers::detect_providers(Some(&order)) {
                if all { for app in cache.get_installed()? {
                if app.install_commands.contains_key(p.name()) {
                        print!("Updating {}... ", app.name); println!("{}", if p.update(&app.name).is_ok() { "✓" } else { "✗" }); break;
                    }
                }} else if let Some(ref n) = name { if p.update(n).is_ok() { println!("✓ {}", n); return Ok(()); } }
            }
        }
        Commands::ListInstalled => { for app in cache.get_installed()? { println!("{}", app.name); } }
        Commands::Publish { path } => {
            validate_path(&path).map_err(|e| anyhow::anyhow!("{}", e))?;
            let v = manifest::parse(&path)?; println!("✓ {} v{}", v.app.name, v.version);
        }
        Commands::Init { name } => {
            if name.contains('/') || name.contains('\\') || name.contains("..") {
                anyhow::bail!("invalid app name: must not contain path separators");
            }
            let f = format!("{}.toml", name); std::fs::write(&f, &manifest::generate_template(&name))?; println!("✓ Created {}", f);
        }
        Commands::Help => {
            println!("tui-store — keyboard-first CLI/TUI app marketplace");
            println!("");
            println!("KEYBINDINGS");
            println!("  /          Focus search input");
            println!("  g / Home   Jump to first result");
            println!("  G / End    Jump to last result");
            println!("  ↑/k       Scroll up");
            println!("  ↓/j       Scroll down");
            println!("  Enter     Open app detail");
            println!("  i         Install app");
            println!("  x         Uninstall app");
            println!("  c         Filter by category");
            println!("  f         Toggle favorite");
            println!("  v         View version history");
            println!("  S         Show screenshot (chafa/kitty)");
            println!("  F         View favorites");
            println!("  h         View install history");
            println!("  h         View install history");
            println!("  s         Show installed list");
            println!("  u         Update all installed");
            println!("  ?         Toggle help");
            println!("  q / Esc   Quit");
            println!("");
            println!("COMMANDS");
            println!("  tui-store tui              Launch TUI");
            println!("  tui-store search <query>   Search apps");
            println!("  tui-store install <name>   Install app");
            println!("  tui-store uninstall <name> Uninstall app");
            println!("  tui-store update <name>    Update app");
            println!("  tui-store update --all     Update all installed");
            println!("  tui-store list-installed   List installed");
            println!("  tui-store init <name>      Create manifest");
            println!("  tui-store publish <path>   Validate manifest");
        }
        Commands::Sync => { cache.upsert_apps(&data::seed_apps())?; println!("✓ {} apps", cache.app_count()?); }
        Commands::Tui => {}
    }
    Ok(())
}

fn run_tui() -> anyhow::Result<()> {
    use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode};
    use crossterm::execute;
    use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
    use ratatui::backend::CrosstermBackend;
    use ratatui::Terminal;

    let cache = Cache::open()?;
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    if cache.app_count()? == 0 { cache.upsert_apps(&data::seed_apps())?; }

    let installed = cache.get_installed().unwrap_or_default();
    let featured = cache.search("", None).unwrap_or_default();
    let tui_cfg = config::Config::load();
    let provider_priority = tui_cfg.provider_order();
    let categories = vec![
        "Cloud Tools", "DevOps", "Editors", "File Management",
        "Media", "Networking", "Productivity", "Security",
        "System Monitoring", "Text Processing", "Utilities", "Version Control",
    ];
    cache.init_recent()?;
    let search_history = cache.get_recent_searches().unwrap_or_default();
    cache.init_favorites()?;
    cache.init_history()?;
    let favorites: HashSet<String> = cache.get_favorites().unwrap_or_default().into_iter().collect();
    let history = cache.get_history().unwrap_or_default();
    let mut state = TuiState {
        provider_priority,
        search_history,
        search_history_index: None,
        query: String::new(),
        results: featured,
        selected_search: 0,
        selected_installed: 0,
        selected_category: 0,
        selected_favorite: 0,
        selected_history: 0,
        category: None,
        mode: Mode::Search,
        detail_app: None,
        detail_scroll: 0,
        input_mode: InputMode::Normal,
        installed,
        status: "✓ 47 apps — [/] search  [?] help".to_string(),
        install_output: Vec::new(),
        output_scroll: 0,
        all_categories: categories,
        show_category_picker: false,
        confirm_msg: None,
        help_page: 0,
        exit_requested: false,
        operation_in_progress: false,
        output_rx: None,
        pending_app_id: None,
        pending_is_install: false,
        readme_cache: std::collections::HashMap::new(),
        readme_rx: None,
        favorites,
        history,
    };

    loop {
        state.poll_output(&cache);
        state.poll_readme();
        terminal.draw(|f| render(f, &mut state))?;

        if state.exit_requested {
            state.exit_requested = false;
            if state.operation_in_progress {
                state.status = "⏳ operation in progress — press q again to force quit".to_string();
                state.exit_requested = false;
            } else {
                break;
            }
        }

        if !event::poll(Duration::from_millis(100))? { continue; }
        if let Event::Key(key) = event::read()? {
            match state.mode {
                Mode::Search => {
                    if state.show_category_picker {
                        match key.code {
                            KeyCode::Esc | KeyCode::Tab => state.show_category_picker = false,
                            KeyCode::Up | KeyCode::Char('k') => state.selected_category = state.selected_category.saturating_sub(1),
                            KeyCode::Down | KeyCode::Char('j') => state.selected_category = state.selected_category.saturating_add(1).min(state.all_categories.len().saturating_sub(1)),
                            KeyCode::Enter => {
                                let cat = state.all_categories.get(state.selected_category).copied();
                                state.category = cat.map(|s| s.to_string());
                                state.show_category_picker = false;
                                state.refresh_search(&cache);
                            }
                            _ => {}
                        }
                    } else {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') => state.exit_requested = true,
                            KeyCode::Char('?') => state.mode = Mode::Help,
                            KeyCode::Char('/') => state.input_mode = InputMode::Search,
                            KeyCode::Char('i') if !state.operation_in_progress => {
                                let app = state.results.get(state.selected_search).cloned();
                                if let Some(a) = app { state.confirm_msg = Some(format!("Install {}?", a.name)); }
                            }
                            KeyCode::Char('u') if !state.operation_in_progress => { state.update_all(&cache); }
                            KeyCode::Char('c') => state.show_category_picker = !state.show_category_picker,
                            KeyCode::Char('s') => { state.mode = Mode::Installed; state.selected_installed = 0; }
                            KeyCode::Char('f') => {
                                if let Some(app) = state.results.get(state.selected_search) {
                                    let fav = cache.toggle_favorite(&app.id).unwrap_or(false);
                                    if fav { state.favorites.insert(app.id.clone()); } else { state.favorites.remove(&app.id); }
                                    state.status = if fav { format!("♥ {} favorited", app.name) } else { format!("♡ {} unfavorited", app.name) };
                                }
                            }
                            KeyCode::Char('h') => { state.history = cache.get_history().unwrap_or_default(); state.selected_history = 0; state.mode = Mode::History; }
                            KeyCode::Char('F') => { state.mode = Mode::Favorites; state.selected_favorite = 0; }
                            KeyCode::Enter => {
                                let app = state.results.get(state.selected_search).cloned();
                                if let Some(a) = app {
                                    state.fetch_readme(&a);
                                    state.detail_app = Some(a); state.detail_scroll = 0; state.mode = Mode::Detail;
                                }
                            }
                            KeyCode::Up | KeyCode::Char('k') => state.selected_search = state.selected_search.saturating_sub(1),
                            KeyCode::Down | KeyCode::Char('j') => state.selected_search = state.selected_search.saturating_add(1).min(state.results.len().saturating_sub(1)),
                            KeyCode::Home | KeyCode::Char('g') => state.selected_search = 0,
                            KeyCode::End | KeyCode::Char('G') => state.selected_search = state.results.len().saturating_sub(1),
                            _ => {}
                        }
                    }
                }
                Mode::Detail => match key.code {
                    KeyCode::Esc | KeyCode::Backspace => { state.mode = Mode::Search; state.detail_app = None; }
                    KeyCode::Char('i') if !state.operation_in_progress => {
                        if let Some(ref a) = state.detail_app { state.confirm_msg = Some(format!("Install {}?", a.name)); }
                    }
                    KeyCode::Char('x') if !state.operation_in_progress => {
                        if let Some(ref a) = state.detail_app {
                            if state.installed.iter().any(|x| x.id == a.id) {
                                state.confirm_msg = Some(format!("Uninstall {}?", a.name));
                            }
                        }
                    }
                    KeyCode::Char('f') => {
                        if let Some(ref a) = state.detail_app {
                            let fav = cache.toggle_favorite(&a.id).unwrap_or(false);
                            if fav { state.favorites.insert(a.id.clone()); } else { state.favorites.remove(&a.id); }
                            state.status = if fav { format!("♥ {} favorited", a.name) } else { format!("♡ {} unfavorited", a.name) };
                        }
                    }
                    KeyCode::Char('v') => {
                        if let Some(ref a) = state.detail_app {
                            let v = cache.get_versions(&a.id).unwrap_or_default();
                            if v.is_empty() { state.status = "No version history for this app".into(); }
                            else {
                                let list: Vec<String> = v.iter().map(|(ver, ts)| format!("v{} ({})", ver, &ts[..10])).collect();
                                state.status = format!("Version history: {}", list.join("  →  "));
                            }
                        }
                    }
                    KeyCode::Char('S') => {
                        if let Some(ref a) = state.detail_app {
                            if let Some(url) = a.screenshots.first() { show_screenshot(url); }
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => state.detail_scroll = state.detail_scroll.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => state.detail_scroll += 1,
                    KeyCode::PageUp => state.detail_scroll = state.detail_scroll.saturating_sub(10),
                    KeyCode::PageDown => state.detail_scroll += 10,
                    _ => {}
                },
                Mode::Confirm => match key.code {
                    KeyCode::Char('y') | KeyCode::Enter => {
                        let action = state.confirm_msg.take();
                        state.mode = Mode::Search;
                        let is_uninstall = action.as_deref().map_or(false, |m| m.contains("Uninstall"));
                        let app = state.detail_app.clone().or_else(|| state.results.get(state.selected_search).cloned()).or_else(|| state.installed.get(state.selected_installed).cloned());
                        if let Some(a) = app {
                            if is_uninstall { state.run_uninstall_app(&a, &cache); }
                            else { state.run_install_app(&a, &cache); }
                        }
                    }
                    KeyCode::Char('n') | KeyCode::Esc | KeyCode::Char('q') => { state.confirm_msg = None; state.mode = Mode::Search; }
                    _ => {}
                },
                Mode::Progress => match key.code {
                    KeyCode::Esc | KeyCode::Enter => { state.mode = Mode::Search; state.detail_app = None; }
                    KeyCode::Up | KeyCode::Char('k') => state.output_scroll = state.output_scroll.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => state.output_scroll += 1,
                    KeyCode::PageUp => state.output_scroll = state.output_scroll.saturating_sub(10),
                    KeyCode::PageDown => state.output_scroll += 10,
                    _ => {}
                },
                Mode::Installed => match key.code {
                    KeyCode::Esc | KeyCode::Char('s') | KeyCode::Char('q') => {
                        state.mode = Mode::Search;
                        state.installed = cache.get_installed().unwrap_or_default();
                        state.refresh_search(&cache);
                    }
                    KeyCode::Char('x') if !state.operation_in_progress => {
                        let app = state.installed.get(state.selected_installed).cloned();
                        if let Some(a) = app { state.confirm_msg = Some(format!("Uninstall {}?", a.name)); }
                    }
                    KeyCode::Char('f') => {
                        if let Some(app) = state.installed.get(state.selected_installed) {
                            let fav = cache.toggle_favorite(&app.id).unwrap_or(false);
                            if fav { state.favorites.insert(app.id.clone()); } else { state.favorites.remove(&app.id); }
                            state.status = if fav { format!("♥ {} favorited", app.name) } else { format!("♡ {} unfavorited", app.name) };
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => state.selected_installed = state.selected_installed.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => state.selected_installed = state.selected_installed.saturating_add(1).min(state.installed.len().saturating_sub(1)),
                    _ => {}
                },
                Mode::Favorites => {
                    let fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                    match key.code {
                        KeyCode::Esc | KeyCode::Char('q') => state.mode = Mode::Search,
                        KeyCode::Enter => {
                            if let Some(id) = fav_list.get(state.selected_favorite) {
                                if let Ok(Some(a)) = cache.get_app(id) {
                                    state.fetch_readme(&a);
                                    state.detail_app = Some(a); state.detail_scroll = 0; state.mode = Mode::Detail;
                                }
                            }
                        }
                        KeyCode::Up | KeyCode::Char('k') => state.selected_favorite = state.selected_favorite.saturating_sub(1),
                        KeyCode::Down | KeyCode::Char('j') => state.selected_favorite = state.selected_favorite.saturating_add(1).min(state.favorites.len().saturating_sub(1)),
                        KeyCode::Char('f') => {
                            if let Some(id) = fav_list.get(state.selected_favorite) {
                                let _ = cache.toggle_favorite(id);
                                state.favorites.remove(id);
                                state.status = "♡ removed from favorites".into();
                                state.selected_favorite = state.selected_favorite.min(state.favorites.len().saturating_sub(1));
                            }
                        }
                        _ => {}
                    }
                },
                Mode::History => match key.code {
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('h') => state.mode = Mode::Search,
                    KeyCode::Up | KeyCode::Char('k') => state.selected_history = state.selected_history.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => state.selected_history = state.selected_history.saturating_add(1).min(state.history.len().saturating_sub(1)),
                    _ => {}
                },
                Mode::Help => match key.code {
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('?') => state.mode = Mode::Search,
                    KeyCode::Right | KeyCode::Char('l') => state.help_page = 1,
                    KeyCode::Left | KeyCode::Char('h') => state.help_page = 0,
                    _ => {}
                },
            }
            // search input
            if state.mode == Mode::Search && state.input_mode == InputMode::Search {
                match key.code {
                    KeyCode::Esc => state.input_mode = InputMode::Normal,
                    KeyCode::Enter => {
                        if !state.query.is_empty() {
                            let _ = cache.add_recent_search(&state.query);
                            state.search_history.insert(0, state.query.clone());
                            state.search_history.truncate(10);
                        }
                        state.search_history_index = None;
                        state.input_mode = InputMode::Normal;
                    }
                    KeyCode::Backspace => { state.query.pop(); state.refresh_search(&cache); }
                    KeyCode::Up | KeyCode::Char('k') => {
                        if !state.search_history.is_empty() {
                            let i = state.search_history_index.unwrap_or(0).saturating_add(1).min(state.search_history.len().saturating_sub(1));
                            state.search_history_index = Some(i);
                            state.query = state.search_history[i].clone();
                            state.refresh_search(&cache);
                        }
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        if !state.search_history.is_empty() {
                            match state.search_history_index {
                                Some(0) => { state.query.clear(); state.search_history_index = None; }
                                Some(i) => { let ni = i - 1; state.search_history_index = Some(ni); state.query = state.search_history[ni].clone(); }
                                None => { state.query.clear(); }
                            }
                            state.refresh_search(&cache);
                        }
                    }
                    KeyCode::Char(c) => { if state.query.len() < MAX_SEARCH_LEN { state.query.push(c); state.refresh_search(&cache); } }
                    _ => {}
                }
            }
            // process confirm after setting it
            if state.confirm_msg.is_some() {
                if state.input_mode == InputMode::Normal {
                    state.mode = Mode::Confirm;
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    Ok(())
}

#[derive(PartialEq)]
enum Mode { Search, Detail, Confirm, Progress, Installed, Help, Favorites, History }
#[derive(PartialEq)]
enum InputMode { Normal, Search }

struct TuiState {
    provider_priority: Vec<String>,
    search_history: Vec<String>,
    search_history_index: Option<usize>,
    query: String,
    results: Vec<models::App>,
    selected_search: usize,
    selected_installed: usize,
    selected_category: usize,
    selected_favorite: usize,
    selected_history: usize,
    category: Option<String>,
    mode: Mode,
    detail_app: Option<models::App>,
    detail_scroll: usize,
    input_mode: InputMode,
    installed: Vec<models::App>,
    status: String,
    install_output: Vec<(String, bool)>,
    output_scroll: usize,
    all_categories: Vec<&'static str>,
    show_category_picker: bool,
    confirm_msg: Option<String>,
    help_page: usize,
    exit_requested: bool,
    operation_in_progress: bool,
    output_rx: Option<mpsc::Receiver<String>>,
    pending_app_id: Option<String>,
    pending_is_install: bool,
    readme_cache: std::collections::HashMap<String, String>,
    readme_rx: Option<mpsc::Receiver<(String, String)>>,
    favorites: HashSet<String>,
    history: Vec<(String, String, String, bool, String)>,
}

impl TuiState {
    fn refresh_search(&mut self, cache: &Cache) {
        self.selected_search = 0;
        self.results = if self.query.is_empty() && self.category.is_none() {
            let mut all = cache.search("", None).unwrap_or_default();
            all.sort_by(|a, b| b.rating.partial_cmp(&a.rating).unwrap_or(std::cmp::Ordering::Equal));
            all
        } else {
            cache.search(&self.query, self.category.as_deref()).unwrap_or_default()
        };
    }

    fn poll_output(&mut self, cache: &Cache) {
        let rx = match &self.output_rx { Some(rx) => rx, None => return };
        for msg in rx.try_iter() {
            if msg == "__TIMEOUT__" {
                self.install_output.push(("✗ command timed out after 5m".into(), true));
                self.status = "✗ timed out".into();
                self.output_rx = None;
                self.operation_in_progress = false;
                self.pending_app_id = None;
                return;
            }
            if msg.starts_with("__DONE__:") {
                let parts: Vec<&str> = msg.splitn(3, ':').collect();
                let ok = parts.get(1) == Some(&"true");
                let label = parts.get(2).unwrap_or(&"");
                if ok { self.install_output.push((format!("✓ {}", label), false)); self.status = format!("✓ {}", label); }
                else { self.install_output.push((format!("✗ {}", label), true)); self.status = format!("✗ {}", label); }
                if let Some(ref id) = self.pending_app_id.clone() {
                    let aname = self.results.iter().find(|a| a.id == *id).map(|a| a.name.clone()).unwrap_or_default();
                    if self.pending_is_install && ok {
                        let _ = cache.set_installed(id, Some("latest"));
                        let a = self.results.iter().find(|a| a.id == *id).cloned();
                        if let Some(ref a) = a {
                            let _ = cache.record_version(id, &a.version);
                            if !self.installed.iter().any(|x| x.id == a.id) { self.installed.push(a.clone()); }
                        }
                        let _ = cache.add_history(id, &aname, "install", true, None);
                    } else if !self.pending_is_install && ok {
                        let _ = cache.set_uninstalled(id);
                        self.installed.retain(|a| a.id != *id);
                        let _ = cache.add_history(id, &aname, "uninstall", true, None);
                    } else {
                        let _ = cache.add_history(id, &aname, if self.pending_is_install { "install" } else { "uninstall" }, false, Some(&self.status));
                    }
                }
                self.output_rx = None;
                self.operation_in_progress = false;
                self.pending_app_id = None;
                return;
            }
            self.install_output.push((msg, false));
        }
    }

    fn run_cmd_async(&mut self, label: &str, cmd: &str) {
        self.install_output.clear(); self.output_scroll = 0;
        if validate_cmd(cmd).is_err() {
            self.install_output.push(("✗ command rejected by security validator".into(), true));
            self.status = "✗ command rejected".into();
            return;
        }
        self.install_output.push((format!("$ {}", cmd), false));
        self.operation_in_progress = true;
        self.status = format!("⏳ {}...", label);
        let (tx, rx) = mpsc::channel();
        self.output_rx = Some(rx);
        let label = label.to_string();
        let cmd = cmd.to_string();
        thread::spawn(move || {
            match Command::new("bash").args(["-c", &cmd]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
                Ok(mut child) => {
                    let child_id = child.id();
                    let killer_tx = tx.clone();
                    thread::spawn(move || {
                        thread::sleep(CMD_TIMEOUT);
                        let _ = killer_tx.send("__TIMEOUT__".to_string());
                        #[cfg(windows)] { let _ = Command::new("taskkill").args(["/F", "/T", "/PID", &child_id.to_string()]).status(); }
                        #[cfg(not(windows))] { let _ = Command::new("kill").args(["-9", &child_id.to_string()]).status(); }
                    });
                    if let Some(out) = child.stdout.take() {
                        for line in BufReader::new(out).lines().flatten() { let _ = tx.send(line); }
                    }
                    if let Some(err) = child.stderr.take() {
                        for line in BufReader::new(err).lines().flatten() { let _ = tx.send(line); }
                    }
                    let ok = match child.wait() { Ok(s) if s.success() => true, _ => false };
                    let _ = tx.send(format!("__DONE__:{}:{}", ok, label));
                }
                Err(e) => {
                    let _ = tx.send(format!("✗ failed to spawn: {}", e));
                    let _ = tx.send(format!("__DONE__:false:{}", label));
                }
            }
        });
    }

    fn run_install_app(&mut self, app: &models::App, _cache: &Cache) {
        for p in providers::detect_providers(Some(&self.provider_priority)) {
            if let Some(cmd) = app.install_commands.get(p.name()) {
                self.pending_app_id = Some(app.id.clone());
                self.pending_is_install = true;
                self.run_cmd_async(&format!("{} install via {}", app.name, p.name()), cmd);
                self.mode = Mode::Progress;
                return;
            }
        }
        self.status = format!("✗ no provider for {}", app.name);
    }

    fn run_uninstall_app(&mut self, app: &models::App, _cache: &Cache) {
        for p in providers::detect_providers(Some(&self.provider_priority)) {
            if let Some(cmd) = app.install_commands.get(p.name()) {
                self.pending_app_id = Some(app.id.clone());
                self.pending_is_install = false;
                self.run_cmd_async(&format!("{} uninstall via {}", app.name, p.name()), cmd);
                self.mode = Mode::Progress;
                return;
            }
        }
        self.status = format!("✗ no provider for {}", app.name);
    }

    fn fetch_readme(&mut self, app: &models::App) {
        let url = app.repository.as_deref().unwrap_or(&app.homepage);
        if !url.starts_with("https://github.com/") { return; }
        if self.readme_cache.contains_key(&app.id) { return; }
        let (tx, rx) = mpsc::channel();
        self.readme_rx = Some(rx);
        let app_id = app.id.clone();
        let url = url.to_string();
        thread::spawn(move || {
            let path = url.trim_start_matches("https://github.com/");
            if let Some((owner, repo)) = path.split_once('/') {
                let repo = repo.trim_end_matches('/').trim_end_matches(".git");
                for branch in &["master", "main"] {
                    let raw = format!("https://raw.githubusercontent.com/{}/{}/{}/README.md", owner, repo, branch);
                    let mut last_err = None;
                    for attempt in 0..3 {
                        if attempt > 0 { thread::sleep(Duration::from_secs(1 << attempt)); }
                        match ureq::get(&raw).call() {
                            Ok(resp) => match resp.into_string() {
                                Ok(body) => { let _ = tx.send((app_id, body)); return; }
                                Err(e) => last_err = Some(e.to_string()),
                            }
                            Err(e) => last_err = Some(e.to_string()),
                        }
                    }
                    let _ = tx.send((app_id.clone(), format!("(failed to fetch README: {})", last_err.unwrap_or_default())));
                }
            }
        });
    }

    fn poll_readme(&mut self) {
        let rx = match &self.readme_rx { Some(rx) => rx, None => return };
        for (id, text) in rx.try_iter() {
            self.readme_cache.insert(id, text);
        }
    }

    fn update_all(&mut self, _cache: &Cache) {
        self.install_output.clear(); self.output_scroll = 0;
        self.status = "⏳ updating all...".to_string();
        self.operation_in_progress = true;
        let apps = self.installed.clone();
        let priority = self.provider_priority.clone();
        let (tx, rx) = mpsc::channel();
        self.output_rx = Some(rx);
        thread::spawn(move || {
            for app in apps {
                for p in providers::detect_providers(Some(&priority)) {
                    if let Some(cmd) = app.install_commands.get(p.name()) {
                        if validate_cmd(cmd).is_err() {
                            let _ = tx.send(format!("✗ {} update rejected by security validator", app.name));
                            break;
                        }
                        let _ = tx.send(format!("$ {} update via {}", app.name, p.name()));
                        match Command::new("bash").args(["-c", cmd]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
                            Ok(mut child) => {
                                let cid = child.id();
                                let _ktx = tx.clone();
                                thread::spawn(move || { thread::sleep(CMD_TIMEOUT); let _ = _ktx.send("__TIMEOUT__".to_string()); #[cfg(windows)] { let _ = Command::new("taskkill").args(["/F", "/T", "/PID", &cid.to_string()]).status(); } });

                                if let Some(out) = child.stdout.take() {
                                    for line in BufReader::new(out).lines().flatten() { let _ = tx.send(line); }
                                }
                                if let Some(err) = child.stderr.take() {
                                    for line in BufReader::new(err).lines().flatten() { let _ = tx.send(line); }
                                }
                                let _ = child.wait();
                            }
                            Err(e) => { let _ = tx.send(format!("✗ spawn failed: {}", e)); }
                        }
                        break;
                    }
                }
            }
            let _ = tx.send("__DONE__:true:all apps updated".to_string());
        });
        self.mode = Mode::Progress;
    }
}

const CMD_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_SEARCH_LEN: usize = 200;

fn validate_cmd(cmd: &str) -> Result<(), String> {
    let dangerous = [';', '|', '&', '$', '`', '\n', '\r'];
    if cmd.len() > 4096 { return Err("command too long".into()); }
    if cmd.chars().any(|c| dangerous.contains(&c)) {
        return Err("command contains shell metacharacters".into());
    }
    Ok(())
}

fn validate_path(path: &str) -> Result<(), String> {
    if path.contains("..") || path.contains('~') {
        return Err("path traversal detected".into());
    }
    if path.len() > 512 { return Err("path too long".into()); }
    Ok(())
}

fn has_advisory(name: &str) -> bool {
    models::known_advisories().iter().any(|a| name.to_lowercase().contains(&a.package.to_lowercase()))
}

fn show_screenshot(url: &str) {
    let child = Command::new("chafa").arg(url).stdout(Stdio::inherit()).stderr(Stdio::null()).spawn();
    if child.and_then(|mut c| c.wait()).is_ok() { return; }
    let child = Command::new("kitty").args(["icat", "--align=left", url]).stdout(Stdio::inherit()).stderr(Stdio::null()).spawn();
    if child.and_then(|mut c| c.wait()).is_ok() { return; }
    println!("Screenshot: {}", url);
}

fn format_rating(rating: f32) -> String {
    let r = rating.clamp(0.0, 5.0);
    let full = r.floor() as usize;
    let half = (r - full as f32) >= 0.5;
    let mut s = String::new();
    for _ in 0..full { s.push('★'); }
    if half { s.push('½'); }
    for _ in 0..(5 - full - if half { 1 } else { 0 }) { s.push('☆'); }
    s
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max { s.to_string() } else { format!("{}…", &s[..max.saturating_sub(1)]) }
}

fn render(f: &mut Frame, state: &TuiState) {
    match state.mode {
        Mode::Search => { if state.show_category_picker { render_search_category(f, state) } else { render_search(f, state) } }
        Mode::Detail => render_detail(f, state),
        Mode::Confirm => render_confirm(f, state),
        Mode::Progress => render_output(f, state),
        Mode::Installed => render_installed(f, state),
        Mode::Favorites => render_favorites(f, state),
        Mode::History => render_history(f, state),
        Mode::Help => render_help(f, state),
    }
}

fn render_search(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(1)])
        .split(f.size());

    let cat = state.category.as_deref().unwrap_or("all");
    let header = if state.input_mode == InputMode::Search {
        format!("🔍 Search: {}█", state.query)
    } else {
        format!("▶ tui-store  [{}]  {} results  {} installed  ♥{}  |  /search  i:nstall  c:ategory  f:av  h:istory  ?:help  q:quit",
            cat, state.results.len(), state.installed.len(), state.favorites.len())
    };
    f.render_widget(
        Paragraph::new(header).style(Style::default().fg(
            if state.input_mode == InputMode::Search { Color::Yellow } else { Color::Cyan }))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);

    let area = chunks[1];
    let visible = (area.height as usize).saturating_sub(2);
    let has_more = state.results.len() > visible;
    let scroll_hint = if has_more {
        let t = if state.selected_search > 0 { "↑" } else { " " };
        let b = if state.selected_search < state.results.len().saturating_sub(1) { "↓" } else { " " };
        format!(" {}{} ", t, b)
    } else { String::new() };

    let width = area.width as usize;
    let items: Vec<ListItem> = state.results.iter().enumerate().map(|(i, app)| {
        let checked = state.installed.iter().any(|a| a.id == app.id);
        let favorited = state.favorites.contains(&app.id);
        let prefix = if checked { "✓ " } else if favorited { "♥ " } else { "  " };
        let v = if app.verified { " ✅" } else { "" };
        let w = if has_advisory(&app.name) { " ⚠" } else { "" };
        let max_summary = width.saturating_sub(26);
        let content = format!("{}{}  {}  {}{}{}", prefix, app.name, format_rating(app.rating), truncate(&app.summary, max_summary), v, w);
        let style = if i == state.selected_search {
            Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else if checked { Style::default().fg(Color::Green) }
        else if favorited { Style::default().fg(Color::Magenta) }
        else { Style::default() };
        ListItem::new(Text::from(Span::styled(content, style)))
    }).collect();

    f.render_widget(
        List::new(items).block(Block::default().borders(Borders::ALL).title(format!(" Apps {} ", scroll_hint))),
        chunks[1]);

    if !state.status.is_empty() {
        f.render_widget(
            Paragraph::new(state.status.as_str()).style(Style::default().fg(
                if state.status.starts_with('✓') { Color::Green }
                else if state.status.starts_with('⏳') || state.status.starts_with('✗') { Color::Red }
                else { Color::DarkGray })),
            chunks[2]);
    }
}

fn render_search_category(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Ratio(1, 3), Constraint::Ratio(2, 3)])
        .split(f.size());

    let cat_counts: std::collections::HashMap<&str, usize> = {
        let mut m = std::collections::HashMap::new();
        for a in &state.results { for c in &a.categories { *m.entry(c.as_str()).or_default() += 1; } }
        m
    };
    let items: Vec<ListItem> = state.all_categories.iter().enumerate().map(|(i, cat)| {
        let active = state.category.as_deref() == Some(cat);
        let p = if active { "◉ " } else { "○ " };
        let count = cat_counts.get(cat).copied().unwrap_or(0);
        let style = if i == state.selected_category {
            Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else { Style::default() };
        ListItem::new(Text::from(Span::styled(format!("{}{}  ({})", p, cat, count), style)))
    }).collect();
    f.render_widget(
        List::new(items).block(Block::default().borders(Borders::ALL).title(" Categories ")),
        chunks[0]);

    let preview: Vec<ListItem> = state.results.iter().take(10).map(|app| {
        ListItem::new(Text::from(Span::styled(format!("{}  {}", app.name, format_rating(app.rating)), Style::default())))
    }).collect();
    f.render_widget(
        List::new(preview).block(Block::default().borders(Borders::ALL).title(" Preview ")),
        chunks[1]);
}

fn render_detail(f: &mut Frame, state: &TuiState) {
    let app = match &state.detail_app { Some(a) => a, None => return };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(1)])
        .split(f.size());

    let installed = state.installed.iter().any(|a| a.id == app.id);
    let has_adv = has_advisory(&app.name);
    let title = format!(" {} v{} {}  {}  {}", app.name, app.version, if app.verified { "✅" } else { "" }, if installed { "[installed]" } else { "" }, if has_adv { "⚠ VULNERABLE" } else { "" });
    f.render_widget(
        Paragraph::new(title).style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);

    let mut info = vec![
        Span::raw(format!("{}  |  {}  |  ★ {:.1} ({} reviews)\n", app.summary, app.license, app.rating, app.review_count)),
        Span::raw(format!("Author: {}  |  ", app.author)),
    ];
    if let Some(ref r) = app.repository { info.push(Span::raw(format!("Repo: {}", r))); }
    else { info.push(Span::raw(format!("Homepage: {}", app.homepage))); }
    info.push(Span::raw("\n"));
    if !app.categories.is_empty() { info.push(Span::raw(format!("Categories: {}\n", app.categories.join(", ")))); }
    if !app.keywords.is_empty() { info.push(Span::raw(format!("Tags: {}\n", app.keywords.join(", ")))); }
    if !app.platforms.is_empty() { info.push(Span::raw(format!("Platforms: {}\n", app.platforms.join(", ")))); }
    if has_adv {
        let all = models::known_advisories();
        for a in all.iter().filter(|a| app.name.to_lowercase().contains(&a.package.to_lowercase())) {
            info.push(Span::styled(format!("\n⚠ {}  [{}]  Affects: {}", a.advisory, a.severity, a.affected_versions), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)));
        }
    }
    info.push(Span::raw(format!("\n{}", app.description)));
    if let Some(readme) = state.readme_cache.get(&app.id) {
        info.push(Span::raw("\n\n── README ──\n"));
        info.push(Span::raw(readme));
    }
    if !app.screenshots.is_empty() {
        info.push(Span::styled("\n── Screenshots ── [S] to view", Style::default().fg(Color::Blue)));
    }

    f.render_widget(
        Paragraph::new(Text::from(vec![Line::from(info)]))
            .scroll((state.detail_scroll as u16, 0))
            .block(Block::default().borders(Borders::ALL).title(" Details ")),
        chunks[1]);

    let mut footer = "[Esc] Back  ".to_string();
    if installed { footer.push_str("[x] Uninstall  "); } else { footer.push_str("[i] Install  "); }
    footer.push_str("[f] Favorite  [v] Versions  ");
    if !app.screenshots.is_empty() { footer.push_str("[S] Screenshot  "); }
    footer.push_str("↑↓ PgUp PgDn scroll");
    if !state.status.is_empty() { footer.push_str(&format!("  |  {}", state.status)); }
    f.render_widget(Paragraph::new(footer).style(Style::default().fg(Color::DarkGray)), chunks[2]);
}

fn render_confirm(f: &mut Frame, state: &TuiState) {
    let msg = match &state.confirm_msg { Some(m) => m.clone(), None => return };
    let area = f.size();
    let lines = vec![
        Line::from(Span::styled(format!(" {}", msg), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Line::from(Span::raw("")),
        Line::from(Span::styled(" [y] Confirm  [n] Cancel", Style::default().fg(Color::Green))),
    ];
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Ratio(1, 3), Constraint::Length(4), Constraint::Ratio(1, 3)])
        .split(area);
    f.render_widget(
        Paragraph::new(Text::from(lines)).alignment(ratatui::layout::Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title(" Confirm ")),
        v[1]);
}

fn render_installed(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(1)])
        .split(f.size());

    f.render_widget(
        Paragraph::new("📦 Installed Apps").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);

    if state.installed.is_empty() {
        f.render_widget(
            Paragraph::new("No apps installed.").style(Style::default().fg(Color::DarkGray))
                .block(Block::default().borders(Borders::ALL).title(" Installed ")),
            chunks[1]);
    } else {
        let items: Vec<ListItem> = state.installed.iter().enumerate().map(|(i, app)| {
            let style = if i == state.selected_installed {
                Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else { Style::default().fg(Color::Green) };
            let provider = app.install_commands.keys().next().map(|s| s.as_str()).unwrap_or("?");
            ListItem::new(Text::from(Span::styled(format!("{}  {}  [{}]", app.name, format_rating(app.rating), provider), style)))
        }).collect();
        f.render_widget(
            List::new(items).block(Block::default().borders(Borders::ALL).title(" Installed ")),
            chunks[1]);
    }
    f.render_widget(Paragraph::new("[s] Search  [x] Uninstall  [f] Favorite  ↑↓ navigate").style(Style::default().fg(Color::DarkGray)), chunks[2]);
}

fn render_favorites(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(1)])
        .split(f.size());
    f.render_widget(
        Paragraph::new("♥ Favorites").style(Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);
    if state.favorites.is_empty() {
        f.render_widget(
            Paragraph::new("No favorites yet. Press f on any app to add it.").style(Style::default().fg(Color::DarkGray))
                .block(Block::default().borders(Borders::ALL).title(" Favorites ")),
            chunks[1]);
    } else {
        let fav_ids: Vec<&str> = { let mut v: Vec<&str> = state.favorites.iter().map(|s| s.as_str()).collect(); v.sort(); v };
        let items: Vec<ListItem> = fav_ids.iter().enumerate().map(|(i, id)| {
            let style = if i == state.selected_favorite {
                Style::default().fg(Color::Black).bg(Color::Magenta).add_modifier(Modifier::BOLD)
            } else { Style::default().fg(Color::Magenta) };
            ListItem::new(Text::from(Span::styled(format!("♥  {}", id), style)))
        }).collect();
        f.render_widget(List::new(items).block(Block::default().borders(Borders::ALL).title(" Favorites ")), chunks[1]);
    }
    f.render_widget(Paragraph::new("[f] Unfavorite  [Enter] View  [Esc] Back  ↑↓ navigate").style(Style::default().fg(Color::DarkGray)), chunks[2]);
}

fn render_history(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(1)])
        .split(f.size());
    f.render_widget(
        Paragraph::new("📋 Install History").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);
    if state.history.is_empty() {
        f.render_widget(
            Paragraph::new("No history yet.").style(Style::default().fg(Color::DarkGray))
                .block(Block::default().borders(Borders::ALL).title(" History ")),
            chunks[1]);
    } else {
        let items: Vec<ListItem> = state.history.iter().enumerate().map(|(i, (_, name, action, ok, time))| {
            let icon = if *ok { "✓" } else { "✗" };
            let (fg, act) = match action.as_str() {
                "install" => (Color::Green, "install"),
                "uninstall" => (Color::Red, "uninstall"),
                _ => (Color::Yellow, action.as_str()),
            };
            let style = if i == state.selected_history {
                Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else { Style::default().fg(fg) };
            let ts: &str = time.split('.').next().unwrap_or(time);
            ListItem::new(Text::from(Span::styled(format!("{} {} {}  {}", icon, act, name, ts), style)))
        }).collect();
        f.render_widget(List::new(items).block(Block::default().borders(Borders::ALL).title(" History ")), chunks[1]);
    }
    f.render_widget(Paragraph::new("[h/Esc] Back  ↑↓ navigate").style(Style::default().fg(Color::DarkGray)), chunks[2]);
}

fn render_output(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(1)])
        .split(f.size());

    let busy = if state.operation_in_progress { " ⏳" } else { "" };
    f.render_widget(
        Paragraph::new(format!("{} Output", busy)).style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);

    let lines: Vec<Line> = state.install_output.iter().map(|(t, err)| {
        let s = if *err { Style::default().fg(Color::Red) }
            else if t.starts_with('✓') { Style::default().fg(Color::Green) }
            else if t.starts_with('$') { Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD) }
            else { Style::default() };
        Line::from(Span::styled(t.clone(), s))
    }).collect();

    f.render_widget(
        Paragraph::new(Text::from(lines)).scroll((state.output_scroll as u16, 0)).wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title(" Output ")),
        chunks[1]);

    let hint = if state.operation_in_progress { " Running...  ↑↓ scroll when done" } else { "[Esc] Dismiss  ↑↓ PgUp PgDn scroll" };
    f.render_widget(Paragraph::new(hint).style(Style::default().fg(Color::DarkGray)), chunks[2]);
}

fn render_help(f: &mut Frame, state: &TuiState) {
    let area = f.size();
    let (title, lines) = if state.help_page == 0 {
            (" Search Help ", vec![
            "/          Focus search input", "g / Home   Jump to first result",
            "G / End    Jump to last result", "↑/k       Scroll up",
            "↓/j       Scroll down", "Enter     Open app detail",
            "i         Install app", "c         Filter by category",
            "f         Toggle favorite", "h         Install history",
            "s         Show installed list", "u         Update all installed",
            "?         Toggle help", "q / Esc   Quit",
            "", "→ for installed / detail / confirm help",
        ])
    } else {
            (" Installed / Detail / Favorites / History / Confirm Help ", vec![
            "--- INSTALLED ---", "s / Esc   Back to search",
            "x         Uninstall selected", "f         Toggle favorite",
            "↑/k       Navigate up", "↓/j       Navigate down", "",
            "--- DETAIL ---", "i         Install this app",
            "x         Uninstall this app", "f         Toggle favorite",
            "v         Version history / rollback", "S         Show screenshot",
            "↑/k       Scroll description", "↓/j       Scroll description",
            "PgUp/Dn   Page scroll", "Esc       Back", "",
            "--- FAVORITES ---", "f         Unfavorite", "Enter     View app",
            "Esc       Back", "",
            "--- HISTORY ---", "h / Esc   Back", "↑/k       Navigate",
            "↓/j       Navigate", "",
            "--- CONFIRM ---", "y / Enter Confirm action",
            "n / Esc   Cancel",
        ])
    };

    let styled: Vec<Line> = lines.iter().map(|line| {
        if line.starts_with("---") {
            Line::from(Span::styled(line.replace('-', "─"), Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)))
        } else if let Some((key, desc)) = line.split_once("  ").filter(|_| line.contains("  ") && !line.starts_with(' ')) {
            Line::from(vec![Span::styled(key, Style::default().fg(Color::Yellow)), Span::raw("  "), Span::styled(desc, Style::default())])
        } else { Line::from(Span::raw(line.to_string())) }
    }).collect();

    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Ratio(1, 4), Constraint::Ratio(2, 4), Constraint::Ratio(1, 4)])
        .split(area);
    f.render_widget(
        Paragraph::new(Text::from(styled)).alignment(ratatui::layout::Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title(title)),
        v[1]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rating_full_stars() {
        assert_eq!(format_rating(5.0), "★★★★★");
        assert_eq!(format_rating(0.0), "☆☆☆☆☆");
    }

    #[test]
    fn format_rating_half_star() {
        let r = format_rating(3.5);
        assert_eq!(r.chars().filter(|&c| c == '★').count(), 3);
        assert_eq!(r.chars().filter(|&c| c == '½').count(), 1);
        assert_eq!(r.chars().filter(|&c| c == '☆').count(), 1);
    }

    #[test]
    fn format_rating_rounds_down() {
        let r = format_rating(4.2);
        assert_eq!(r.chars().filter(|&c| c == '★').count(), 4);
        assert_eq!(r.chars().filter(|&c| c == '½').count(), 0);
        assert_eq!(r.chars().filter(|&c| c == '☆').count(), 1);
    }

    #[test]
    fn format_rating_clamped() {
        assert_eq!(format_rating(5.5), "★★★★★");
        assert_eq!(format_rating(-1.0), "☆☆☆☆☆");
    }

    #[test]
    fn truncate_short_string_unchanged() {
        assert_eq!(truncate("hello", 10), "hello");
    }

    #[test]
    fn truncate_long_string_adds_ellipsis() {
        let r = truncate("hello world", 5);
        assert!(r.ends_with('…'));
        assert_eq!(r.chars().count(), 5);
    }

    #[test]
    fn truncate_exact_length_no_ellipsis() {
        assert_eq!(truncate("hello", 5), "hello");
    }

    #[test]
    fn truncate_empty_string() {
        assert_eq!(truncate("", 5), "");
    }

    #[test]
    fn validate_cmd_rejects_dangerous_chars() {
        assert!(validate_cmd("ls; rm -rf /").is_err());
        assert!(validate_cmd("ls | grep foo").is_err());
        assert!(validate_cmd("$(dangerous)").is_err());
        assert!(validate_cmd("`backtick`").is_err());
    }

    #[test]
    fn validate_cmd_accepts_safe_commands() {
        assert!(validate_cmd("brew install bat").is_ok());
        assert!(validate_cmd("cargo install ripgrep").is_ok());
        assert!(validate_cmd("npm install -g tldr").is_ok());
    }

    #[test]
    fn validate_cmd_rejects_too_long() {
        let long = "a".repeat(5000);
        assert!(validate_cmd(&long).is_err());
    }

    #[test]
    fn validate_path_rejects_traversal() {
        assert!(validate_path("../etc/passwd").is_err());
        assert!(validate_path("foo/../../bar").is_err());
    }

    #[test]
    fn validate_path_accepts_normal() {
        assert!(validate_path("manifest.toml").is_ok());
        assert!(validate_path("apps/my-app.toml").is_ok());
    }

    #[test]
    fn validate_path_rejects_tilde() {
        assert!(validate_path("~/manifest.toml").is_err());
    }
}
