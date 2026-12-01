//! The composition root: composes bones with the Lua host, consent, and the
//! desktop module, and owns the Tools window (docs/architecture.md).
// A release build is a desktop app, so Windows must not open a console behind it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod builtins;
mod capabilities;
mod installation;
mod paths;
mod settings;
mod tools_window;

use bones_kernel::consent::{Consent, Manifest, Status};
use bones_kernel::logging::Logger;
use bones_kernel::lua::{LuaHost, Permissions};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(result) = installation::command_line(&args) {
        match result {
            Ok(message) => println!("{message}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(error) = run() {
        eprintln!("fatal: {error}");
        std::process::exit(1);
    }
}

fn run() -> bones_kernel::Result<()> {
    // One copy per user: a later launch hands over to this one, which comes
    // back from the tray, and ends.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let handoff = bones_kernel::instance::Handoff {
        args: args.clone(),
        cwd: std::env::current_dir().unwrap_or_default(),
    };
    let primary = match bones_kernel::instance::claim(
        "cozy-tools",
        handoff,
        std::time::Duration::from_secs(2),
    ) {
        Ok(bones_kernel::instance::Claim::HandedOff) => return Ok(()),
        Ok(bones_kernel::instance::Claim::Primary(primary)) => Some(primary),
        Err(error) => {
            eprintln!("single instance is off: {error}");
            None
        }
    };
    let start_hidden = args.iter().any(|arg| arg == "--minimized");
    installation::refresh_launcher();
    let logger = Logger::default();
    let tools_dir = paths::tools_dir();
    let data_dir = paths::data_dir();
    let offered = builtins::install(&tools_dir, &data_dir.join("builtins.json"));
    let consent = Consent::open(data_dir.join("consent.json"), capabilities::all());
    let settings = settings::Settings::open(data_dir.join("settings.json"));
    // The startup entry names a path; write it again so a moved install heals.
    let app = settings.app();
    if app.autostart {
        let _ = installation::set_autostart(true, app.start_minimized);
    }
    // Written only while a Tool asks for it (the tiler's Diagnostics setting).
    let trace = bones_kernel::window_manager::Trace::new(data_dir.join("window-trace.jsonl"));

    let mut lua = LuaHost::new(logger.clone()).guests_dir(&tools_dir);
    let mut startup = Vec::new();
    let mut denied = std::collections::HashMap::new();
    for tool in tool_names(&tools_dir) {
        let Ok(manifest) = Manifest::read(&tools_dir.join(&tool)) else {
            continue;
        };
        let deny = consent.deny_list(&tool, &manifest);
        denied.insert(tool.clone(), deny.clone());
        lua = lua.permissions(&tool, Permissions::deny(deny));
        let values = bones_kernel::consent::values(&manifest.settings, &settings.chosen(&tool));
        lua = lua.config(&tool, bones_kernel::consent::nest(&values));
        let answered = matches!(consent.status(&tool, &manifest), Status::Answered { .. });
        if settings.enabled(&tool) && answered {
            startup.push(tool);
        }
    }
    let lua = lua.startup(startup);
    let control = lua.control();
    let (update_tx, update_rx) = std::sync::mpsc::channel();
    let (result_tx, result_rx) = std::sync::mpsc::channel();

    let kernel = bones_kernel::Kernel::new()
        .logger(logger.clone())
        .window(installation::NAME, 900, 600)
        // Matches the desktop entry, so the desktop shows its icon for the window.
        .app_id(installation::DESKTOP_ID)
        // Closing hides the window to the tray; the tray's Quit ends the app.
        .module(
            bones_kernel::tray::Tray::new(
                logger.clone(),
                installation::ICON_PNG,
                installation::NAME,
            )
            .close_to_tray(true)
            .start_hidden(start_hidden),
        )
        .install(installation::config())
        .module(installation::UpdateBridge::new(update_rx, result_tx))
        // Before the Lua host, so Tools can query it during their own init.
        .module(
            bones_kernel::window_manager::WindowManager::new(
                logger.clone(),
                bones_kernel::window_manager::native_backend(),
            )
            .trace(trace),
        )
        .module(lua)
        .ui()
        .module(bones_kernel::ui::ViewModule::new(
            tools_window::NAME,
            tools_window::ToolsWindow::new(
                control,
                consent,
                settings,
                tools_dir,
                offered,
                denied,
                tools_window::Updates {
                    requests: update_tx,
                    results: result_rx,
                },
            ),
        ));
    match primary {
        Some(primary) => kernel.single_instance(primary).run(),
        None => kernel.run(),
    }
}

/// The folders in `dir` that hold an `init.lua`.
fn tool_names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join("init.lua").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}
