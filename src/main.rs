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
use std::io;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

#[derive(Parser)]
#[command(name = "tui-store", about = "A keyboard-first marketplace for CLI/TUI apps")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Launch the TUI (default)
    Tui,
    /// Search for apps
    Search {
        query: String,
        #[arg(short, long)]
        category: Option<String>,
    },
    /// Install an app
    Install { name: String },
    /// Uninstall an app
    Uninstall { name: String },
    /// Update apps
    Update {
        #[arg(long)]
        all: bool,
        name: Option<String>,
    },
    /// List installed apps
    ListInstalled,
    /// Publish an app manifest
    Publish { path: String },
    /// Initialize a manifest template
    Init { name: String },
    /// Sync local cache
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
    match cmd {
        Commands::Search { query, category } => {
            let results = cache.search(&query, category.as_deref())?;
            if results.is_empty() {
                println!("No apps found for '{}'", query);
            } else {
                for app in &results {
                    println!("{}  {}  {}  {}", app.name, format_rating(app.rating), app.summary, app.license);
                }
            }
        }
        Commands::Install { name } => {
            let app = cache.get_app(&name)?
                .ok_or_else(|| anyhow::anyhow!("app '{}' not found in catalog", name))?;
            let providers = providers::detect_providers();
            for provider in &providers {
                if let Some(cmd) = app.install_commands.get(provider.name()) {
                    println!("Installing {} via {}...", app.name, provider.name());
                    provider.install(&cmd)?;
                    cache.set_installed(&app.id, Some("latest"))?;
                    println!("✓ {} installed", app.name);
                    return Ok(());
                }
            }
            anyhow::bail!("no compatible package manager found for {}", app.name);
        }
        Commands::Uninstall { name } => {
            let providers = providers::detect_providers();
            for provider in &providers {
                let installed = provider.list_installed()?;
                if installed.iter().any(|i| i == &name) {
                    provider.uninstall(&name)?;
                    cache.set_uninstalled(&name)?;
                    println!("✓ {} uninstalled", name);
                    return Ok(());
                }
            }
            println!("'{}' not found in any package manager", name);
        }
        Commands::Update { all, name } => {
            let providers = providers::detect_providers();
            if all {
                for app in cache.get_installed()? {
                    for provider in &providers {
                        if let Some(cmd) = app.install_commands.get(provider.name()) {
                            print!("Updating {}... ", app.name);
                            if provider.update(cmd).is_ok() { println!("✓"); }
                            else { println!("✗"); }
                            break;
                        }
                    }
                }
            } else if let Some(name) = name {
                for provider in &providers {
                    if provider.update(&name).is_ok() {
                        println!("✓ {} updated", name);
                        return Ok(());
                    }
                }
                println!("Could not update '{}'", name);
            }
        }
        Commands::ListInstalled => {
            let installed = cache.get_installed()?;
            if installed.is_empty() { println!("No apps installed via tui-store"); }
            else { for app in &installed { println!("{}", app.name); } }
        }
        Commands::Publish { path } => {
            let v = manifest::parse(&path)?;
            println!("✓ Manifest valid: {} v{}", v.app.name, v.version);
            println!("  Categories: {:?}", v.app.categories);
            println!("  Platforms: {:?}", v.app.platforms);
        }
        Commands::Init { name } => {
            let f = format!("{}.toml", name);
            std::fs::write(&f, &manifest::generate_template(&name))?;
            println!("✓ Created {}", f);
        }
        Commands::Sync => {
            let apps = data::seed_apps();
            cache.upsert_apps(&apps)?;
            println!("✓ Cache synced ({} apps)", cache.app_count()?);
        }
        Commands::Tui => {}
    }
    Ok(())
}

fn run_tui() -> anyhow::Result<()> {
    use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode};
    use crossterm::execute;
    use crossterm::terminal::{
        disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
    };
    use ratatui::backend::CrosstermBackend;
    use ratatui::Terminal;

    let cache = Cache::open()?;
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    if cache.app_count()? == 0 {
        cache.upsert_apps(&data::seed_apps())?;
    }

    let installed = cache.get_installed().unwrap_or_default();
    let featured = cache.search("", None).unwrap_or_default();
    let categories = vec![
        "Cloud Tools", "DevOps", "Editors", "File Management",
        "Media", "Networking", "Productivity", "Security",
        "System Monitoring", "Text Processing", "Utilities", "Version Control",
    ];

    let mut state = TuiState {
        query: String::new(),
        results: featured,
        selected: 0,
        category: None,
        mode: Mode::Search,
        detail_app: None,
        input_mode: InputMode::Normal,
        installed,
        status: "✓ 47 apps loaded — press [/] to search".to_string(),
        install_output: Vec::new(),
        all_categories: categories,
        category_selected: 0,
        show_category_picker: false,
    };

    loop {
        terminal.draw(|f| render(f, &mut state))?;

        if let Event::Key(key) = event::read()? {
            match state.mode {
                Mode::Search => {
                    if state.show_category_picker {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('C') => state.show_category_picker = false,
                            KeyCode::Up | KeyCode::Char('k') => {
                                state.category_selected = state.category_selected.saturating_sub(1);
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                let max = state.all_categories.len().saturating_sub(1);
                                state.category_selected = state.category_selected.saturating_add(1).min(max);
                            }
                            KeyCode::Enter => {
                                let cat = state.all_categories.get(state.category_selected).copied();
                                state.category = cat.map(|s| s.to_string());
                                state.show_category_picker = false;
                                state.refresh_search(&cache);
                            }
                            _ => {}
                        }
                    } else {
                        match key.code {
                            KeyCode::Esc => break,
                            KeyCode::Char('/') => state.input_mode = InputMode::Search,
                            KeyCode::Char('q') => break,
                            KeyCode::Char('I') => state.mode = Mode::Installed,
                            KeyCode::Char('C') => state.show_category_picker = true,
                            KeyCode::Enter => {
                                let app = state.results.get(state.selected).cloned();
                                if let Some(a) = app { state.detail_app = Some(a); state.mode = Mode::Detail; }
                            }
                            KeyCode::Up | KeyCode::Char('k') => state.selected = state.selected.saturating_sub(1),
                            KeyCode::Down | KeyCode::Char('j') => {
                                let max = state.results.len().saturating_sub(1);
                                state.selected = state.selected.saturating_add(1).min(max);
                            }
                            KeyCode::Char('i') => {
                                let app = state.results.get(state.selected).cloned();
                                if let Some(a) = app { state.install_app(&a, &cache); }
                            }
                            KeyCode::Char('U') => { state.update_all(&cache); }
                            _ => {}
                        }
                    }
                }
                Mode::Detail => match key.code {
                    KeyCode::Esc | KeyCode::Backspace => { state.mode = Mode::Search; state.detail_app = None; }
                    KeyCode::Char('i') => {
                        let app = state.detail_app.clone();
                        if let Some(a) = app { state.install_app(&a, &cache); }
                    }
                    KeyCode::Char('x') => {
                        let app = state.detail_app.clone();
                        if let Some(a) = app { state.uninstall_app(&a, &cache); }
                    }
                    _ => {}
                },
                Mode::Progress => match key.code {
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Backspace => {
                        state.mode = Mode::Search;
                        state.detail_app = None;
                    }
                    _ => {}
                },
                Mode::Installed => match key.code {
                    KeyCode::Esc | KeyCode::Char('I') | KeyCode::Char('q') => {
                        state.mode = Mode::Search;
                        state.installed = cache.get_installed().unwrap_or_default();
                        state.refresh_search(&cache);
                    }
                    KeyCode::Char('x') => {
                        let app = state.results.get(state.selected).cloned();
                        if let Some(a) = app { state.uninstall_app(&a, &cache); }
                    }
                    KeyCode::Up | KeyCode::Char('k') => state.selected = state.selected.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => {
                        let max = state.results.len().saturating_sub(1);
                        state.selected = state.selected.saturating_add(1).min(max);
                    }
                    _ => {}
                },
            }
            if state.mode == Mode::Search && state.input_mode == InputMode::Search {
                match key.code {
                    KeyCode::Esc | KeyCode::Enter => state.input_mode = InputMode::Normal,
                    KeyCode::Backspace => { state.query.pop(); state.refresh_search(&cache); }
                    KeyCode::Char(c) => { state.query.push(c); state.refresh_search(&cache); }
                    _ => {}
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
enum Mode { Search, Detail, Progress, Installed }

#[derive(PartialEq)]
enum InputMode { Normal, Search }

struct TuiState {
    query: String,
    results: Vec<models::App>,
    selected: usize,
    category: Option<String>,
    mode: Mode,
    detail_app: Option<models::App>,
    input_mode: InputMode,
    installed: Vec<models::App>,
    status: String,
    install_output: Vec<(String, bool)>, // (line, is_stderr)
    all_categories: Vec<&'static str>,
    category_selected: usize,
    show_category_picker: bool,
}

impl TuiState {
    fn refresh_search(&mut self, cache: &Cache) {
        self.selected = 0;
        if self.query.is_empty() && self.category.is_none() {
            let mut all = cache.search("", None).unwrap_or_default();
            all.sort_by(|a, b| b.rating.partial_cmp(&a.rating).unwrap_or(std::cmp::Ordering::Equal));
            self.results = all;
        } else {
            self.results = cache.search(&self.query, self.category.as_deref()).unwrap_or_default();
        }
    }

    fn run_command(&mut self, label: &str, cmd: &str) -> bool {
        self.install_output.clear();
        self.install_output.push((format!("$ {}", cmd), false));

        match Command::new("bash")
            .args(["-c", cmd])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(mut child) => {
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();

                if let Some(out) = stdout {
                    for line in BufReader::new(out).lines().flatten() {
                        self.install_output.push((line, false));
                    }
                }
                if let Some(err) = stderr {
                    for line in BufReader::new(err).lines().flatten() {
                        self.install_output.push((line, true));
                    }
                }

                match child.wait() {
                    Ok(status) if status.success() => {
                        self.install_output.push((format!("✓ {} succeeded", label), false));
                        true
                    }
                    Ok(status) => {
                        self.install_output.push((
                            format!("✗ {} failed with exit code {:?}", label, status.code()), true
                        ));
                        false
                    }
                    Err(e) => {
                        self.install_output.push((format!("✗ {}", e), true));
                        false
                    }
                }
            }
            Err(e) => {
                self.install_output.push((format!("✗ failed to spawn: {}", e), true));
                false
            }
        }
    }

    fn install_app(&mut self, app: &models::App, cache: &Cache) {
        let providers = providers::detect_providers();
        for provider in &providers {
            if let Some(cmd) = app.install_commands.get(provider.name()) {
                self.install_output.clear();
                let ok = self.run_command(&format!("{} install via {}", app.name, provider.name()), cmd);
                if ok {
                    let _ = cache.set_installed(&app.id, Some("latest"));
                    if !self.installed.iter().any(|a| a.id == app.id) {
                        self.installed.push(app.clone());
                    }
                    self.status = format!("✓ {} installed via {}", app.name, provider.name());
                } else {
                    self.status = format!("✗ {} install failed", app.name);
                }
                self.mode = Mode::Progress;
                return;
            }
        }
        self.status = format!("✗ no compatible provider for {}", app.name);
    }

    fn uninstall_app(&mut self, app: &models::App, cache: &Cache) {
        let providers = providers::detect_providers();
        for provider in &providers {
            if let Some(cmd) = app.install_commands.get(provider.name()) {
                self.install_output.clear();
                let ok = self.run_command(&format!("{} uninstall via {}", app.name, provider.name()), cmd);
                if ok {
                    let _ = cache.set_uninstalled(&app.id);
                    self.installed.retain(|a| a.id != app.id);
                    self.status = format!("✓ {} uninstalled", app.name);
                } else {
                    self.status = format!("✗ {} uninstall failed", app.name);
                }
                self.mode = Mode::Progress;
                return;
            }
        }
        self.status = format!("✗ no compatible provider for {}", app.name);
    }

    fn update_all(&mut self, _cache: &Cache) {
        let providers = providers::detect_providers();
        let installed = self.installed.clone();
        self.install_output.clear();
        for app in &installed {
            for provider in &providers {
                if let Some(cmd) = app.install_commands.get(provider.name()) {
                    self.run_command(&format!("{} update via {}", app.name, provider.name()), cmd);
                    break;
                }
            }
        }
        self.mode = Mode::Progress;
        self.status = "✓ batch update complete".to_string();
    }
}

fn format_rating(rating: f32) -> String {
    let full = rating.floor() as usize;
    let half = (rating - full as f32) >= 0.5;
    let mut s = String::new();
    for _ in 0..full { s.push('★'); }
    if half { s.push('½'); }
    for _ in 0..(5 - full - if half { 1 } else { 0 }) { s.push('☆'); }
    s
}

fn render(f: &mut Frame, state: &TuiState) {
    match state.mode {
        Mode::Search => {
            if state.show_category_picker {
                render_search_with_category(f, state);
            } else {
                render_search(f, state);
            }
        }
        Mode::Detail => render_detail(f, state),
        Mode::Progress => render_output(f, state),
        Mode::Installed => render_installed(f, state),
    }
}

fn render_search(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(3)])
        .split(f.size());

    let cat = state.category.as_deref().unwrap_or("All");
    let header = if state.input_mode == InputMode::Search {
        format!("🔍 Search: {}█", state.query)
    } else {
        format!("▶ TUI Store  |  {}  |  Apps: {}  Installed: {}  |  [/] Search  [I]nstalled  [C]ategory  [q] Quit",
            cat, state.results.len(), state.installed.len())
    };
    f.render_widget(
        Paragraph::new(header).style(Style::default().fg(Color::Cyan))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);

    let items: Vec<ListItem> = state.results.iter().enumerate().map(|(i, app)| {
        let installed = state.installed.iter().any(|a| a.id == app.id);
        let prefix = if installed { "✓ " } else { "  " };
        let verified = if app.verified { " ✅" } else { "" };
        let content = format!("{}{}  {}  {}{}", prefix, app.name, format_rating(app.rating), app.summary, verified);
        let style = if i == state.selected {
            Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else { Style::default() };
        ListItem::new(Text::from(Span::styled(content, style)))
    }).collect();

    f.render_widget(
        List::new(items).block(Block::default().borders(Borders::ALL).title(" Apps ")),
        chunks[1]);

    let status = Paragraph::new(state.status.as_str())
        .style(Style::default().fg(
            if state.status.starts_with('✓') { Color::Green }
            else if state.status.starts_with('✗') { Color::Red }
            else { Color::DarkGray }))
        .block(Block::default().borders(Borders::ALL).title(" Status "));
    f.render_widget(status, chunks[2]);
}

fn render_search_with_category(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Ratio(1, 3), Constraint::Ratio(2, 3)])
        .split(f.size());

    let items: Vec<ListItem> = state.all_categories.iter().enumerate().map(|(i, cat)| {
        let is_selected = state.category.as_deref() == Some(cat);
        let prefix = if is_selected { "◉ " } else { "○ " };
        let content = format!("{}{}", prefix, cat);
        let style = if i == state.category_selected {
            Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else { Style::default() };
        ListItem::new(Text::from(Span::styled(content, style)))
    }).collect();

    f.render_widget(
        List::new(items).block(Block::default().borders(Borders::ALL).title(" Categories ")),
        chunks[0]);

    let preview: Vec<ListItem> = state.results.iter().take(10).map(|app| {
        let content = format!("{}  {}", app.name, format_rating(app.rating));
        ListItem::new(Text::from(Span::styled(content, Style::default())))
    }).collect();

    f.render_widget(
        List::new(preview).block(Block::default().borders(Borders::ALL).title(" Preview ")),
        chunks[1]);
}

fn render_detail(f: &mut Frame, state: &TuiState) {
    let app = match &state.detail_app { Some(a) => a, None => return };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(3)])
        .split(f.size());

    let installed = state.installed.iter().any(|a| a.id == app.id);
    let title = format!(" {} {} ", app.name, if app.verified { "✅" } else { "" });
    f.render_widget(
        Paragraph::new(title).style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);

    let mut info = vec![
        Span::raw(format!("Summary: {}\n", app.summary)),
        Span::raw(format!("Author: {}    License: {}\n", app.author, app.license)),
        Span::raw(format!("Homepage: {}\n", app.homepage)),
        Span::raw(format!("Rating: {} ({})\n", format_rating(app.rating), app.review_count)),
    ];
    if !app.categories.is_empty() {
        info.push(Span::raw(format!("Categories: {}\n", app.categories.join(", "))));
    }
    if !app.platforms.is_empty() {
        info.push(Span::raw(format!("Platforms: {}\n", app.platforms.join(", "))));
    }
    info.push(Span::raw(format!("\n{}", app.description)));

    f.render_widget(
        Paragraph::new(Text::from(vec![Line::from(info)]))
            .block(Block::default().borders(Borders::ALL).title(" Details ")),
        chunks[1]);

    let mut footer = String::from("[Esc] Back  ");
    if installed { footer.push_str("[x] Uninstall"); }
    else { footer.push_str("[i] Install"); }
    if !state.status.is_empty() { footer.push_str(&format!("  |  {}", state.status)); }
    f.render_widget(
        Paragraph::new(footer).style(Style::default().fg(Color::DarkGray))
            .block(Block::default().borders(Borders::ALL)),
        chunks[2]);
}

fn render_installed(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(3)])
        .split(f.size());

    f.render_widget(
        Paragraph::new("📦 Installed Apps").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);

    if state.installed.is_empty() {
        f.render_widget(
            Paragraph::new("No apps installed. Press [I] to go back.")
                .style(Style::default().fg(Color::DarkGray))
                .block(Block::default().borders(Borders::ALL).title(" Installed ")),
            chunks[1]);
    } else {
        let items: Vec<ListItem> = state.installed.iter().enumerate().map(|(i, app)| {
            let content = format!("{}  {}  [{}]", app.name, format_rating(app.rating),
                app.install_commands.keys().next().map(|s| s.as_str()).unwrap_or("?"));
            let style = if i == state.selected {
                Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else { Style::default() };
            ListItem::new(Text::from(Span::styled(content, style)))
        }).collect();
        f.render_widget(
            List::new(items).block(Block::default().borders(Borders::ALL).title(" Installed ")),
            chunks[1]);
    }

    f.render_widget(
        Paragraph::new("[Esc] Back  [x] Uninstall selected")
            .style(Style::default().fg(Color::DarkGray))
            .block(Block::default().borders(Borders::ALL)),
        chunks[2]);
}

fn render_output(f: &mut Frame, state: &TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(3)])
        .split(f.size());

    f.render_widget(
        Paragraph::new("⚙ Command Output").style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            .block(Block::default().borders(Borders::ALL)),
        chunks[0]);

    let lines: Vec<Line> = state.install_output.iter().map(|(text, is_err)| {
        let style = if *is_err {
            Style::default().fg(Color::Red)
        } else if text.starts_with('✓') {
            Style::default().fg(Color::Green)
        } else if text.starts_with('$') {
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        Line::from(Span::styled(text.clone(), style))
    }).collect();

    f.render_widget(
        Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title(" Output ")),
        chunks[1]);

    f.render_widget(
        Paragraph::new("[Esc] Dismiss").style(Style::default().fg(Color::DarkGray))
            .block(Block::default().borders(Borders::ALL)),
        chunks[2]);
}
