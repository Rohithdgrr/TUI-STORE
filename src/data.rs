use crate::models::App;
use std::collections::HashMap;

pub fn seed_apps() -> Vec<App> {
    vec![
        app("bat", "A cat(1) clone with syntax highlighting and Git integration",
            "sharkdp", "MIT", &["Utilities", "Text Processing"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install bat"), ("apt", "apt-get install bat"), ("cargo", "cargo install bat")],
            4.7, 230, true, "https://github.com/sharkdp/bat"),

        app("fd", "A simple, fast, and user-friendly alternative to find",
            "sharkdp", "MIT/Apache 2.0", &["Utilities", "File Management"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install fd"), ("apt", "apt-get install fd-find"), ("cargo", "cargo install fd-find")],
            4.8, 195, true, "https://github.com/sharkdp/fd"),

        app("ripgrep", "Recursively searches directories for a regex pattern",
            "BurntSushi", "MIT", &["Utilities", "Text Processing"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install ripgrep"), ("apt", "apt-get install ripgrep"), ("cargo", "cargo install ripgrep")],
            4.9, 310, true, "https://github.com/BurntSushi/ripgrep"),

        app("fzf", "A general-purpose command-line fuzzy finder",
            "junegunn", "MIT", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install fzf"), ("apt", "apt-get install fzf"), ("cargo", "cargo install fzf")],
            4.8, 280, true, "https://github.com/junegunn/fzf"),

        app("htop", "Interactive process viewer",
            "htop-dev", "GPL 2.0", &["System Monitoring"],
            &["linux", "macos"],
            &[("brew", "brew install htop"), ("apt", "apt-get install htop")],
            4.5, 150, true, "https://github.com/htop-dev/htop"),

        app("lazygit", "Simple terminal UI for git commands",
            "jesseduffield", "MIT", &["Version Control", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install lazygit"), ("cargo", "cargo install lazygit")],
            4.7, 200, true, "https://github.com/jesseduffield/lazygit"),

        app("lazydocker", "Simple terminal UI for Docker",
            "jesseduffield", "MIT", &["DevOps", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install lazydocker"), ("cargo", "cargo install lazydocker")],
            4.5, 85, true, "https://github.com/jesseduffield/lazydocker"),

        app("tmux", "Terminal multiplexer",
            "tmux", "ISC", &["Utilities", "Productivity"],
            &["linux", "macos"],
            &[("brew", "brew install tmux"), ("apt", "apt-get install tmux")],
            4.6, 180, true, "https://github.com/tmux/tmux"),

        app("neovim", "Hyperextensible Vim-based text editor",
            "neovim", "Apache 2.0", &["Editors"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install neovim"), ("apt", "apt-get install neovim")],
            4.7, 250, true, "https://github.com/neovim/neovim"),

        app("jq", "Command-line JSON processor",
            "jqlang", "MIT", &["Utilities", "Text Processing"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install jq"), ("apt", "apt-get install jq")],
            4.6, 170, true, "https://github.com/jqlang/jq"),

        app("delta", "A syntax-highlighting pager for git, diff, and grep output",
            "dandavison", "MIT", &["Version Control", "Utilities"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install git-delta"), ("cargo", "cargo install git-delta")],
            4.4, 120, true, "https://github.com/dandavison/delta"),

        app("tldr", "Simplified and community-driven man pages",
            "tldr-pages", "MIT", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install tldr"), ("apt", "apt-get install tldr"), ("npm", "npm install -g tldr")],
            4.3, 95, true, "https://github.com/tldr-pages/tldr"),

        app("cheat", "Create and view interactive cheatsheets on the command-line",
            "cheat", "MIT", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install cheat"), ("pip", "pip install cheat")],
            4.0, 60, false, "https://github.com/cheat/cheat"),

        app("httpie", "HTTPie — CLI HTTP client with intuitive UI",
            "httpie", "BSD 3-Clause", &["Cloud Tools", "Networking"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install httpie"), ("apt", "apt-get install httpie"), ("pip", "pip install httpie")],
            4.3, 110, true, "https://github.com/httpie/httpie"),

        app("httpie-go", "HTTP client for the terminal,Go port",
            "nojima", "MIT", &["Cloud Tools", "Networking"],
            &["linux", "macos", "windows"],
            &[("go", "go install github.com/nojima/httpie-go@latest")],
            3.8, 25, false, "https://github.com/nojima/httpie-go"),

        app("zoxide", "Smarter cd command inspired by z",
            "ajeetdsouza", "MIT", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install zoxide"), ("cargo", "cargo install zoxide")],
            4.6, 140, true, "https://github.com/ajeetdsouza/zoxide"),

        app("eza", "A modern, maintained replacement for ls",
            "eza-community", "MIT", &["Utilities", "File Management"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install eza"), ("cargo", "cargo install eza")],
            4.5, 130, true, "https://github.com/eza-community/eza"),

        app("btm", "Yet another process monitor written in Rust",
            "bottom", "MIT", &["System Monitoring"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install bottom"), ("cargo", "cargo install bottom")],
            4.4, 90, true, "https://github.com/ClementTsang/bottom"),

        app("dust", "A more intuitive version of du written in Rust",
            "bootandy", "Apache 2.0", &["Utilities", "File Management"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install dust"), ("cargo", "cargo install du-dust")],
            4.3, 75, true, "https://github.com/bootandy/dust"),

        app("procs", "A modern replacement for ps written in Rust",
            "dalance", "MIT", &["System Monitoring"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install procs"), ("cargo", "cargo install procs")],
            4.2, 55, true, "https://github.com/dalance/procs"),

        app("starship", "The minimal, blazing-fast, and infinitely customizable prompt",
            "starship", "ISC", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install starship"), ("cargo", "cargo install starship")],
            4.7, 220, true, "https://github.com/starship/starship"),

        app("helix", "A post-modern modal text editor",
            "helix-editor", "MPL 2.0", &["Editors"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install helix"), ("cargo", "cargo install helix")],
            4.6, 190, true, "https://github.com/helix-editor/helix"),

        app("yazi", "Blazing fast terminal file manager",
            "sxyazi", "MIT", &["File Management", "Productivity"],
            &["linux", "macos", "windows"],
            &[("cargo", "cargo install yazi")],
            4.5, 110, true, "https://github.com/sxyazi/yazi"),

        app("zellij", "A terminal workspace with batteries included",
            "zellij-org", "MIT", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install zellij"), ("cargo", "cargo install zellij")],
            4.4, 105, true, "https://github.com/zellij-org/zellij"),

        app("atuin", "Magical shell history",
            "atuin", "MIT", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install atuin"), ("cargo", "cargo install atuin")],
            4.4, 95, true, "https://github.com/atuinsh/atuin"),

        app("dive", "A tool for exploring a Docker image layer contents",
            "wagoodman", "MIT", &["DevOps", "Cloud Tools"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install dive"), ("apt", "apt-get install dive")],
            4.5, 130, true, "https://github.com/wagoodman/dive"),

        app("k9s", "Kubernetes CLI To manage your clusters in style",
            "derailed", "Apache 2.0", &["DevOps", "Cloud Tools"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install k9s")],
            4.5, 145, true, "https://github.com/derailed/k9s"),

        app("doggo", "Command-line DNS client for humans",
            "mr-karan", "MIT", &["Networking"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install doggo"), ("cargo", "cargo install doggo")],
            4.1, 40, false, "https://github.com/mr-karan/doggo"),

        app("bandwhich", "Terminal bandwidth utilization tool",
            "imsnif", "MIT", &["Networking", "System Monitoring"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install bandwhich"), ("cargo", "cargo install bandwhich")],
            4.2, 50, false, "https://github.com/imsnif/bandwhich"),

        app("gitui", "Blazing fast terminal-ui for git written in Rust",
            "extrawurst", "MIT", &["Version Control", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install gitui"), ("cargo", "cargo install gitui")],
            4.6, 160, true, "https://github.com/extrawurst/gitui"),

        app("ouch", "Painless compression and decompression in the terminal",
            "ouch-org", "MIT", &["Utilities", "File Management"],
            &["linux", "macos", "windows"],
            &[("cargo", "cargo install ouch")],
            4.0, 35, false, "https://github.com/ouch-org/ouch"),

        app("xh", "Friendly and fast tool for sending HTTP requests",
            "ducaale", "MIT", &["Cloud Tools", "Networking"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install xh"), ("cargo", "cargo install xh")],
            4.2, 55, false, "https://github.com/ducaale/xh"),

        app("fnm", "Fast and simple Node.js version manager",
            "Schniz", "GPL 3.0", &["DevOps", "Utilities"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install fnm"), ("cargo", "cargo install fnm")],
            4.4, 100, true, "https://github.com/Schniz/fnm"),

        app("mcfly", "Fly through your shell history",
            "cantino", "MIT", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install mcfly"), ("cargo", "cargo install mcfly")],
            4.3, 70, true, "https://github.com/cantino/mcfly"),

        app("tealdeer", "A very fast implementation of tldr in Rust",
            "tealdeer-rs", "MIT", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install tealdeer"), ("cargo", "cargo install tealdeer")],
            4.2, 45, true, "https://github.com/tealdeer-rs/tealdeer"),

        app("skim", "Fuzzy Finder in Rust",
            "skim-rs", "MIT", &["Utilities", "Productivity"],
            &["linux", "macos", "windows"],
            &[("cargo", "cargo install skim")],
            4.0, 50, false, "https://github.com/skim-rs/skim"),

        app("wasm-pack", "Build, test, and publish Rust-generated WebAssembly",
            "rustwasm", "Apache 2.0", &["DevOps", "Cloud Tools"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install wasm-pack"), ("cargo", "cargo install wasm-pack")],
            4.1, 65, true, "https://github.com/rustwasm/wasm-pack"),

        app("sccache", "Shared compilation cache for Rust/C/C++",
            "mozilla", "Apache 2.0", &["DevOps", "Utilities"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install sccache"), ("cargo", "cargo install sccache")],
            4.0, 45, true, "https://github.com/mozilla/sccache"),

        app("miniserve", "A CLI tool to serve files and dirs over HTTP",
            "svenstaro", "MIT", &["Networking", "DevOps"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install miniserve"), ("cargo", "cargo install miniserve")],
            4.1, 40, false, "https://github.com/svenstaro/miniserve"),

        app("grex", "A command-line tool for generating regular expressions",
            "pemistahl", "Apache 2.0", &["Utilities", "Text Processing"],
            &["linux", "macos", "windows"],
            &[("cargo", "cargo install grex")],
            3.9, 30, false, "https://github.com/pemistahl/grex"),

        app("navi", "An interactive cheatsheet tool for the command-line",
            "denisidoro", "Apache 2.0", &["Productivity", "Utilities"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install navi"), ("cargo", "cargo install navi")],
            4.2, 60, false, "https://github.com/denisidoro/navi"),

        app("tokei", "Count your code, quickly",
            "XAMPPRocky", "MIT", &["Utilities", "Text Processing"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install tokei"), ("cargo", "cargo install tokei")],
            4.3, 80, true, "https://github.com/XAMPPRocky/tokei"),

        app("hyperfine", "A command-line benchmarking tool",
            "sharkdp", "MIT", &["Utilities", "DevOps"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install hyperfine"), ("cargo", "cargo install hyperfine")],
            4.5, 115, true, "https://github.com/sharkdp/hyperfine"),

        app("hexyl", "A command-line hex viewer",
            "sharkdp", "MIT", &["Utilities", "Text Processing"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install hexyl"), ("cargo", "cargo install hexyl")],
            4.1, 45, false, "https://github.com/sharkdp/hexyl"),

        app("ffmpeg", "A complete, cross-platform solution to record, convert and stream audio and video",
            "FFmpeg", "LGPL", &["Media", "Utilities"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install ffmpeg"), ("apt", "apt-get install ffmpeg")],
            4.5, 140, true, "https://github.com/FFmpeg/FFmpeg"),

        app("yt-dlp", "A feature-rich command-line audio/video downloader",
            "yt-dlp", "Unlicense", &["Media", "Networking"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install yt-dlp"), ("pip", "pip install yt-dlp")],
            4.5, 135, true, "https://github.com/yt-dlp/yt-dlp"),

        app("gh", "GitHub CLI",
            "cli/cli", "MIT", &["DevOps", "Version Control"],
            &["linux", "macos", "windows"],
            &[("brew", "brew install gh"), ("apt", "apt-get install gh"), ("npm", "npm install -g gh")],
            4.5, 150, true, "https://github.com/cli/cli"),
    ]
}

fn app(name: &str, summary: &str, author: &str, license: &str,
       categories: &[&str], platforms: &[&str],
       installs: &[(&str, &str)], rating: f32, review_count: u32,
       verified: bool, homepage: &str) -> App {
    let install_commands: HashMap<String, String> = installs.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let description = format!("{} is a {}. It is written by {} and licensed under {}. \
        It has received {} ratings with an average of {:.1} stars.",
        name, summary.to_lowercase(), author, license, review_count, rating);
    App {
        id: name.to_string(),
        name: name.to_string(),
        summary: summary.to_string(),
        description,
        homepage: homepage.to_string(),
        repository: None,
        author: author.to_string(),
        license: license.to_string(),
        categories: categories.iter().map(|s| s.to_string()).collect(),
        keywords: vec![name.to_string()],
        platforms: platforms.iter().map(|s| s.to_string()).collect(),
        rating,
        review_count,
        verified,
        install_commands,
        icon_url: None,
        screenshots: vec![],
    }
}
