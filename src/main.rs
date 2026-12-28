mod app;
mod appimage;
mod autostart;
mod cli;
mod cli_text;
mod config;
mod depth;
mod effects;
mod engine;
mod i18n;
mod lyrics;
mod icon_fallback;
mod media;
mod scanner;
mod theme;
mod tray;
mod online;
mod restart;
mod rotation;
mod system;
mod uninstall;
mod toplevels;
mod ui;
#[cfg(test)]
mod test_support;

fn ensure_wayland_display() {
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from);
    if let Some(current) = std::env::var_os("WAYLAND_DISPLAY") {
        let current = std::path::PathBuf::from(current);
        let socket = if current.is_absolute() {
            current
        } else {
            runtime_dir.as_ref().map(|runtime| runtime.join(current)).unwrap_or_default()
        };
        if socket.exists() { return; }
    }

    if let Some(runtime_dir) = runtime_dir {
        for name in &["wayland-1", "wayland-0", "wayland-2"] {
            if runtime_dir.join(name).exists() {
                std::env::set_var("WAYLAND_DISPLAY", name);
                return;
            }
        }
        if let Ok(entries) = std::fs::read_dir(&runtime_dir) {
            for entry in entries.filter_map(|entry| entry.ok()) {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with("wayland-") && !name.ends_with(".lock") && entry.path().exists() {
                    std::env::set_var("WAYLAND_DISPLAY", name.as_ref());
                    return;
                }
            }
        }
    }
}

fn ensure_environment() {
    ensure_wayland_display();
    crate::appimage::extend_environment();
    // Keep packaged tools ahead of user tools while retaining host commands.
    let mut paths = Vec::new();
    if let Some(appdir) = crate::appimage::appdir() {
        paths.push(appdir.join("bin"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        paths.push(std::path::PathBuf::from(home).join(".local/bin"));
    }
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    if let Ok(path) = std::env::join_paths(paths) {
        std::env::set_var("PATH", path);
    }
}

/// Returns true if an icon theme is installed in any XDG icon directory.
fn icon_theme_installed(name: &str) -> bool {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = std::path::PathBuf::from(home);
        dirs.push(home.join(".icons"));
        match std::env::var_os("XDG_DATA_HOME") {
            Some(data_home) => dirs.push(std::path::PathBuf::from(data_home).join("icons")),
            None => dirs.push(home.join(".local/share/icons")),
        }
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());
    dirs.extend(data_dirs.split(':').map(|d| std::path::Path::new(d).join("icons")));
    dirs.iter().any(|d| d.join(name).join("index.theme").is_file())
}

fn main() -> cosmic::iced::Result {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--restart-helper")) {
        restart::run_helper();
        return Ok(());
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--appimage-helper")) {
        run_appimage_helper();
    }
    ensure_environment();
    let args: Vec<String> = std::env::args().collect();
    if cli::is_pure_cli(&args) {
        cli::handle_pure_cli(&args);
        return Ok(());
    }

    icon_fallback::install();

    let (hidden, action, action_args) = cli::parse_flags(&args);
    if let Some(ref act) = action {
        println!("🌌 Aura: Procesando acción '{}'...", act);
    }
    let flags = app::AuraFlags {
        hidden,
        action,
        args: action_args,
    };

    let saved_config = config::Config::load();
    let mut settings = cosmic::app::Settings::default()
        .size(cosmic::iced::Size::new(
            saved_config.window_width.clamp(360.0, 3840.0),
            saved_config.window_height.clamp(420.0, 2160.0),
        ))
        .size_limits(
            cosmic::iced::Limits::NONE
                .min_width(360.0)
                .min_height(420.0),
        )
        .exit_on_close(false);

    // Outside COSMIC the default "Cosmic" icon theme is usually missing. Use
    // Adwaita when available for the rest of the interface; the private
    // hicolor overlay above always supplies the header and navigation icons.
    if !icon_theme_installed(cosmic::icon_theme::COSMIC) && icon_theme_installed("Adwaita") {
        settings = settings.default_icon_theme("Adwaita");
    }

    if hidden {
        settings = settings.no_main_window(true);
    }

    cosmic::app::run_single_instance::<app::AuraApp>(settings, flags)
}

fn run_appimage_helper() -> ! {
    use std::os::unix::process::CommandExt;

    let mut args = std::env::args_os().skip(2);
    let Some(name) = args.next().and_then(|value| value.into_string().ok()) else {
        eprintln!("AppImage helper invocation requires a helper name.");
        std::process::exit(2);
    };
    if !matches!(name.as_str(), "aura-effects" | "aura-depth" | "mpvpaper") {
        eprintln!("Unsupported AppImage helper: {name}");
        std::process::exit(2);
    }
    let Some(helper) = crate::appimage::bundled_helper(&name) else {
        eprintln!("AppImage helper is missing from APPDIR: {name}");
        std::process::exit(127);
    };
    let mut command = std::process::Command::new(helper);
    if name == "mpvpaper" {
        command.env_remove("LC_ALL").env("LC_NUMERIC", "C");
    }
    let error = command.args(args).exec();
    eprintln!("Could not execute AppImage helper {name}: {error}");
    std::process::exit(127);
}
