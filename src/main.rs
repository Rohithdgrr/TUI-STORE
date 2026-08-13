mod cache;
mod config;
mod data;
mod manifest;
mod models;
mod providers;

use cache::Cache;
use clap::{Parser, Subcommand};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap, Table, Row, Cell};
use ratatui::widgets::block::BorderType;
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
    /// Install an app — shows the exact command that will run
    Install { name: String, #[arg(long)] dry_run: bool },
    /// Uninstall an app — shows the exact command that will run
    Uninstall { name: String, #[arg(long)] dry_run: bool },
    /// Update one app or all installed apps
    Update { #[arg(long)] all: bool, name: Option<String>, #[arg(long)] dry_run: bool },
    ListInstalled,
    Publish { path: String },
    Init { name: String },
    Sync,
    /// Diagnose your environment: config, cache, and detected providers
    Doctor,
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
        Commands::Install { name, dry_run } => {
            let app = cache.get_app(&name)?.ok_or_else(|| anyhow::anyhow!("'{}' not found", name))?;
            for p in providers::detect_providers(Some(&order)) {
                if let Some(cmd) = app.install_commands.get(p.name()) {
                    validate_cmd(cmd).map_err(|e| anyhow::anyhow!("{}: command rejected: {}", app.name, e))?;
                    println!("{} {} via {}: $ {}", if dry_run { "Would install" } else { "Installing" }, app.name, p.name(), cmd);
                    if dry_run { return Ok(()); }
                    run_shell(cmd)?;
                    cache.set_installed(&app.id, Some(&app.version))?;
                    let _ = cache.record_version(&app.id, &app.version);
                    println!("✓ {} installed", app.name);
                    return Ok(());
                }
            }
            anyhow::bail!("no compatible package manager");
        }
        Commands::Uninstall { name, dry_run } => {
            let app = cache.get_app(&name)?.ok_or_else(|| anyhow::anyhow!("'{}' not found", name))?;
            for p in providers::detect_providers(Some(&order)) {
                if let Some(cmd) = app.uninstall_commands.get(p.name()) {
                    validate_cmd(cmd).map_err(|e| anyhow::anyhow!("{}: command rejected: {}", app.name, e))?;
                    println!("{} {} via {}: $ {}", if dry_run { "Would uninstall" } else { "Uninstalling" }, app.name, p.name(), cmd);
                    if dry_run { return Ok(()); }
                    run_shell(cmd)?;
                    cache.set_uninstalled(&name)?;
                    println!("✓ {} uninstalled", app.name);
                    return Ok(());
                }
            }
            // No uninstall command recorded (e.g. `go install` apps have none) —
            // fall back to the provider shim, which reports a helpful message.
            for p in providers::detect_providers(Some(&order)) {
                if let Some(cmd) = app.install_commands.get(p.name()) {
                    if p.name() == "go" {
                        println!("✗ go install has no CLI uninstall — remove the binary from $GOPATH/bin manually");
                        return Ok(());
                    }
                    if let Some(pkg) = models::derive_package_name(cmd) {
                        if dry_run {
                            println!("Would uninstall {} via {} (package: {})", app.name, p.name(), pkg);
                            return Ok(());
                        }
                        p.uninstall(pkg)?;
                        cache.set_uninstalled(&name)?;
                        println!("✓ {} uninstalled", app.name);
                        return Ok(());
                    }
                }
            }
            anyhow::bail!("no compatible package manager");
        }
        Commands::Update { all, name, dry_run } => {
            if !all && name.is_none() {
                anyhow::bail!("update requires an app name or --all");
            }
            let providers = providers::detect_providers(Some(&order));
            if all {
                let mut ok = 0;
                let mut failed = 0;
                for app in cache.get_installed()? {
                    let mut done = false;
                    for p in &providers {
                        if let Some(cmd) = app.install_commands.get(p.name()) {
                            let pkg = models::derive_package_name(cmd).unwrap_or(&app.name);
                            if dry_run {
                                println!("Would update {} via {} (package: {})", app.name, p.name(), pkg);
                            } else {
                                match p.update(pkg) {
                                    Ok(()) => { println!("✓ {} updated", app.name); ok += 1; }
                                    Err(e) => { println!("✗ {} update failed: {}", app.name, e); failed += 1; }
                                }
                            }
                            done = true;
                            break;
                        }
                    }
                    if !done && !dry_run {
                        println!("✗ {}: no compatible provider", app.name);
                        failed += 1;
                    }
                }
                if !dry_run {
                    println!("{} updated, {} failed", ok, failed);
                }
            } else if let Some(n) = name {
                let app = cache.get_app(&n)?;
                let mut done = false;
                for p in &providers {
                    if let Some(cmd) = app.as_ref().and_then(|a| a.install_commands.get(p.name())) {
                        let pkg = models::derive_package_name(cmd).unwrap_or(&n);
                        if dry_run {
                            println!("Would update {} via {} (package: {})", n, p.name(), pkg);
                        } else {
                            match p.update(pkg) {
                                Ok(()) => println!("✓ {}", n),
                                Err(e) => println!("✗ failed to update {}: {}", n, e),
                            }
                        }
                        done = true;
                        break;
                    }
                }
                if !done {
                    for p in &providers {
                        if dry_run {
                            println!("Would update {} via {}", n, p.name());
                            return Ok(());
                        }
                        match p.update(&n) {
                            Ok(()) => { println!("✓ {}", n); return Ok(()); }
                            Err(e) => println!("✗ failed to update {}: {}", n, e),
                        }
                    }
                }
            }
        }
        Commands::ListInstalled => { for app in cache.get_installed()? { println!("{}", app.name); } }
        Commands::Publish { path } => {
            validate_path(&path).map_err(|e| anyhow::anyhow!("{}", e))?;
            let v = manifest::parse(&path)?;
            // Best-effort reachability check — warn only, so publishing works offline.
            if let Err(e) = manifest::check_homepage(&v.app.homepage) {
                eprintln!("⚠ homepage not reachable: {}", e);
            }
            println!("✓ {} v{}", v.app.name, v.version);
        }
        Commands::Init { name } => {
            if name.contains('/') || name.contains('\\') || name.contains("..") {
                anyhow::bail!("invalid app name: must not contain path separators");
            }
            let f = format!("{}.toml", name); std::fs::write(&f, manifest::generate_template(&name))?; println!("✓ Created {}", f);
        }

        Commands::Sync => {
            // upsert replaces every app row (installed defaults to 0), so preserve
            // installed state — and the real version — across a CLI sync.
            let installed_ids: Vec<String> = cache.get_installed()?.into_iter().map(|a| a.id).collect();
            cache.upsert_apps(&data::seed_apps())?;
            for id in &installed_ids {
                if let Ok(Some(a)) = cache.get_app(id) {
                    let _ = cache.set_installed(id, Some(&a.version));
                }
            }
            println!("✓ {} apps", cache.app_count()?);
        }
        Commands::Doctor => {
            println!("tui-store doctor");
            println!();
            println!("Environment");
            println!("  OS:        {}", std::env::consts::OS);
            let cfg = config::config_path();
            println!("  Config:    {} ({})", cfg.display(), if cfg.exists() { "found" } else { "missing" });
            println!("  Cache DB:  {}", cache::cache_path().display());
            println!("  Catalog:   {} apps in cache ({} in seed data)", cache.app_count()?, data::seed_apps().len());
            println!();
            println!("Providers");
            for (name, available, version) in providers::doctor_report() {
                if available {
                    match version {
                        Some(v) => println!("  ✓ {:<10} {}", name, v),
                        None => println!("  ✓ {:<10} on PATH (version probe failed)", name),
                    }
                } else {
                    println!("  ✗ {:<10} not found on PATH", name);
                }
            }
            println!();
            println!("Config provider priority: {:?}", order);
        }
        Commands::Tui => {}
    }
    Ok(())
}

/// Run a validated manifest command without a shell: the command is tokenized
/// and executed directly, so no shell metacharacter can ever be interpreted.
fn run_shell(cmd: &str) -> anyhow::Result<()> {
    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    if tokens.is_empty() {
        anyhow::bail!("empty command");
    }
    let (program, prefix) = providers::resolve_program(tokens[0]);
    let status = Command::new(&program).args(&prefix).args(&tokens[1..]).status()?;
    if !status.success() {
        anyhow::bail!("command failed with exit code {:?}: {}", status.code(), cmd);
    }
    Ok(())
}

fn run_tui() -> anyhow::Result<()> {
    use crossterm::event::{self, Event, KeyCode};
    use crossterm::execute;
    use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
    use ratatui::backend::CrosstermBackend;
    use ratatui::Terminal;

    let cache = Cache::open()?;
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let installed_ids: Vec<String> = cache.get_installed().unwrap_or_default()
        .into_iter().map(|a| a.id).collect();
    cache.upsert_apps(&data::seed_apps())?;
    for id in &installed_ids {
        // upsert resets installed flags; restore them with the real version.
        if let Ok(Some(a)) = cache.get_app(id) {
            let v = a.version.clone();
            let _ = cache.set_installed(id, Some(&v));
        }
    }

    let installed = cache.get_installed().unwrap_or_default();
    let featured = cache.search("", None).unwrap_or_default();
    let tui_cfg = config::Config::load();
    let provider_priority = tui_cfg.provider_order();
    let mut categories = vec!["All Apps"];
    categories.extend_from_slice(&[
        "AI/ML", "Cloud Tools", "Creative", "Coding", "DevOps", "Editors",
        "Education", "Entertainment", "File Management", "Finance", "Fun",
        "Gaming", "Media", "Networking", "Productivity", "Security",
        "Social", "System Monitoring", "Text Processing", "Utilities", "Version Control",
    ]);
    let detected_providers: Vec<String> = providers::detect_providers(Some(&provider_priority))
        .iter().map(|p| p.name().to_string()).collect();
    cache.init_recent()?;
    let search_history = cache.get_recent_searches().unwrap_or_default();
    cache.init_favorites()?;
    cache.init_history()?;
    let favorites: HashSet<String> = cache.get_favorites().unwrap_or_default().into_iter().collect();
    let history = cache.get_history().unwrap_or_default();
    let theme_mode = if let Some(ref t) = tui_cfg.theme {
        if t.to_lowercase() == "dark" { ThemeMode::Dark } else { ThemeMode::Light }
    } else {
        ThemeMode::Light
    };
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
        selected_update: 0,
        category: None,
        mode: Mode::Home,
        detail_app: None,
        detail_scroll: 0,
        input_mode: InputMode::Normal,
        installed,
        status: String::new(),
        install_output: Vec::new(),
        output_scroll: 0,
        all_categories: categories,
        confirm_msg: None,
        exit_requested: false,
        operation_in_progress: false,
        output_rx: None,
        pending_app_id: None,
        pending_is_install: false,
        readme_cache: std::collections::HashMap::new(),
        readme_rx: None,
        favorites,
        history,
        active_tab: 0,
        previous_tab: 0,
        focus_pane: FocusPane::Middle,
        theme_mode,
        update_selected: HashSet::new(),
        providers_available: detected_providers,
    };

    // Prefetch first README on startup
    state.prefetch_tab_readme(&cache);

    loop {
        state.poll_output(&cache);
        state.poll_readme();
        terminal.draw(|f| render(f, &state))?;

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
            // Quit handler (only q quits)
            if state.input_mode == InputMode::Normal && key.code == KeyCode::Char('q') && state.mode != Mode::Confirm && state.mode != Mode::Progress {
                state.exit_requested = true;
            }

            // Confirm Mode
            if state.mode == Mode::Confirm {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Enter => {
                        let action = state.confirm_msg.take();
                        state.switch_tab_mode();
                        let is_uninstall = action.is_some_and(|m| m.contains("Uninstall"));
                        let app = match state.active_tab {
                            1 => state.results.get(state.selected_search).cloned(),
                            2 => state.installed.get(state.selected_installed).cloned(),
                            4 => {
                                let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                fav_list.sort();
                                fav_list.get(state.selected_favorite).and_then(|id| cache.get_app(id).unwrap_or(None))
                            }
                            _ => None,
                        };
                        if let Some(a) = app {
                            if is_uninstall { state.run_uninstall_app(&a, &cache); }
                            else { state.run_install_app(&a, &cache); }
                        }
                    }
                    KeyCode::Char('n') | KeyCode::Esc | KeyCode::Char('q') => {
                        state.confirm_msg = None;
                        state.switch_tab_mode();
                    }
                    _ => {}
                }
            }
            // Progress Mode (Command Output screen)
            else if state.mode == Mode::Progress {
                match key.code {
                    KeyCode::Esc | KeyCode::Enter => {
                        state.switch_tab_mode();
                    }
                    KeyCode::Up | KeyCode::Char('k') => state.output_scroll = state.output_scroll.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => state.output_scroll += 1,
                    KeyCode::PageUp => state.output_scroll = state.output_scroll.saturating_sub(10),
                    KeyCode::PageDown => state.output_scroll += 10,
                    _ => {}
                }
            }
            // Normal / Search Input Modes
            else {
                if state.input_mode == InputMode::Search {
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
                        KeyCode::Backspace => {
                            state.query.pop();
                            state.refresh_search(&cache);
                            if let Some(app) = state.results.first().cloned() {
                                state.fetch_readme(&app);
                            }
                        }
                        KeyCode::Up | KeyCode::Char('k') => {
                            if !state.search_history.is_empty() {
                                let i = state.search_history_index.unwrap_or(0).saturating_add(1).min(state.search_history.len().saturating_sub(1));
                                state.search_history_index = Some(i);
                                state.query = state.search_history[i].clone();
                                state.refresh_search(&cache);
                                if let Some(app) = state.results.first().cloned() {
                                    state.fetch_readme(&app);
                                }
                            }
                        }
                        KeyCode::Down | KeyCode::Char('j') => {
                            if !state.search_history.is_empty() {
                                match state.search_history_index {
                                    Some(0) => { state.query.clear(); state.search_history_index = None; }
                                    Some(i) => {
                                        let ni = i - 1;
                                        state.search_history_index = Some(ni);
                                        state.query = state.search_history[ni].clone();
                                    }
                                    None => { state.query.clear(); }
                                }
                                state.refresh_search(&cache);
                                if let Some(app) = state.results.first().cloned() {
                                    state.fetch_readme(&app);
                                }
                            }
                        }
                        KeyCode::Char(c) if state.query.len() < MAX_SEARCH_LEN => {
                            state.query.push(c);
                            state.refresh_search(&cache);
                            if let Some(app) = state.results.first().cloned() {
                                state.fetch_readme(&app);
                            }
                        }
                        _ => {}
                    }
                } else {
                    // Normal Input Mode
                    match key.code {
                        // Tab controls
                        KeyCode::Tab => {
                            state.active_tab = (state.active_tab + 1) % 7;
                            state.switch_tab_mode();
                            state.prefetch_tab_readme(&cache);
                        }
                        KeyCode::BackTab => {
                            state.active_tab = (state.active_tab + 6) % 7;
                            state.switch_tab_mode();
                            state.prefetch_tab_readme(&cache);
                        }
                        KeyCode::Char('1') => { state.active_tab = 0; state.switch_tab_mode(); }
                        KeyCode::Char('2') => { state.active_tab = 1; state.switch_tab_mode(); state.prefetch_tab_readme(&cache); }
                        KeyCode::Char('3') => { state.active_tab = 2; state.switch_tab_mode(); state.prefetch_tab_readme(&cache); }
                        KeyCode::Char('4') => { state.active_tab = 3; state.switch_tab_mode(); }
                        KeyCode::Char('5') => { state.active_tab = 4; state.switch_tab_mode(); }
                        KeyCode::Char('6') => { state.active_tab = 5; state.switch_tab_mode(); }
                        KeyCode::Char('7') => { state.active_tab = 6; state.switch_tab_mode(); }

                        // Theme Toggle
                        KeyCode::Char('t') => {
                            state.theme_mode = match state.theme_mode {
                                ThemeMode::Light => ThemeMode::Dark,
                                ThemeMode::Dark => ThemeMode::Light,
                            };
                        }

                        // Search command
                        KeyCode::Char('/') if state.active_tab == 1 => {
                            state.input_mode = InputMode::Search;
                            state.focus_pane = FocusPane::Middle;
                        }

                        // Pane Navigation (Left/Right)
                        KeyCode::Left | KeyCode::Char('h') => {
                            if state.active_tab == 1 {
                                match state.focus_pane {
                                    FocusPane::Middle => {
                                        state.focus_pane = FocusPane::Left;
                                    }
                                    FocusPane::Right => {
                                        state.focus_pane = FocusPane::Middle;
                                    }
                                    _ => {}
                                }
                            } else if (state.active_tab == 2 || state.active_tab == 4) && state.focus_pane == FocusPane::Right {
                                state.focus_pane = FocusPane::Left;
                            }
                        }
                        KeyCode::Right | KeyCode::Char('l') => {
                            if state.active_tab == 1 {
                                match state.focus_pane {
                                    FocusPane::Left => {
                                        state.focus_pane = FocusPane::Middle;
                                    }
                                    FocusPane::Middle => {
                                        state.focus_pane = FocusPane::Right;
                                    }
                                    _ => {}
                                }
                            } else if (state.active_tab == 2 || state.active_tab == 4) && state.focus_pane == FocusPane::Left {
                                state.focus_pane = FocusPane::Right;
                            }
                        }

                        // Up/Down Navigation based on Focused Pane
                        KeyCode::Up | KeyCode::Char('k') => {
                            match state.active_tab {
                                1 => match state.focus_pane {
                                    FocusPane::Left => {
                                        state.selected_category = state.selected_category.saturating_sub(1);
                                        let cat = state.all_categories.get(state.selected_category).copied();
                                        state.category = if state.selected_category == 0 { None } else { cat.map(|s| s.to_string()) };
                                        state.refresh_search(&cache);
                                        if let Some(app) = state.results.first().cloned() {
                                            state.fetch_readme(&app);
                                        }
                                    }
                                    FocusPane::Middle => {
                                        state.selected_search = state.selected_search.saturating_sub(1);
                                        if let Some(app) = state.results.get(state.selected_search).cloned() {
                                            state.fetch_readme(&app);
                                        }
                                        state.detail_scroll = 0;
                                    }
                                    FocusPane::Right => {
                                        state.detail_scroll = state.detail_scroll.saturating_sub(1);
                                    }
                                },
                                2 => match state.focus_pane {
                                    FocusPane::Left => {
                                        state.selected_installed = state.selected_installed.saturating_sub(1);
                                        if let Some(app) = state.installed.get(state.selected_installed).cloned() {
                                            state.fetch_readme(&app);
                                        }
                                        state.detail_scroll = 0;
                                    }
                                    FocusPane::Right => {
                                        state.detail_scroll = state.detail_scroll.saturating_sub(1);
                                    }
                                    _ => {}
                                },
                                4 => match state.focus_pane {
                                    FocusPane::Left => {
                                        state.selected_favorite = state.selected_favorite.saturating_sub(1);
                                        let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                        fav_list.sort();
                                        if let Some(id) = fav_list.get(state.selected_favorite) {
                                            if let Ok(Some(app)) = cache.get_app(id) {
                                                state.fetch_readme(&app);
                                            }
                                        }
                                        state.detail_scroll = 0;
                                    }
                                    FocusPane::Right => {
                                        state.detail_scroll = state.detail_scroll.saturating_sub(1);
                                    }
                                    _ => {}
                                },
                                3 => {
                                    state.selected_update = state.selected_update.saturating_sub(1);
                                }
                                5 => {
                                    state.selected_history = state.selected_history.saturating_sub(1);
                                }
                                _ => {}
                            }
                        }
                        KeyCode::Down | KeyCode::Char('j') => {
                            match state.active_tab {
                                1 => match state.focus_pane {
                                    FocusPane::Left => {
                                        state.selected_category = state.selected_category.saturating_add(1).min(state.all_categories.len().saturating_sub(1));
                                        let cat = state.all_categories.get(state.selected_category).copied();
                                        state.category = if state.selected_category == 0 { None } else { cat.map(|s| s.to_string()) };
                                        state.refresh_search(&cache);
                                        if let Some(app) = state.results.first().cloned() {
                                            state.fetch_readme(&app);
                                        }
                                    }
                                    FocusPane::Middle => {
                                        state.selected_search = state.selected_search.saturating_add(1).min(state.results.len().saturating_sub(1));
                                        if let Some(app) = state.results.get(state.selected_search).cloned() {
                                            state.fetch_readme(&app);
                                        }
                                        state.detail_scroll = 0;
                                    }
                                    FocusPane::Right => {
                                        state.detail_scroll = state.detail_scroll.saturating_add(1);
                                    }
                                },
                                2 => match state.focus_pane {
                                    FocusPane::Left => {
                                        state.selected_installed = state.selected_installed.saturating_add(1).min(state.installed.len().saturating_sub(1));
                                        if let Some(app) = state.installed.get(state.selected_installed).cloned() {
                                            state.fetch_readme(&app);
                                        }
                                        state.detail_scroll = 0;
                                    }
                                    FocusPane::Right => {
                                        state.detail_scroll = state.detail_scroll.saturating_add(1);
                                    }
                                    _ => {}
                                },
                                4 => match state.focus_pane {
                                    FocusPane::Left => {
                                        let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                        fav_list.sort();
                                        state.selected_favorite = state.selected_favorite.saturating_add(1).min(fav_list.len().saturating_sub(1));
                                        if let Some(id) = fav_list.get(state.selected_favorite) {
                                            if let Ok(Some(app)) = cache.get_app(id) {
                                                state.fetch_readme(&app);
                                            }
                                        }
                                        state.detail_scroll = 0;
                                    }
                                    FocusPane::Right => {
                                        state.detail_scroll = state.detail_scroll.saturating_add(1);
                                    }
                                    _ => {}
                                },
                                3 => {
                                    let count = state.installed.len();
                                    state.selected_update = state.selected_update.saturating_add(1).min(count.saturating_sub(1));
                                }
                                5 => {
                                    state.selected_history = state.selected_history.saturating_add(1).min(state.history.len().saturating_sub(1));
                                }
                                _ => {}
                            }
                        }

                        // Home / End
                        KeyCode::Home | KeyCode::Char('g') => {
                            match state.active_tab {
                                1 => if state.focus_pane == FocusPane::Middle {
                                    state.selected_search = 0;
                                    if let Some(app) = state.results.first().cloned() {
                                        state.fetch_readme(&app);
                                    }
                                    state.detail_scroll = 0;
                                }
                                2 => if state.focus_pane == FocusPane::Left {
                                    state.selected_installed = 0;
                                    if let Some(app) = state.installed.first().cloned() {
                                        state.fetch_readme(&app);
                                    }
                                    state.detail_scroll = 0;
                                }
                                4 if state.focus_pane == FocusPane::Left => {
                                    state.selected_favorite = 0;
                                    let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                    fav_list.sort();
                                    if let Some(id) = fav_list.first() {
                                        if let Ok(Some(app)) = cache.get_app(id) {
                                            state.fetch_readme(&app);
                                        }
                                    }
                                    state.detail_scroll = 0;
                                }
                                _ => {}
                            }
                        }
                        KeyCode::End | KeyCode::Char('G') => {
                            match state.active_tab {
                                1 => if state.focus_pane == FocusPane::Middle {
                                    state.selected_search = state.results.len().saturating_sub(1);
                                    if let Some(app) = state.results.get(state.selected_search).cloned() {
                                        state.fetch_readme(&app);
                                    }
                                    state.detail_scroll = 0;
                                }
                                2 => if state.focus_pane == FocusPane::Left {
                                    state.selected_installed = state.installed.len().saturating_sub(1);
                                    if let Some(app) = state.installed.get(state.selected_installed).cloned() {
                                        state.fetch_readme(&app);
                                    }
                                    state.detail_scroll = 0;
                                }
                                4 if state.focus_pane == FocusPane::Left => {
                                    let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                    fav_list.sort();
                                    state.selected_favorite = fav_list.len().saturating_sub(1);
                                    if let Some(id) = fav_list.get(state.selected_favorite) {
                                        if let Ok(Some(app)) = cache.get_app(id) {
                                            state.fetch_readme(&app);
                                        }
                                    }
                                    state.detail_scroll = 0;
                                }
                                _ => {}
                            }
                        }

                        KeyCode::PageUp => {
                            state.detail_scroll = state.detail_scroll.saturating_sub(10);
                        }
                        KeyCode::PageDown => {
                            state.detail_scroll += 10;
                        }

                        // Updates tab: Space toggles selection
                        KeyCode::Char(' ') if state.active_tab == 3 => {
                            if let Some(app) = state.installed.get(state.selected_update).cloned() {
                                if state.update_selected.contains(&app.id) {
                                    state.update_selected.remove(&app.id);
                                } else {
                                    state.update_selected.insert(app.id);
                                }
                            }
                        }

                        // App Installation / Removal
                        KeyCode::Char('i') if !state.operation_in_progress => {
                            let app = match state.active_tab {
                                1 => state.results.get(state.selected_search).cloned(),
                                2 => state.installed.get(state.selected_installed).cloned(),
                                4 => {
                                    let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                    fav_list.sort();
                                    fav_list.get(state.selected_favorite).and_then(|id| cache.get_app(id).unwrap_or(None))
                                }
                                _ => None,
                            };
                            if let Some(a) = app {
                                state.confirm_msg = Some(format!("Install {}?", a.name));
                                state.mode = Mode::Confirm;
                            }
                        }
                        KeyCode::Char('x') if !state.operation_in_progress => {
                            let app = match state.active_tab {
                                1 => state.results.get(state.selected_search).cloned(),
                                2 => state.installed.get(state.selected_installed).cloned(),
                                4 => {
                                    let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                    fav_list.sort();
                                    fav_list.get(state.selected_favorite).and_then(|id| cache.get_app(id).unwrap_or(None))
                                }
                                _ => None,
                            };
                            if let Some(a) = app {
                                if state.installed.iter().any(|x| x.id == a.id) {
                                    state.confirm_msg = Some(format!("Uninstall {}?", a.name));
                                    state.mode = Mode::Confirm;
                                }
                            }
                        }

                        // Favorites Toggle
                        KeyCode::Char('f') => {
                            let app = match state.active_tab {
                                1 => state.results.get(state.selected_search).cloned(),
                                2 => state.installed.get(state.selected_installed).cloned(),
                                4 => {
                                    let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                    fav_list.sort();
                                    fav_list.get(state.selected_favorite).and_then(|id| cache.get_app(id).unwrap_or(None))
                                }
                                _ => None,
                            };
                            if let Some(a) = app {
                                let fav = cache.toggle_favorite(&a.id).unwrap_or(false);
                                if fav {
                                    state.favorites.insert(a.id.clone());
                                } else {
                                    state.favorites.remove(&a.id);
                                }
                                state.status = if fav {
                                    format!("♥ {} favorited", a.name)
                                } else {
                                    format!("♡ {} unfavorited", a.name)
                                };
                                if state.active_tab == 4 && !fav {
                                    state.selected_favorite = state.selected_favorite.min(state.favorites.len().saturating_sub(1));
                                }
                            }
                        }

                        // Version history / rollback
                        KeyCode::Char('v') => {
                            let app = match state.active_tab {
                                1 => state.results.get(state.selected_search).cloned(),
                                2 => state.installed.get(state.selected_installed).cloned(),
                                4 => {
                                    let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                    fav_list.sort();
                                    fav_list.get(state.selected_favorite).and_then(|id| cache.get_app(id).unwrap_or(None))
                                }
                                _ => None,
                            };
                            if let Some(a) = app {
                                let v = cache.get_versions(&a.id).unwrap_or_default();
                                if v.is_empty() {
                                    state.status = "No version history for this app".into();
                                } else {
                                    let list: Vec<String> = v.iter().map(|(ver, ts)| format!("v{} ({})", ver, &ts[..10])).collect();
                                    state.status = format!("Version history: {}", list.join("  →  "));
                                }
                            }
                        }

                        // Update all
                        KeyCode::Char('u') if !state.operation_in_progress => {
                            state.update_all(&cache);
                        }

                        // Show Screenshot
                        KeyCode::Char('S') => {
                            let app = match state.active_tab {
                                1 => state.results.get(state.selected_search).cloned(),
                                2 => state.installed.get(state.selected_installed).cloned(),
                                4 => {
                                    let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                    fav_list.sort();
                                    fav_list.get(state.selected_favorite).and_then(|id| cache.get_app(id).unwrap_or(None))
                                }
                                _ => None,
                            };
                            if let Some(a) = app {
                                if let Some(url) = a.screenshots.first() {
                                    // Suspend the TUI so chafa/kitty can draw to the
                                    // real terminal without corrupting the frame.
                                    if let Err(e) = suspend_tui(&mut terminal) {
                                        state.status = format!("✗ {}", e);
                                    }
                                    show_screenshot(url);
                                    if let Err(e) = resume_tui(&mut terminal) {
                                        state.status = format!("✗ {}", e);
                                    }
                                }
                            }
                        }

                        // Detail fullscreen view (Enter)
                        KeyCode::Enter => {
                            let app = match state.active_tab {
                                1 => state.results.get(state.selected_search).cloned(),
                                2 => state.installed.get(state.selected_installed).cloned(),
                                4 => {
                                    let mut fav_list: Vec<String> = state.favorites.iter().cloned().collect();
                                    fav_list.sort();
                                    fav_list.get(state.selected_favorite).and_then(|id| cache.get_app(id).unwrap_or(None))
                                }
                                _ => None,
                            };
                            if let Some(a) = app {
                                state.previous_tab = state.active_tab;
                                state.fetch_readme(&a);
                                state.detail_app = Some(a);
                                state.detail_scroll = 0;
                                state.mode = Mode::Detail;
                            }
                        }
                        
                        // Back navigation
                        KeyCode::Esc | KeyCode::Char('s') => {
                            if state.mode == Mode::Detail {
                                state.mode = match state.previous_tab {
                                    0 => Mode::Home,
                                    1 => Mode::Browse,
                                    2 => Mode::Installed,
                                    3 => Mode::Updates,
                                    4 => Mode::Favorites,
                                    5 => Mode::History,
                                    6 => Mode::Help,
                                    _ => Mode::Browse,
                                };
                                state.active_tab = state.previous_tab;
                                state.detail_app = None;
                            } else if state.active_tab != 1 {
                                state.previous_tab = state.active_tab;
                                state.active_tab = 1;
                                state.switch_tab_mode();
                                state.prefetch_tab_readme(&cache);
                            }
                        }

                        _ => {}
                    }
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}

#[derive(PartialEq, Eq, Debug, Copy, Clone)]
enum Mode { Home, Browse, Detail, Confirm, Progress, Installed, Updates, Help, Favorites, History }

#[derive(PartialEq, Eq, Debug, Copy, Clone)]
enum InputMode { Normal, Search }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusPane {
    Left,
    Middle,
    Right,
}

struct Theme {
    bg: Color,
    fg: Color,
    border: Color,
    border_focused: Color,
    text_primary: Color,
    text_secondary: Color,
    accent: Color,
    secondary: Color,
    highlight_bg: Color,
    highlight_fg: Color,
    card_bg: Color,
    success: Color,
    warning: Color,
    danger: Color,
    muted: Color,
    favorite: Color,
}

impl Theme {
    fn get(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                bg: Color::Rgb(250, 251, 252),
                fg: Color::Rgb(36, 41, 47),
                border: Color::Rgb(215, 218, 222),
                border_focused: Color::Rgb(9, 105, 218),
                text_primary: Color::Rgb(27, 31, 36),
                text_secondary: Color::Rgb(101, 109, 118),
                accent: Color::Rgb(9, 105, 218),
                secondary: Color::Rgb(130, 80, 223),
                highlight_bg: Color::Rgb(232, 244, 253),
                highlight_fg: Color::Rgb(9, 105, 218),
                card_bg: Color::Rgb(241, 243, 246),
                success: Color::Rgb(26, 127, 55),
                warning: Color::Rgb(154, 103, 0),
                danger: Color::Rgb(209, 36, 47),
                muted: Color::Rgb(139, 148, 158),
                favorite: Color::Rgb(219, 120, 40),
            },
            ThemeMode::Dark => Self {
                bg: Color::Rgb(13, 17, 23),
                fg: Color::Rgb(220, 224, 230),
                border: Color::Rgb(48, 54, 61),
                border_focused: Color::Rgb(88, 166, 255),
                text_primary: Color::Rgb(240, 243, 246),
                text_secondary: Color::Rgb(139, 148, 158),
                accent: Color::Rgb(88, 166, 255),
                secondary: Color::Rgb(188, 140, 255),
                highlight_bg: Color::Rgb(22, 34, 52),
                highlight_fg: Color::Rgb(88, 166, 255),
                card_bg: Color::Rgb(22, 27, 34),
                success: Color::Rgb(63, 185, 80),
                warning: Color::Rgb(210, 153, 34),
                danger: Color::Rgb(248, 81, 73),
                muted: Color::Rgb(110, 118, 129),
                favorite: Color::Rgb(219, 158, 55),
            },
        }
    }
}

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
    selected_update: usize,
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
    confirm_msg: Option<String>,
    exit_requested: bool,
    operation_in_progress: bool,
    output_rx: Option<mpsc::Receiver<String>>,
    pending_app_id: Option<String>,
    pending_is_install: bool,
    readme_cache: std::collections::HashMap<String, String>,
    readme_rx: Option<mpsc::Receiver<(String, String)>>,
    favorites: HashSet<String>,
    history: Vec<cache::HistoryEntry>,
    active_tab: usize,
    previous_tab: usize,
    focus_pane: FocusPane,
    theme_mode: ThemeMode,
    update_selected: HashSet<String>,
    providers_available: Vec<String>,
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
                        let a = self.results.iter().find(|a| a.id == *id).cloned();
                        let version = a.as_ref().map(|a| a.version.clone()).unwrap_or_else(|| "unknown".to_string());
                        let _ = cache.set_installed(id, Some(&version));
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
        // No shell: tokenize the validated command and spawn it directly.
        // stdin is nulled so interactive prompts (e.g. sudo) can't hang the TUI.
        let tokens: Vec<String> = cmd.split_whitespace().map(String::from).collect();
        thread::spawn(move || {
            if tokens.is_empty() {
                let _ = tx.send("✗ empty command".to_string());
                let _ = tx.send(format!("__DONE__:false:{}", label));
                return;
            }
            let (program, prefix) = providers::resolve_program(&tokens[0]);
            match Command::new(&program)
                .args(&prefix)
                .args(&tokens[1..])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn() {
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
                        for line in BufReader::new(out).lines().map_while(Result::ok) { let _ = tx.send(line); }
                    }
                    if let Some(err) = child.stderr.take() {
                        for line in BufReader::new(err).lines().map_while(Result::ok) { let _ = tx.send(line); }
                    }
                    let ok = matches!(child.wait(), Ok(s) if s.success());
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
        // Uninstall must run the *uninstall* command — previously this reused the
        // install command, so "uninstall" re-installed the app.
        let providers = providers::detect_providers(Some(&self.provider_priority));
        for p in &providers {
            if let Some(cmd) = app.uninstall_commands.get(p.name()) {
                self.pending_app_id = Some(app.id.clone());
                self.pending_is_install = false;
                self.run_cmd_async(&format!("{} uninstall via {}", app.name, p.name()), cmd);
                self.mode = Mode::Progress;
                return;
            }
        }
        // No uninstall command recorded (e.g. `go install` apps) — report why.
        for p in &providers {
            if app.install_commands.contains_key(p.name()) {
                self.status = match p.name() {
                    "go" => "✗ go install has no CLI uninstall — remove the binary from $GOPATH/bin manually".to_string(),
                    _ => "✗ no uninstall command available for this provider".to_string(),
                };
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
            if self.readme_cache.len() >= README_CACHE_LIMIT {
                self.readme_cache.clear();
            }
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
            let mut ok = 0;
            let mut failed = 0;
            for app in apps {
                let mut done = false;
                // Run the provider's real update command (e.g. `cargo install --force`,
                // `brew upgrade`) rather than re-running the install command.
                for p in providers::detect_providers(Some(&priority)) {
                    if let Some(cmd) = app.install_commands.get(p.name()) {
                        let pkg = models::derive_package_name(cmd).unwrap_or(&app.name);
                        let _ = tx.send(format!("$ {} update via {}", app.name, p.name()));
                        match p.update(pkg) {
                            Ok(()) => { let _ = tx.send(format!("✓ {} updated", app.name)); ok += 1; }
                            Err(e) => { let _ = tx.send(format!("✗ {} update failed: {}", app.name, e)); failed += 1; }
                        }
                        done = true;
                        break;
                    }
                }
                if !done {
                    let _ = tx.send(format!("✗ {}: no compatible provider", app.name));
                    failed += 1;
                }
            }
            let label = format!("{} updated, {} failed", ok, failed);
            let _ = tx.send(format!("__DONE__:{}:{}", failed == 0, label));
        });
        self.mode = Mode::Progress;
    }

    fn switch_tab_mode(&mut self) {
        self.mode = match self.active_tab {
            0 => Mode::Home,
            1 => Mode::Browse,
            2 => Mode::Installed,
            3 => Mode::Updates,
            4 => Mode::Favorites,
            5 => Mode::History,
            6 => Mode::Help,
            _ => Mode::Browse,
        };
        self.focus_pane = FocusPane::Middle;
        self.detail_scroll = 0;
    }

    fn prefetch_tab_readme(&mut self, cache: &Cache) {
        match self.active_tab {
            0 => {
                if let Some(app) = self.results.get(self.selected_search).cloned() {
                    self.fetch_readme(&app);
                }
            }
            1 => {
                if let Some(app) = self.installed.get(self.selected_installed).cloned() {
                    self.fetch_readme(&app);
                }
            }
            2 => {
                let mut fav_list: Vec<String> = self.favorites.iter().cloned().collect();
                fav_list.sort();
                if let Some(id) = fav_list.get(self.selected_favorite) {
                    if let Ok(Some(app)) = cache.get_app(id) {
                        self.fetch_readme(&app);
                    }
                }
            }
            _ => {}
        }
    }
}

const CMD_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_SEARCH_LEN: usize = 200;
const README_CACHE_LIMIT: usize = 50;

type AppTerminal = ratatui::Terminal<ratatui::backend::CrosstermBackend<io::Stdout>>;

/// Leave raw mode + alternate screen so external programs (screenshots, editors)
/// can use the real terminal.
fn suspend_tui(terminal: &mut AppTerminal) -> anyhow::Result<()> {
    use crossterm::execute;
    use crossterm::terminal::{disable_raw_mode, LeaveAlternateScreen};
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    Ok(())
}

/// Re-enter alternate screen + raw mode and repaint.
fn resume_tui(terminal: &mut AppTerminal) -> anyhow::Result<()> {
    use crossterm::execute;
    use crossterm::terminal::{enable_raw_mode, EnterAlternateScreen};
    execute!(terminal.backend_mut(), EnterAlternateScreen)?;
    enable_raw_mode()?;
    terminal.clear()?;
    Ok(())
}

fn validate_cmd(cmd: &str) -> Result<(), String> {
    // Reject everything that could change what a command does in a shell:
    // separators, redirection, globbing, grouping, expansion, history, quotes.
    let dangerous = [
        ';', '|', '&', '$', '`', '<', '>', '*', '?', '!', '{', '}', '(', ')',
        '[', ']', '~', '#', '\'', '"', '\n', '\r',
    ];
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
    // Whole-token match so e.g. the `curl` advisory doesn't flag `curlie`.
    let tokens: std::collections::HashSet<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    models::known_advisories().iter().any(|a| tokens.contains(a.package.as_str()))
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
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let end = s.char_indices().nth(max.saturating_sub(1)).map(|(i, _)| i).unwrap_or(0);
        format!("{}…", &s[..end])
    }
}

fn render(f: &mut Frame, state: &TuiState) {
    let theme = Theme::get(state.theme_mode);
    
    f.render_widget(
        Block::default().style(Style::default().bg(theme.bg)),
        f.size(),
    );

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(f.size());

    render_header_tabs(f, state, &theme, main_chunks[0]);

    let content_area = main_chunks[1];
    
    match state.mode {
        Mode::Home => render_home_tab(f, state, &theme, content_area),
        Mode::Browse => render_browse_tab(f, state, &theme, content_area),
        Mode::Installed => render_installed_tab(f, state, &theme, content_area),
        Mode::Updates => render_updates_tab(f, state, &theme, content_area),
        Mode::Favorites => render_favorites_tab(f, state, &theme, content_area),
        Mode::History => render_history_tab(f, state, &theme, content_area),
        Mode::Help => render_help_tab(f, state, &theme, content_area),
        Mode::Detail => render_detail_screen(f, state, &theme, content_area),
        Mode::Progress => render_progress_screen(f, state, &theme, content_area),
        Mode::Confirm => {
            match state.active_tab {
                1 => render_browse_tab(f, state, &theme, content_area),
                2 => render_installed_tab(f, state, &theme, content_area),
                3 => render_updates_tab(f, state, &theme, content_area),
                4 => render_favorites_tab(f, state, &theme, content_area),
                5 => render_history_tab(f, state, &theme, content_area),
                _ => render_home_tab(f, state, &theme, content_area),
            }
            render_confirm_popup(f, state, &theme);
        }
    }

    render_status_bar(f, state, &theme, main_chunks[2]);
}

fn render_header_tabs(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let tabs = [
        "  HOME [1] ",
        "  BROWSE [2] ",
        "  INSTALLED [3] ",
        "  UPDATES [4] ",
        "  FAVORITES [5] ",
        "  HISTORY [6] ",
        "  HELP [7] ",
    ];

    let active_idx = state.active_tab;
    let mut spans = vec![Span::styled("  TUI STORE  ", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD))];
    spans.push(Span::styled(" │ ", Style::default().fg(theme.border)));

    for (i, t) in tabs.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" ", Style::default()));
        }
        if i == active_idx {
            spans.push(Span::styled(
                *t,
                Style::default()
                    .bg(theme.highlight_bg)
                    .fg(theme.highlight_fg)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(
                *t,
                Style::default().fg(theme.text_secondary),
            ));
        }
    }
    
    let line = Line::from(spans);
    let tab_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.card_bg));
        
    let main_tab_text = Paragraph::new(line)
        .block(tab_block)
        .style(Style::default().fg(theme.fg));

    f.render_widget(main_tab_text, area);
}

fn render_status_bar(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let providers: Vec<&str> = state.providers_available.iter().map(|s| s.as_str()).collect();
    let provider_str = if providers.is_empty() { "none".to_string() } else { providers.join(" | ") };
    let fav_count = state.favorites.len();
    let installed_count = state.installed.len();
    let total_count = state.results.len();
    
    let left = format!(" {} apps ", total_count);
    let center = format!(" {} installed  |  ♥ {} favorites ", installed_count, fav_count);
    let right = format!(" {} | ? help ", provider_str);
    
    let bar_width = area.width as usize;
    let padding = bar_width.saturating_sub(left.len() + center.len() + right.len());
    let left_pad = padding / 2;
    let right_pad = padding - left_pad;
    
    let text = format!("{}{}{}{}{}", 
        left,
        " ".repeat(left_pad),
        center,
        " ".repeat(right_pad),
        right,
    );
    
    let status_style = if state.status.starts_with('✓') {
        Style::default().fg(theme.success).bg(theme.card_bg).add_modifier(Modifier::BOLD)
    } else if state.status.starts_with('⏳') {
        Style::default().fg(theme.warning).bg(theme.card_bg).add_modifier(Modifier::BOLD)
    } else if state.status.starts_with('✗') {
        Style::default().fg(theme.danger).bg(theme.card_bg).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.text_secondary).bg(theme.card_bg)
    };
    
    let p = Paragraph::new(text).style(status_style);
    f.render_widget(p, area);
}

fn render_home_tab(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(10),
            Constraint::Length(1),
            Constraint::Min(8),
        ])
        .split(area);

    let title = Paragraph::new(Line::from(vec![
        Span::styled("  Welcome to ", Style::default().fg(theme.text_secondary)),
        Span::styled("TUI STORE", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
    ]));
    f.render_widget(title, chunks[0]);

    let card_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
        ])
        .split(chunks[1]);

    let cards = [
        ("Installed", format!("{}", state.installed.len()), theme.success),
        ("Favorites", format!("{}", state.favorites.len()), theme.favorite),
        ("Available", format!("{}", state.results.len()), theme.accent),
        ("Providers", format!("{}", state.providers_available.len()), theme.secondary),
    ];

    for (i, (label, value, color)) in cards.iter().enumerate() {
        let card_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.card_bg))
            .title(format!(" {} ", label));

        let card_content = Paragraph::new(Line::from(vec![
            Span::styled(
                value.clone(),
                Style::default().fg(*color).add_modifier(Modifier::BOLD),
            ),
        ]))
        .alignment(ratatui::layout::Alignment::Center)
        .block(card_block);

        f.render_widget(card_content, card_chunks[i]);
    }

    let actions_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.card_bg))
        .title(" Quick Actions ");

    let action_lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  [2] ", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled("Browse Apps", Style::default().fg(theme.text_primary)),
        ]),
        Line::from(vec![
            Span::styled("  [3] ", Style::default().fg(theme.success).add_modifier(Modifier::BOLD)),
            Span::styled("View Installed", Style::default().fg(theme.text_primary)),
        ]),
        Line::from(vec![
            Span::styled("  [4] ", Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)),
            Span::styled("Check Updates", Style::default().fg(theme.text_primary)),
        ]),
        Line::from(vec![
            Span::styled("  [/] ", Style::default().fg(theme.secondary).add_modifier(Modifier::BOLD)),
            Span::styled("Search", Style::default().fg(theme.text_primary)),
        ]),
    ];

    let actions_p = Paragraph::new(action_lines).block(actions_block);
    f.render_widget(actions_p, chunks[3]);
}

fn render_updates_tab(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let width = area.width;
    let show_right = width >= 80;

    let constraints = if show_right {
        vec![Constraint::Percentage(40), Constraint::Percentage(60)]
    } else {
        vec![Constraint::Percentage(100), Constraint::Percentage(0)]
    };

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.card_bg))
        .title(format!(" Updates — {} installed ", state.installed.len()));

    if state.installed.is_empty() {
        let p = Paragraph::new("\n\nNo apps installed.\nBrowse apps to install some!")
            .alignment(ratatui::layout::Alignment::Center)
            .style(Style::default().fg(theme.text_secondary))
            .block(block);
        f.render_widget(p, cols[0]);
    } else {
        let items: Vec<ListItem> = state.installed.iter().enumerate().map(|(i, app)| {
            let selected = i == state.selected_update;
            let checkbox = if state.update_selected.contains(&app.id) { "☑ " } else { "☐ " };
            let style = if selected {
                Style::default().bg(theme.highlight_bg).fg(theme.highlight_fg).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.text_primary)
            };
            let label = format!("  {}{}  v{}", checkbox, app.name, app.version);
            ListItem::new(Text::from(Span::styled(label, style)))
        }).collect();

        let list_widget = List::new(items).block(block).highlight_symbol("▸ ");
        f.render_widget(list_widget, cols[0]);
    }

    if show_right {
        let selected_app = state.installed.get(state.selected_update);
        let preview_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.card_bg))
            .title(" App Details ");

        if let Some(app) = selected_app {
            let mut lines = vec![
                Line::from(""),
                Line::from(Span::styled(format!("  {} v{}", app.name, app.version), Style::default().fg(theme.accent).add_modifier(Modifier::BOLD))),
                Line::from(""),
                Line::from(Span::styled(format!("  {}", app.summary), Style::default().fg(theme.text_primary))),
                Line::from(""),
                Line::from(Span::styled("  Actions:", Style::default().fg(theme.text_secondary).add_modifier(Modifier::BOLD))),
                Line::from(vec![
                    Span::styled("    [Space] ", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
                    Span::styled("Toggle selection", Style::default().fg(theme.text_primary)),
                ]),
                Line::from(vec![
                    Span::styled("    [u]     ", Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)),
                    Span::styled("Update all", Style::default().fg(theme.text_primary)),
                ]),
                Line::from(vec![
                    Span::styled("    [Enter] ", Style::default().fg(theme.success).add_modifier(Modifier::BOLD)),
                    Span::styled("View details", Style::default().fg(theme.text_primary)),
                ]),
            ];

            if !app.categories.is_empty() {
                lines.push(Line::from(""));
                lines.push(Line::from(vec![
                    Span::styled("  Category: ", Style::default().fg(theme.text_secondary)),
                    Span::styled(app.categories.join(", "), Style::default().fg(theme.text_primary)),
                ]));
            }

            let p = Paragraph::new(Text::from(lines))
                .block(preview_block)
                .wrap(Wrap { trim: false });
            f.render_widget(p, cols[1]);
        } else {
            let p = Paragraph::new("\n\nSelect an app.")
                .alignment(ratatui::layout::Alignment::Center)
                .style(Style::default().fg(theme.text_secondary))
                .block(preview_block);
            f.render_widget(p, cols[1]);
        }
    }
}

fn render_browse_tab(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let width = area.width;
    let show_left = width >= 110;
    let show_right = width >= 80;

    let constraints = if show_left && show_right {
        vec![
            Constraint::Percentage(20),
            Constraint::Percentage(40),
            Constraint::Percentage(40),
        ]
    } else if show_right {
        vec![
            Constraint::Percentage(0),
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ]
    } else {
        vec![
            Constraint::Percentage(0),
            Constraint::Percentage(100),
            Constraint::Percentage(0),
        ]
    };

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    // Left Column (Categories sidebar)
    if show_left {
        let is_left_focused = state.focus_pane == FocusPane::Left;
        let border_color = if is_left_focused { theme.border_focused } else { theme.border };
        
        let cat_counts: std::collections::HashMap<&str, usize> = {
            let mut m = std::collections::HashMap::new();
            for a in &state.results {
                for c in &a.categories {
                    *m.entry(c.as_str()).or_default() += 1;
                }
            }
            m
        };

        let items: Vec<ListItem> = state.all_categories.iter().enumerate().map(|(i, cat)| {
            let active = if i == 0 { state.category.is_none() } else { state.category.as_deref() == Some(*cat) };
            
            let icon = match *cat {
                "All Apps" => "󰘳 ",
                "DevOps" => "󰄬 ",
                "Cloud Tools" => "󰅧 ",
                "Editors" => "󰏫 ",
                "File Management" => "󰉋 ",
                "Media" => "󰕼 ",
                "Networking" => "󰖩 ",
                "Productivity" => "󰥔 ",
                "Security" => "󰦃 ",
                "System Monitoring" => "󰢮 ",
                "Text Processing" => "󰦨 ",
                "Utilities" => "󰪘 ",
                "Version Control" => "󰊢 ",
                _ => "○ ",
            };

            let count_str = if i == 0 {
                String::new()
            } else {
                let count = cat_counts.get(cat).copied().unwrap_or(0);
                format!(" ({})", count)
            };
            
            let style = if i == state.selected_category && is_left_focused {
                Style::default().bg(theme.highlight_bg).fg(theme.highlight_fg).add_modifier(Modifier::BOLD)
            } else if i == state.selected_category {
                Style::default().bg(theme.card_bg).fg(theme.text_primary).add_modifier(Modifier::BOLD)
            } else if active {
                Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.text_primary)
            };

            ListItem::new(Text::from(Span::styled(format!("{}{}{}", icon, cat, count_str), style)))
        }).collect();

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(border_color))
            .style(Style::default().bg(theme.bg))
            .title(" Categories ");
            
        let list = List::new(items).block(block);
        f.render_widget(list, cols[0]);
    }

    // Middle Column (Search bar + Results list)
    let middle_area = cols[1];
    let middle_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Search Input box
            Constraint::Min(1),    // App List
        ])
        .split(middle_area);

    let is_search_focused = state.input_mode == InputMode::Search;
    let is_middle_focused = state.focus_pane == FocusPane::Middle;
    let search_border = if is_search_focused { theme.border_focused } else { theme.border };
    
    let search_label = if is_search_focused {
        format!("   Search: {}█", state.query)
    } else if state.query.is_empty() {
        "   Search (Press '/' to type)...".to_string()
    } else {
        format!("   Search: {}", state.query)
    };

    let search_p = Paragraph::new(search_label)
        .block(Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(search_border))
            .style(Style::default().bg(theme.bg))
        )
        .style(Style::default().fg(if is_search_focused { theme.accent } else { theme.text_secondary }));
        
    f.render_widget(search_p, middle_chunks[0]);

    let list_border = if is_middle_focused && !is_search_focused { theme.border_focused } else { theme.border };
    let items: Vec<ListItem> = state.results.iter().enumerate().map(|(i, app)| {
        let is_installed = state.installed.iter().any(|a| a.id == app.id);
        let favorited = state.favorites.contains(&app.id);
        let prefix = if is_installed { "  " } else if favorited { "  " } else { "   " };
        let verify_badge = if app.verified { " 󰗠" } else { "" };
        let warning_badge = if has_advisory(&app.name) { " 󰀪" } else { "" };
        
        let max_width = middle_chunks[1].width as usize;
        let name_len = app.name.len();
        let avail_summary = max_width.saturating_sub(name_len + 25);
        let summary_text = truncate(&app.summary, avail_summary);
        
        let content = format!("{}{:<18}  {:<8}  {}{}{}", 
            prefix, 
            truncate(&app.name, 18), 
            format!("{:.1} ", app.rating), 
            summary_text,
            verify_badge, 
            warning_badge
        );

        let style = if i == state.selected_search && is_middle_focused {
            Style::default().bg(theme.highlight_bg).fg(theme.highlight_fg).add_modifier(Modifier::BOLD)
        } else if i == state.selected_search {
            Style::default().bg(theme.card_bg).fg(theme.text_primary)
        } else if is_installed {
            Style::default().fg(theme.success)
        } else if favorited {
            Style::default().fg(theme.secondary)
        } else {
            Style::default().fg(theme.text_primary)
        };

        ListItem::new(Text::from(Span::styled(content, style)))
    }).collect();

    let scroll_hint = if state.results.len() > middle_chunks[1].height.saturating_sub(2) as usize {
        let t = if state.selected_search > 0 { "↑" } else { " " };
        let b = if state.selected_search < state.results.len().saturating_sub(1) { "↓" } else { " " };
        format!(" {}{} ", t, b)
    } else {
        String::new()
    };

    let title_text = format!(" Apps{} ", scroll_hint);
    let list_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(list_border))
        .style(Style::default().bg(theme.bg))
        .title(title_text);

    let list_widget = List::new(items)
        .block(list_block)
        .highlight_symbol("▎ ");
        
    f.render_widget(list_widget, middle_chunks[1]);

    // Right Column (Preview Panel)
    if show_right {
        let is_right_focused = state.focus_pane == FocusPane::Right;
        let right_border = if is_right_focused { theme.border_focused } else { theme.border };
        
        render_preview_panel(
            f, 
            state.results.get(state.selected_search), 
            state, 
            theme, 
            cols[2], 
            right_border
        );
    }
}

fn render_preview_panel(
    f: &mut Frame,
    app: Option<&models::App>,
    state: &TuiState,
    theme: &Theme,
    area: Rect,
    border_color: Color,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(theme.bg))
        .title(" App Preview ");

    let app = match app {
        Some(a) => a,
        None => {
            let empty_text = Paragraph::new("\n\nSelect an app to view details.")
                .alignment(ratatui::layout::Alignment::Center)
                .style(Style::default().fg(theme.text_secondary))
                .block(block);
            f.render_widget(empty_text, area);
            return;
        }
    };

    let is_installed = state.installed.iter().any(|a| a.id == app.id);
    let has_adv = has_advisory(&app.name);
    let mut text_lines = Vec::new();
    
    let mut title_spans = vec![
        Span::styled(format!(" {} ", app.name), Style::default().fg(theme.text_primary).add_modifier(Modifier::BOLD)),
        Span::styled(format!("v{}  ", app.version), Style::default().fg(theme.text_secondary)),
    ];
    if app.verified {
        title_spans.push(Span::styled("󰗠 Verified ", Style::default().fg(theme.success).add_modifier(Modifier::BOLD)));
    }
    if is_installed {
        title_spans.push(Span::styled("󰄬 Installed ", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)));
    }
    if has_adv {
        title_spans.push(Span::styled("󰀪 Vulnerable ", Style::default().fg(theme.danger).add_modifier(Modifier::BOLD)));
    }
    text_lines.push(Line::from(title_spans));
    text_lines.push(Line::from(""));
    
    text_lines.push(Line::from(Span::styled(format!("  {}", app.summary), Style::default().fg(theme.text_primary))));
    text_lines.push(Line::from(""));

    let grid_style = Style::default().fg(theme.text_secondary);
    text_lines.push(Line::from(vec![
        Span::styled("  Rating:    ", grid_style),
        Span::styled(format!("{:.1}  ({} reviews)", app.rating, app.review_count), Style::default().fg(theme.text_primary)),
    ]));
    text_lines.push(Line::from(vec![
        Span::styled("  License:   ", grid_style),
        Span::styled(app.license.clone(), Style::default().fg(theme.text_primary)),
    ]));
    text_lines.push(Line::from(vec![
        Span::styled("  Author:    ", grid_style),
        Span::styled(app.author.clone(), Style::default().fg(theme.text_primary)),
    ]));
    
    let repo_str = app.repository.as_deref().unwrap_or(&app.homepage);
    text_lines.push(Line::from(vec![
        Span::styled("  Source:    ", grid_style),
        Span::styled(repo_str, Style::default().fg(theme.accent)),
    ]));
    
    if !app.categories.is_empty() {
        text_lines.push(Line::from(vec![
            Span::styled("  Category:  ", grid_style),
            Span::styled(app.categories.join(", "), Style::default().fg(theme.text_primary)),
        ]));
    }
    if !app.platforms.is_empty() {
        text_lines.push(Line::from(vec![
            Span::styled("  Platform:  ", grid_style),
            Span::styled(app.platforms.join(", "), Style::default().fg(theme.text_primary)),
        ]));
    }
    
    if has_adv {
        text_lines.push(Line::from(""));
        text_lines.push(Line::from(Span::styled("  ⚠ SECURITY ADVISORY:", Style::default().fg(theme.danger).add_modifier(Modifier::BOLD))));
        let all = models::known_advisories();
        for a in all.iter().filter(|a| app.name.to_lowercase().contains(&a.package.to_lowercase())) {
            text_lines.push(Line::from(Span::styled(
                format!("    - {} (Severity: {}) [Affects: {}]", a.advisory, a.severity, a.affected_versions),
                Style::default().fg(theme.danger)
            )));
        }
    }
    
    text_lines.push(Line::from(""));
    text_lines.push(Line::from(Span::styled("  DESCRIPTION:", Style::default().fg(theme.text_secondary).add_modifier(Modifier::BOLD))));
    
    for paragraph in app.description.split('\n') {
        text_lines.push(Line::from(format!("  {}", paragraph)));
    }
    
    if let Some(readme) = state.readme_cache.get(&app.id) {
        text_lines.push(Line::from(""));
        text_lines.push(Line::from(Span::styled("  ── README ──", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD))));
        for line in readme.split('\n') {
            text_lines.push(Line::from(format!("  {}", line)));
        }
    } else {
        text_lines.push(Line::from(""));
        text_lines.push(Line::from(Span::styled("  (Fetching README...)", Style::default().fg(theme.muted))));
    }

    if !app.screenshots.is_empty() {
        text_lines.push(Line::from(""));
        text_lines.push(Line::from(Span::styled("  󰏏 [S] View Screenshot", Style::default().fg(theme.secondary).add_modifier(Modifier::BOLD))));
    }

    let paragraph_widget = Paragraph::new(Text::from(text_lines))
        .block(block)
        .scroll((state.detail_scroll as u16, 0))
        .wrap(Wrap { trim: false });
        
    f.render_widget(paragraph_widget, area);
}

fn render_installed_tab(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let width = area.width;
    let show_right = width >= 80;

    let constraints = if show_right {
        vec![Constraint::Percentage(40), Constraint::Percentage(60)]
    } else {
        vec![Constraint::Percentage(100), Constraint::Percentage(0)]
    };

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    let is_list_focused = state.focus_pane == FocusPane::Left;
    let list_border = if is_list_focused { theme.border_focused } else { theme.border };

    if state.installed.is_empty() {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(list_border))
            .style(Style::default().bg(theme.bg))
            .title(" Installed Apps ");
            
        let p = Paragraph::new("\n\nNo apps installed.")
            .alignment(ratatui::layout::Alignment::Center)
            .style(Style::default().fg(theme.text_secondary))
            .block(block);
        f.render_widget(p, cols[0]);
    } else {
        let items: Vec<ListItem> = state.installed.iter().enumerate().map(|(i, app)| {
            let style = if i == state.selected_installed && is_list_focused {
                Style::default().bg(theme.highlight_bg).fg(theme.highlight_fg).add_modifier(Modifier::BOLD)
            } else if i == state.selected_installed {
                Style::default().bg(theme.card_bg).fg(theme.text_primary)
            } else {
                Style::default().fg(theme.success)
            };
            
            let provider = app.install_commands.keys().next().map(|s| s.as_str()).unwrap_or("?");
            let label = format!("    {}  v{}  [{}]", app.name, app.version, provider);
            ListItem::new(Text::from(Span::styled(label, style)))
        }).collect();

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(list_border))
            .style(Style::default().bg(theme.bg))
            .title(" Installed Apps ");

        let list_widget = List::new(items)
            .block(block)
            .highlight_symbol("▎ ");
            
        f.render_widget(list_widget, cols[0]);
    }

    if show_right {
        let is_right_focused = state.focus_pane == FocusPane::Right;
        let right_border = if is_right_focused { theme.border_focused } else { theme.border };
        
        render_preview_panel(
            f, 
            state.installed.get(state.selected_installed), 
            state, 
            theme, 
            cols[1], 
            right_border
        );
    }
}

fn render_favorites_tab(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let width = area.width;
    let show_right = width >= 80;

    let constraints = if show_right {
        vec![Constraint::Percentage(40), Constraint::Percentage(60)]
    } else {
        vec![Constraint::Percentage(100), Constraint::Percentage(0)]
    };

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    let is_list_focused = state.focus_pane == FocusPane::Left;
    let list_border = if is_list_focused { theme.border_focused } else { theme.border };

    let fav_list: Vec<String> = {
        let mut v: Vec<String> = state.favorites.iter().cloned().collect();
        v.sort();
        v
    };

    if fav_list.is_empty() {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(list_border))
            .style(Style::default().bg(theme.bg))
            .title(" Favorites ");
            
        let p = Paragraph::new("\n\nNo favorited apps yet.\nPress 'f' on any app to favorite.")
            .alignment(ratatui::layout::Alignment::Center)
            .style(Style::default().fg(theme.text_secondary))
            .block(block);
        f.render_widget(p, cols[0]);
    } else {
        let items: Vec<ListItem> = fav_list.iter().enumerate().map(|(i, id)| {
            let style = if i == state.selected_favorite && is_list_focused {
                Style::default().bg(theme.highlight_bg).fg(theme.highlight_fg).add_modifier(Modifier::BOLD)
            } else if i == state.selected_favorite {
                Style::default().bg(theme.card_bg).fg(theme.text_primary)
            } else {
                Style::default().fg(theme.secondary)
            };
            
            ListItem::new(Text::from(Span::styled(format!("    {}", id), style)))
        }).collect();

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(list_border))
            .style(Style::default().bg(theme.bg))
            .title(" Favorites ");

        let list_widget = List::new(items)
            .block(block)
            .highlight_symbol("▎ ");
            
        f.render_widget(list_widget, cols[0]);
    }

    if show_right {
        let is_right_focused = state.focus_pane == FocusPane::Right;
        let right_border = if is_right_focused { theme.border_focused } else { theme.border };
        
        let selected_app = if fav_list.is_empty() {
            None
        } else {
            fav_list.get(state.selected_favorite)
                .and_then(|id| state.results.iter().find(|a| a.id == *id).cloned())
        };
        
        render_preview_panel(
            f, 
            selected_app.as_ref(), 
            state, 
            theme, 
            cols[1], 
            right_border
        );
    }
}

fn render_history_tab(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg))
        .title(" Install History ");

    if state.history.is_empty() {
        let p = Paragraph::new("\n\nNo history entries yet.")
            .alignment(ratatui::layout::Alignment::Center)
            .style(Style::default().fg(theme.text_secondary))
            .block(block);
        f.render_widget(p, area);
        return;
    }

    let header_cells = vec!["Status", "Action", "App Name", "Date/Time", "Error Details"]
        .into_iter()
        .map(|h| Cell::from(Span::styled(h, Style::default().fg(theme.text_primary).add_modifier(Modifier::BOLD))));
        
    let header = Row::new(header_cells)
        .style(Style::default().bg(theme.card_bg))
        .height(1);

    let rows: Vec<Row> = state.history.iter().enumerate().map(|(i, (_, name, action, ok, time))| {
        let status_cell = if *ok {
            Cell::from(Span::styled("  󰄬  ", Style::default().fg(theme.success).add_modifier(Modifier::BOLD)))
        } else {
            Cell::from(Span::styled("  󰀪  ", Style::default().fg(theme.danger).add_modifier(Modifier::BOLD)))
        };

        let action_style = match action.as_str() {
            "install" => Style::default().fg(theme.success),
            "uninstall" => Style::default().fg(theme.danger),
            _ => Style::default().fg(theme.warning),
        };
        
        let action_cell = Cell::from(Span::styled(action.clone(), action_style));
        let name_cell = Cell::from(Span::styled(name.clone(), Style::default().fg(theme.text_primary)));
        
        let ts: &str = time.split('.').next().unwrap_or(time);
        let time_cell = Cell::from(Span::styled(ts.to_string(), Style::default().fg(theme.text_secondary)));
        
        let err_cell = Cell::from(Span::styled(
            if *ok { "".to_string() } else { "Failed".to_string() },
            Style::default().fg(theme.text_secondary)
        ));

        let row_style = if i == state.selected_history {
            Style::default().bg(theme.highlight_bg)
        } else {
            Style::default()
        };

        Row::new(vec![status_cell, action_cell, name_cell, time_cell, err_cell])
            .style(row_style)
            .height(1)
    }).collect();

    let table = Table::new(rows, [
        Constraint::Length(10), // Status
        Constraint::Length(12), // Action
        Constraint::Length(25), // App Name
        Constraint::Length(25), // Date/Time
        Constraint::Min(10),    // Error Details
    ])
    .header(header)
    .block(block)
    .column_spacing(1);

    f.render_widget(table, area);
}

fn render_help_tab(f: &mut Frame, _state: &TuiState, theme: &Theme, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg))
        .title("  Shortcuts & Documentation ");

    let help_grid = vec![
        ("󰘳 GLOBAL NAVIGATION", vec![
            ("Tab / Shift-Tab", "Cycle through tabs"),
            ("1 - 5", "Jump directly to tabs"),
            ("t", "Toggle between Light and Dark themes"),
            ("q / Esc", "Quit application"),
        ]),
        ("󰏖 SIDEBAR & PANE FOCUS", vec![
            ("h / l / Left / Right", "Move focus between left/middle/right columns"),
            ("j / k / Up / Down", "Navigate lists inside the focused column"),
            ("PageUp / PageDown", "Scroll the app preview README directly"),
        ]),
        ("󰪘 APP ACTIONS", vec![
            ("/", "Focus search input (Browse tab only)"),
            ("Enter", "Open immersive details screen for active app"),
            ("i", "Install selected app"),
            ("x", "Uninstall selected app"),
            ("f", "Toggle app in Favorites"),
            ("v", "Display version history of selected app"),
            ("u", "Update all installed applications"),
            ("S", "View screenshot (requires chafa/kitty)"),
        ]),
    ];

    let mut text_lines = Vec::new();
    text_lines.push(Line::from(""));
    text_lines.push(Line::from(Span::styled("  tui-store Keyboard Shortcuts Reference  ", Style::default().bg(theme.highlight_bg).fg(theme.highlight_fg).add_modifier(Modifier::BOLD))));
    text_lines.push(Line::from(""));

    for (section, keys) in help_grid {
        text_lines.push(Line::from(Span::styled(format!("  {}", section), Style::default().fg(theme.accent).add_modifier(Modifier::BOLD))));
        for (key, desc) in keys {
            text_lines.push(Line::from(vec![
                Span::styled(format!("    {:20}", key), Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)),
                Span::styled(format!(" -  {}", desc), Style::default().fg(theme.text_primary)),
            ]));
        }
        text_lines.push(Line::from(""));
    }

    let p = Paragraph::new(Text::from(text_lines))
        .block(block)
        .wrap(Wrap { trim: false });
        
    f.render_widget(p, area);
}

fn render_confirm_popup(f: &mut Frame, state: &TuiState, theme: &Theme) {
    let msg = match &state.confirm_msg {
        Some(m) => m,
        None => return,
    };

    let area = centered_rect(50, 20, f.size());
    
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.warning))
        .style(Style::default().bg(theme.bg))
        .title("  Confirm Action ");

    let spans = vec![
        Line::from(""),
        Line::from(Span::styled(format!("  {}", msg), Style::default().fg(theme.text_primary).add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from(vec![
            Span::styled("   [y] ", Style::default().fg(theme.success).add_modifier(Modifier::BOLD)),
            Span::styled("Confirm   ", Style::default().fg(theme.text_primary)),
            Span::styled("[n] ", Style::default().fg(theme.danger).add_modifier(Modifier::BOLD)),
            Span::styled("Cancel", Style::default().fg(theme.text_primary)),
        ]),
    ];

    let p = Paragraph::new(Text::from(spans))
        .block(block)
        .alignment(ratatui::layout::Alignment::Center);

    f.render_widget(ratatui::widgets::Clear, area);
    f.render_widget(p, area);
}

fn render_detail_screen(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let app = match &state.detail_app {
        Some(a) => a,
        None => return,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg))
        .title(format!(" 󰏖 App Details: {} ", app.name));

    let split = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(33), Constraint::Percentage(67)])
        .split(area);

    let mut left_lines = Vec::new();
    left_lines.push(Line::from(""));
    left_lines.push(Line::from(Span::styled(format!("  {} v{}", app.name, app.version), Style::default().fg(theme.accent).add_modifier(Modifier::BOLD))));
    left_lines.push(Line::from(""));
    
    let is_installed = state.installed.iter().any(|x| x.id == app.id);
    let status_text = if is_installed { "󰄬 Installed" } else { "Not installed" };
    let status_style = if is_installed { Style::default().fg(theme.success) } else { Style::default().fg(theme.muted) };
    left_lines.push(Line::from(vec![
        Span::styled("  Status:     ", Style::default().fg(theme.text_secondary)),
        Span::styled(status_text, status_style.add_modifier(Modifier::BOLD)),
    ]));
    
    left_lines.push(Line::from(vec![
        Span::styled("  Rating:     ", Style::default().fg(theme.text_secondary)),
        Span::styled(format!("{:.1} ", app.rating), Style::default().fg(theme.text_primary)),
    ]));
    
    left_lines.push(Line::from(vec![
        Span::styled("  License:    ", Style::default().fg(theme.text_secondary)),
        Span::styled(app.license.clone(), Style::default().fg(theme.text_primary)),
    ]));

    left_lines.push(Line::from(vec![
        Span::styled("  Author:     ", Style::default().fg(theme.text_secondary)),
        Span::styled(app.author.clone(), Style::default().fg(theme.text_primary)),
    ]));

    let home = &app.homepage;
    left_lines.push(Line::from(vec![
        Span::styled("  Homepage:   ", Style::default().fg(theme.text_secondary)),
        Span::styled(truncate(home, 22), Style::default().fg(theme.accent)),
    ]));

    if let Some(ref r) = app.repository {
        left_lines.push(Line::from(vec![
            Span::styled("  Repository: ", Style::default().fg(theme.text_secondary)),
            Span::styled(truncate(r, 22), Style::default().fg(theme.accent)),
        ]));
    }
    
    if !app.categories.is_empty() {
        left_lines.push(Line::from(vec![
            Span::styled("  Categories: ", Style::default().fg(theme.text_secondary)),
            Span::styled(app.categories.join(", "), Style::default().fg(theme.text_primary)),
        ]));
    }

    if !app.platforms.is_empty() {
        left_lines.push(Line::from(vec![
            Span::styled("  Platforms:  ", Style::default().fg(theme.text_secondary)),
            Span::styled(app.platforms.join(", "), Style::default().fg(theme.text_primary)),
        ]));
    }

    left_lines.push(Line::from(""));
    left_lines.push(Line::from("  ACTIONS:"));
    left_lines.push(Line::from(vec![
        Span::styled("    [i] ", Style::default().fg(theme.success).add_modifier(Modifier::BOLD)),
        Span::styled("Install app", Style::default().fg(theme.text_primary)),
    ]));
    if is_installed {
        left_lines.push(Line::from(vec![
            Span::styled("    [x] ", Style::default().fg(theme.danger).add_modifier(Modifier::BOLD)),
            Span::styled("Uninstall app", Style::default().fg(theme.text_primary)),
        ]));
    }
    left_lines.push(Line::from(vec![
        Span::styled("    [f] ", Style::default().fg(theme.secondary).add_modifier(Modifier::BOLD)),
        Span::styled("Toggle favorite", Style::default().fg(theme.text_primary)),
    ]));
    left_lines.push(Line::from(vec![
        Span::styled("    [v] ", Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)),
        Span::styled("Version history", Style::default().fg(theme.text_primary)),
    ]));
    left_lines.push(Line::from(vec![
        Span::styled("    [Esc] ", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)),
        Span::styled("Back to search", Style::default().fg(theme.text_primary)),
    ]));

    let metadata_p = Paragraph::new(Text::from(left_lines))
        .block(Block::default().borders(Borders::RIGHT).border_style(Style::default().fg(theme.border)));

    f.render_widget(metadata_p, split[0]);

    let mut readme_lines = Vec::new();
    readme_lines.push(Line::from(""));
    readme_lines.push(Line::from(Span::styled("  󰈺 README / DESCRIPTION  ", Style::default().bg(theme.highlight_bg).fg(theme.highlight_fg).add_modifier(Modifier::BOLD))));
    readme_lines.push(Line::from(""));
    
    for line in app.description.split('\n') {
        readme_lines.push(Line::from(format!("  {}", line)));
    }

    if let Some(readme) = state.readme_cache.get(&app.id) {
        readme_lines.push(Line::from(""));
        readme_lines.push(Line::from(Span::styled("  ── GITHUB README ──  ", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD))));
        readme_lines.push(Line::from(""));
        for line in readme.split('\n') {
            readme_lines.push(Line::from(format!("  {}", line)));
        }
    } else {
        readme_lines.push(Line::from(""));
        readme_lines.push(Line::from(Span::styled("  (Fetching raw README from GitHub...)", Style::default().fg(theme.muted))));
    }

    let readme_p = Paragraph::new(Text::from(readme_lines))
        .block(Block::default())
        .scroll((state.detail_scroll as u16, 0))
        .wrap(Wrap { trim: false });
        
    f.render_widget(readme_p, split[1]);
    f.render_widget(block, area);
}

fn render_progress_screen(f: &mut Frame, state: &TuiState, theme: &Theme, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg))
        .title(" 󰥔 Task Execution Logs ");

    let log_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(1),
        ])
        .split(area);

    let busy_icon = if state.operation_in_progress { "⏳  Running..." } else { "󰄬  Finished" };
    let indicator_style = if state.operation_in_progress {
        Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.success).add_modifier(Modifier::BOLD)
    };
    
    let indicator = Paragraph::new(format!("  Status: {}  |  Press [Esc] or [Enter] to return.", busy_icon))
        .block(Block::default().borders(Borders::BOTTOM).border_type(BorderType::Rounded).border_style(Style::default().fg(theme.border)))
        .style(indicator_style);
        
    f.render_widget(indicator, log_chunks[0]);

    let lines: Vec<Line> = state.install_output.iter().map(|(t, err)| {
        let style = if *err {
            Style::default().fg(theme.danger)
        } else if t.starts_with('✓') || t.starts_with('󰄬') {
            Style::default().fg(theme.success)
        } else if t.starts_with('$') {
            Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.text_primary)
        };
        Line::from(Span::styled(format!("  {}", t), style))
    }).collect();

    let output_p = Paragraph::new(Text::from(lines))
        .scroll((state.output_scroll as u16, 0))
        .wrap(Wrap { trim: false });
        
    f.render_widget(output_p, log_chunks[1]);
    f.render_widget(block, area);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    fn test_app() -> models::App {
        models::App {
            id: "bat".into(), name: "bat".into(), summary: "A cat(1) clone".into(),
            description: "A cat(1) clone with syntax highlighting.".into(),
            homepage: "https://github.com/sharkdp/bat".into(), repository: None,
            author: "sharkdp".into(), license: "MIT".into(),
            categories: vec!["Utilities".into()], keywords: vec![],
            platforms: vec!["linux".into(), "macos".into()], rating: 4.8, review_count: 100,
            verified: true, install_commands: [("brew".into(), "brew install bat".into())].into(),
            uninstall_commands: [("brew".into(), "brew uninstall bat".into())].into(),
            icon_url: None, screenshots: vec![], version: "0.24.0".into(),
        }
    }

    fn test_state() -> TuiState {
        let _cache = Cache::open_in_memory().unwrap();
        let installed = vec![test_app()];
        TuiState {
            provider_priority: vec![],
            search_history: vec![],
            search_history_index: None,
            query: String::new(),
            results: vec![test_app()],
            selected_search: 0,
            selected_installed: 0,
            selected_category: 0,
            selected_favorite: 0,
            selected_history: 0,
            selected_update: 0,
            category: None,
            mode: Mode::Home,
            detail_app: None,
            detail_scroll: 0,
            input_mode: InputMode::Normal,
            installed,
            status: "✓ ready".to_string(),
            install_output: Vec::new(),
            output_scroll: 0,
            all_categories: vec!["All Apps", "Utilities"],
            confirm_msg: None,
            exit_requested: false,
            operation_in_progress: false,
            output_rx: None,
            pending_app_id: None,
            pending_is_install: false,
            readme_cache: std::collections::HashMap::new(),
            readme_rx: None,
            favorites: HashSet::new(),
            history: Vec::new(),
            active_tab: 1,
            previous_tab: 1,
            focus_pane: FocusPane::Middle,
            theme_mode: ThemeMode::Light,
            update_selected: HashSet::new(),
            providers_available: vec!["brew".into()],
        }
    }

    #[test]
    fn render_browse_tab_does_not_panic() {
        let state = test_state();
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn render_browse_shows_seeded_app_names() {
        let cache = Cache::open_in_memory().unwrap();
        cache.upsert_apps(&data::seed_apps()).unwrap();
        let apps = cache.search("", None).unwrap();
        let state = TuiState {
            provider_priority: vec![],
            search_history: vec![],
            search_history_index: None,
            query: String::new(),
            results: apps,
            selected_search: 0,
            selected_installed: 0,
            selected_category: 0,
            selected_favorite: 0,
            selected_history: 0,
            selected_update: 0,
            category: None,
            mode: Mode::Browse,
            detail_app: None,
            detail_scroll: 0,
            input_mode: InputMode::Normal,
            installed: vec![],
            status: "✓ ready".to_string(),
            install_output: Vec::new(),
            output_scroll: 0,
            all_categories: vec!["All Apps", "Utilities"],
            confirm_msg: None,
            exit_requested: false,
            operation_in_progress: false,
            output_rx: None,
            pending_app_id: None,
            pending_is_install: false,
            readme_cache: std::collections::HashMap::new(),
            readme_rx: None,
            favorites: HashSet::new(),
            history: Vec::new(),
            active_tab: 1,
            previous_tab: 1,
            focus_pane: FocusPane::Middle,
            theme_mode: ThemeMode::Light,
            update_selected: HashSet::new(),
            providers_available: vec!["brew".into()],
        };
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
        let buf = terminal.backend().buffer();
        let rendered: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(rendered.contains("bat"), "expected 'bat' in rendered output");
        assert!(rendered.contains("ripgrep"), "expected 'ripgrep' in rendered output");
    }

    #[test]
    fn render_installed_tab_does_not_panic() {
        let mut state = test_state();
        state.active_tab = 2;
        state.switch_tab_mode();
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn render_favorites_tab_does_not_panic() {
        let mut state = test_state();
        state.active_tab = 4;
        state.switch_tab_mode();
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn render_history_tab_does_not_panic() {
        let mut state = test_state();
        state.active_tab = 5;
        state.switch_tab_mode();
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn render_detail_screen_does_not_panic() {
        let mut state = test_state();
        state.mode = Mode::Detail;
        state.detail_app = Some(test_app());
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn render_confirm_popup_does_not_panic() {
        let mut state = test_state();
        state.mode = Mode::Confirm;
        state.confirm_msg = Some("Install bat?".into());
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn render_progress_screen_does_not_panic() {
        let mut state = test_state();
        state.mode = Mode::Progress;
        state.install_output.push(("$ brew install bat".into(), false));
        state.install_output.push(("✓ success".into(), false));
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn render_help_tab_does_not_panic() {
        let mut state = test_state();
        state.active_tab = 6;
        state.switch_tab_mode();
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn state_switch_tab_mode_sets_correct_mode() {
        let mut s = test_state();
        s.active_tab = 0; s.switch_tab_mode(); assert_eq!(s.mode, Mode::Home);
        s.active_tab = 1; s.switch_tab_mode(); assert_eq!(s.mode, Mode::Browse);
        s.active_tab = 2; s.switch_tab_mode(); assert_eq!(s.mode, Mode::Installed);
        s.active_tab = 3; s.switch_tab_mode(); assert_eq!(s.mode, Mode::Updates);
        s.active_tab = 4; s.switch_tab_mode(); assert_eq!(s.mode, Mode::Favorites);
        s.active_tab = 5; s.switch_tab_mode(); assert_eq!(s.mode, Mode::History);
        s.active_tab = 6; s.switch_tab_mode(); assert_eq!(s.mode, Mode::Help);
    }

    #[test]
    fn state_switch_tab_resets_focus_and_scroll() {
        let mut s = test_state();
        s.detail_scroll = 99;
        s.focus_pane = FocusPane::Right;
        s.switch_tab_mode();
        assert_eq!(s.detail_scroll, 0);
        assert_eq!(s.focus_pane, FocusPane::Middle);
    }

    #[test]
    fn state_theme_toggle_cycles() {
        let mut s = test_state();
        assert_eq!(s.theme_mode, ThemeMode::Light);
        s.theme_mode = ThemeMode::Dark;
        assert_eq!(s.theme_mode, ThemeMode::Dark);
    }

    #[test]
    fn theme_colors_dark_are_different_from_light() {
        let light = Theme::get(ThemeMode::Light);
        let dark = Theme::get(ThemeMode::Dark);
        assert_ne!(light.bg, dark.bg);
        assert_ne!(light.fg, dark.fg);
    }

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
        assert!(validate_cmd("sudo apt-get install -y htop").is_ok());
    }

    #[test]
    fn validate_cmd_rejects_redirection_and_globbing() {
        assert!(validate_cmd("brew install foo > ~/.bashrc").is_err());
        assert!(validate_cmd("brew install foo < /etc/passwd").is_err());
        assert!(validate_cmd("cargo install foo*").is_err());
        assert!(validate_cmd("echo foo?bar").is_err());
        assert!(validate_cmd("echo ${HOME}").is_err());
        assert!(validate_cmd("echo (foo)").is_err());
    }

    #[test]
    fn advisory_matches_whole_tokens_only() {
        assert!(has_advisory("curl"));
        assert!(!has_advisory("curlie"));
        assert!(!has_advisory("curlX"));
        assert!(!has_advisory("Log4Shell-theme"));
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

    #[test]
    fn render_home_tab_does_not_panic() {
        let state = test_state();
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn render_updates_tab_does_not_panic() {
        let mut state = test_state();
        state.active_tab = 3;
        state.switch_tab_mode();
        let backend = TestBackend::new(120, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
    }

    #[test]
    fn back_navigation_saves_previous_tab() {
        let mut s = test_state();
        s.active_tab = 2;
        s.previous_tab = 2;
        s.mode = Mode::Detail;
        s.detail_app = Some(test_app());
        s.active_tab = 1;
        s.switch_tab_mode();
        assert_eq!(s.mode, Mode::Browse);
    }

    #[test]
    fn updates_toggle_adds_and_removes() {
        let mut s = test_state();
        let app = test_app();
        s.installed = vec![app.clone()];
        assert!(s.update_selected.is_empty());
        s.update_selected.insert(app.id.clone());
        assert!(s.update_selected.contains("bat"));
        s.update_selected.remove(&app.id);
        assert!(s.update_selected.is_empty());
    }
}
