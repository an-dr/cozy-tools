//! This app's install identity, desktop registration, and the bridge between
//! the screens and the bones install module, which does the actual work.
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

use bones_kernel::bus::{Bus, Envelope, Handler, Module, ModuleContext};
use bones_kernel::install::{AppIdentity, InstallConfig, InstallModule, ReleaseSource};
use bones_kernel::install::{Integration, Locations};
use bones_kernel::messages::install::{Action, Outcome, Request, Result as InstallResult};
use bones_kernel::messages::{DecodeMessage, EncodeMessage, Message};

/// The app icon: desktop registration installs it, and the tray shows it.
pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// The version a release build was tagged with, such as `0.2.0-rc.1`, which
/// `cargo xtask package` passes in; otherwise the workspace version.
pub const VERSION: &str = match option_env!("COZY_TOOLS_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};
/// The name people see: window title, shortcuts, and the application list.
pub const NAME: &str = "cozy-tools";
/// The desktop entry id; the window reports it as its app id.
pub const DESKTOP_ID: &str = "cozy-tools";

fn identity() -> AppIdentity {
    AppIdentity {
        install_dir_name: ".cozy-tools",
        install_env_var: "COZY_TOOLS_INSTALL_DIR",
        launcher_stem: "cozy-tools",
        app_stem: "cozy-tools-app",
    }
}

pub fn config() -> InstallConfig {
    let source = ReleaseSource::GitHub {
        owner: "an-dr".into(),
        repo: "cozy-tools".into(),
        app: "cozy-tools".into(),
    };
    let config = InstallConfig::new(identity(), source, VERSION);
    match integration() {
        Ok((integration, _)) => config.integration(integration),
        Err(_) => config,
    }
}

pub fn install_dir() -> Option<PathBuf> {
    InstallModule::new(InstallConfig::new(
        identity(),
        ReleaseSource::Url(String::new()),
        VERSION,
    ))
    .install_dir()
}

/// What a login should start: the installed launcher, whose path survives
/// updates, or the running program when it is not installed.
fn startup_exe() -> Option<PathBuf> {
    if running_installed() {
        install_dir().map(|dir| dir.join(identity().launcher_exe()))
    } else {
        std::env::current_exe().ok()
    }
}

/// Whether this process runs from the install folder, not from an unpacked build.
pub fn running_installed() -> bool {
    match (std::env::current_exe(), install_dir()) {
        (Ok(exe), Some(dir)) => exe.starts_with(dir),
        _ => false,
    }
}

/// Updates the entry point to the launcher this version carries.
pub fn refresh_launcher() {
    if running_installed() {
        let _ = InstallModule::new(config()).refresh_launcher();
    }
}

fn integration() -> Result<(Integration<'static>, Locations), String> {
    let dir = install_dir().ok_or("Could not find the install folder.")?;
    // The launcher path survives updates; a version folder's does not.
    integration_for(dir.join(identity().launcher_exe()))
}

fn integration_for(executable: PathBuf) -> Result<(Integration<'static>, Locations), String> {
    let locations =
        Locations::for_current_user().ok_or("Registration is not available on this system.")?;
    Ok((
        Integration {
            id: DESKTOP_ID,
            name: NAME,
            comment: "Desktop tools you edit in Lua",
            open_label: Some("Open in cozy-tools"),
            categories: "Utility;",
            executable,
            icon_png: ICON_PNG,
        },
        locations,
    ))
}

/// Starts the app with the user's session, in the tray when `minimized`, or
/// stops doing so. Writing it again heals an entry whose program moved.
pub fn set_autostart(enabled: bool, minimized: bool) -> Result<(), String> {
    let program = startup_exe().ok_or("Could not find this program's file.")?;
    let (integration, locations) = integration_for(program)?;
    let args: &[&str] = if minimized { &["--minimized"] } else { &[] };
    bones_kernel::install::set_autostart(&integration, &locations, enabled.then_some(args))
}

pub fn register() -> Result<(), String> {
    let (integration, locations) = integration()?;
    bones_kernel::install::register(&integration, &locations).map_err(|e| e.to_string())
}

pub fn unregister() -> Result<(), String> {
    let (integration, locations) = integration()?;
    bones_kernel::install::unregister(&integration, &locations).map_err(|e| e.to_string())
}

pub fn is_registered() -> bool {
    integration().is_ok_and(|(i, l)| bones_kernel::install::is_registered(&i, &l))
}

/// `--install` and `--uninstall`, for the install scripts. `None` means start the app.
pub fn command_line(args: &[String]) -> Option<Result<String, String>> {
    match args.first().map(String::as_str) {
        Some("--install") => Some(InstallModule::new(config()).install().and_then(|_| {
            register()?;
            Ok(format!(
                "Installed to {}",
                install_dir().unwrap_or_default().display()
            ))
        })),
        Some("--uninstall") => Some(if running_installed() {
            set_autostart(false, false)
                .and_then(|()| unregister())
                .map(|()| {
                    format!(
                    "Removed from the application list. Close this app, then delete {} to finish.",
                    install_dir().unwrap_or_default().display()
                )
                })
        } else {
            InstallModule::new(config()).uninstall().map(|removed| {
                if removed {
                    "Removed the installed application."
                } else {
                    "No installation was found."
                }
                .into()
            })
        }),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateState {
    Available(String),
    UpToDate,
    Staged(String),
    Installed,
    Failed(String),
}

/// Carries requests onto the bus and results back to the screens.
pub struct UpdateBridge {
    bus: Option<Bus>,
    requests: Receiver<Action>,
    results: Sender<UpdateState>,
    next_id: u32,
}

impl UpdateBridge {
    pub fn new(requests: Receiver<Action>, results: Sender<UpdateState>) -> Self {
        Self {
            bus: None,
            requests,
            results,
            next_id: 1,
        }
    }
}

impl Module for UpdateBridge {
    fn name(&self) -> &str {
        "update-bridge"
    }

    fn init(&mut self, ctx: &mut ModuleContext) -> Result<(), String> {
        self.bus = Some(
            ctx.get_service::<Bus>()
                .ok_or("the kernel provides no bus")?
                .clone(),
        );
        ctx.subscribe(InstallResult::TOPIC);
        Ok(())
    }

    fn render(&mut self) {
        while let Ok(action) = self.requests.try_recv() {
            let request = Request {
                request_id: self.next_id,
                action,
            };
            self.next_id += 1;
            if let Some(bus) = &self.bus {
                bus.publish(Envelope {
                    topic: Request::TOPIC.to_string(),
                    sender: "update-bridge".to_string(),
                    correlation: None,
                    payload: request.encode(),
                });
            }
        }
    }
}

impl Handler for UpdateBridge {
    fn handle(&mut self, envelope: &Envelope) {
        let Ok(result) = InstallResult::decode(&envelope.payload) else {
            return;
        };
        let state = match result.outcome {
            Outcome::Available { version } => UpdateState::Available(version.into()),
            Outcome::UpToDate => UpdateState::UpToDate,
            Outcome::Staged { version } => UpdateState::Staged(version.into()),
            Outcome::Installed { .. } => UpdateState::Installed,
            Outcome::Failed { reason } => UpdateState::Failed(reason.into()),
            Outcome::LastApplied { .. } => return,
            Outcome::Registered { .. } => return,
        };
        let _ = self.results.send(state);
    }
}
