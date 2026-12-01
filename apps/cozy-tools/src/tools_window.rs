//! The Tools window (UC-TOOLS-01 to 05): every Tool with its state, an
//! enable switch, the consent prompt when one waits, and the selected Tool's
//! last error and log. Each frame it describes itself as a bones widget tree.
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use bones_kernel::consent::{Consent, Kind, Manifest, PromptAnswer, Setting, Status};
use bones_kernel::exit::ExitRequest;
use bones_kernel::lua::{GuestState, LuaControl, Permissions};
use bones_kernel::messages::install::Action;
use bones_kernel::messages::ui::kinds::{
    Button, Checkbox, ColorPicker, Heading, Label, Select, Selectable, Separator, Slider, Space,
    Strong, TextEdit, Weak,
};
use bones_kernel::messages::ui::{Event, Layout, Node, PanelSide, Root, Spec, WidgetProps};
use bones_kernel::messages::Message;
use bones_kernel::ui::{Frame, UiView};
use bones_kernel::window_control::WindowControl;
use serde_json::Value;

use crate::installation::{self, UpdateState};
use crate::settings::{AppSettings, Settings};

/// The module name, under which bones shows this window's trees.
pub const NAME: &str = "cozy-tools";

const TRAY_SHOW: &str = "show";
const TRAY_RELOAD: &str = "reload";
const TRAY_QUIT: &str = "quit";

const RELOAD: u32 = 1;
const OPEN_FOLDER: u32 = 2;
const CHECK_UPDATE: u32 = 3;
const STAGE_UPDATE: u32 = 4;
const INSTALL: u32 = 5;
const UNREGISTER: u32 = 6;
const AUTOSTART: u32 = 7;
const START_MINIMIZED: u32 = 8;
const APP_PAGE: u32 = 9;
/// Each Tool's row owns ten ids from here: select, allow, refuse, enable.
const ROWS: u32 = 1000;
const SELECT: u32 = 0;
const PROMPT: u32 = 0; // the prompt's buttons are +1 (allow) and +2 (refuse)
const ENABLE: u32 = 3;
/// Each Tool's settings own `TOOL_IDS` ids from here. Each setting takes
/// `SLOT_IDS` of them for its controls (a colour takes a field and a
/// picker); the section tabs and the reset button sit after the last slot.
const SETTINGS: u32 = 100_000;
const TOOL_IDS: u32 = 8000;
const SLOT_IDS: u32 = 4;
const MAX_SLOTS: usize = 490;
const SECTION_TABS: u32 = 7900;
const RESET: u32 = 7999;
/// The Overview and Settings pages of a Tool.
const PAGES: u32 = 4;
/// The section a setting without one belongs to.
const GENERAL: &str = "General";
/// A changed setting reaches its Tool after this long without another
/// change, so dragging a slider reloads the Tool once, not on every frame.
const SETTLE: Duration = Duration::from_millis(400);

/// The channels to the update bridge, which talks to the bones install module.
pub struct Updates {
    pub requests: std::sync::mpsc::Sender<Action>,
    pub results: std::sync::mpsc::Receiver<UpdateState>,
}

pub struct ToolsWindow {
    updates: Updates,
    update: Option<UpdateState>,
    control: LuaControl,
    consent: Consent,
    settings: Settings,
    /// The app's own settings page is open in place of a Tool's.
    app_page: bool,
    tools_dir: PathBuf,
    /// Each Tool's manifest as last read, or why it could not be read.
    manifests: HashMap<String, Result<Manifest, String>>,
    /// The deny-list last given to the host per Tool.
    denied: HashMap<String, Vec<String>>,
    /// The Tool names in row order at the last frame.
    rows: Vec<String>,
    selected: Option<String>,
    /// The hotkey setting waiting for the user to press its keys: Tool and key.
    recording: Option<(String, String)>,
    /// Text the user is typing into a setting, by `tool/key`, until it is reset.
    drafts: HashMap<String, String>,
    /// Why the text in a setting was refused, by `tool/key`.
    refused: HashMap<String, String>,
    /// The Tool whose settings changed and when, until they are applied.
    unapplied: Option<(String, Instant)>,
    /// Built-in files the user edited that have a newer version beside them.
    offered: Vec<String>,
    notice: Option<String>,
    window: Option<WindowControl>,
    exit: Option<ExitRequest>,
}

impl ToolsWindow {
    pub fn new(
        control: LuaControl,
        consent: Consent,
        settings: Settings,
        tools_dir: PathBuf,
        offered: Vec<String>,
        denied: HashMap<String, Vec<String>>,
        updates: Updates,
    ) -> Self {
        Self {
            updates,
            update: None,
            control,
            consent,
            settings,
            app_page: false,
            tools_dir,
            manifests: HashMap::new(),
            denied,
            rows: Vec::new(),
            selected: None,
            recording: None,
            drafts: HashMap::new(),
            refused: HashMap::new(),
            unapplied: None,
            offered,
            notice: None,
            window: None,
            exit: None,
        }
    }

    fn manifest(&mut self, tool: &str) -> Result<Manifest, String> {
        let dir = self.tools_dir.join(tool);
        self.manifests
            .entry(tool.to_string())
            .or_insert_with(|| Manifest::read(&dir))
            .clone()
    }

    fn pending(&mut self, tool: &str) -> bool {
        match self.manifest(tool) {
            Ok(manifest) => self.consent.status(tool, &manifest) == Status::Pending,
            Err(_) => false,
        }
    }

    /// Re-reads every manifest, holds back Tools whose request changed, and
    /// reloads the rest.
    fn reload_all(&mut self) {
        self.manifests.clear();
        self.unapplied = None;
        for record in self.control.records() {
            let name = record.name;
            if let Ok(manifest) = self.manifest(&name) {
                // A manifest edit may have changed what the defaults are.
                self.send_config(&name, &manifest);
                let deny = self.consent.deny_list(&name, &manifest);
                if self.denied.get(&name) != Some(&deny) {
                    self.denied.insert(name.clone(), deny.clone());
                    self.control.set_permissions(&name, Permissions::deny(deny));
                }
                if self.consent.status(&name, &manifest) == Status::Pending {
                    self.control.stop(&name);
                }
            }
        }
        self.control.reload_all();
        self.notice = Some("Reloaded all Tools.".into());
    }

    /// Gives the Tool its settings: the declared defaults under what the user chose.
    fn send_config(&self, tool: &str, manifest: &Manifest) {
        let values = bones_kernel::consent::values(&manifest.settings, &self.settings.chosen(tool));
        self.control
            .set_config(tool, bones_kernel::consent::nest(&values));
    }

    /// Applies settings that changed and then stayed still.
    fn apply_settled(&mut self) {
        let Some((tool, since)) = &self.unapplied else {
            return;
        };
        if since.elapsed() < SETTLE {
            return;
        }
        let tool = tool.clone();
        self.unapplied = None;
        if let Ok(manifest) = self.manifest(&tool) {
            self.send_config(&tool, &manifest);
        }
    }

    /// The Tool an id of its settings belongs to, its declarations, and the
    /// id's offset within the Tool's range.
    fn setting_of(&mut self, id: u32) -> Option<(String, Vec<Setting>, u32)> {
        let relative = id.checked_sub(SETTINGS)?;
        let tool = self.rows.get((relative / TOOL_IDS) as usize)?.clone();
        let specs = self.manifest(&tool).ok()?.settings;
        Some((tool, specs, relative % TOOL_IDS))
    }

    fn setting_event(&mut self, event: &Event) {
        let id = match event {
            Event::Toggled { id, .. }
            | Event::ValueChanged { id, .. }
            | Event::Selected { id, .. }
            | Event::Changed { id, .. }
            | Event::Clicked { id } => *id,
            _ => return,
        };
        let Some((tool, specs, offset)) = self.setting_of(id) else {
            return;
        };
        if offset == RESET {
            if let Err(err) = self.settings.reset(&tool) {
                self.notice = Some(format!("Could not save settings: {err}"));
            }
            let prefix = format!("{tool}/");
            self.drafts.retain(|key, _| !key.starts_with(&prefix));
            self.refused.retain(|key, _| !key.starts_with(&prefix));
            self.unapplied = Some((tool, Instant::now()));
            return;
        }
        let (slot, part) = ((offset / SLOT_IDS) as usize, offset % SLOT_IDS);
        let Some(setting) = specs.get(slot) else {
            return;
        };
        if setting.kind == Kind::Keys && cfg!(windows) {
            // Hotkeys are recorded from the keyboard: a click starts listening,
            // the clear button unbinds.
            match (part, event) {
                (0, Event::Clicked { .. }) => self.recording = Some((tool, setting.key.clone())),
                (1, Event::Clicked { .. }) => {
                    self.commit(tool, setting, &specs, serde_json::json!(""))
                }
                _ => {}
            }
            return;
        }
        let draft_key = format!("{tool}/{}", setting.key);
        let proposed = if setting.kind == Kind::Color && part == 1 {
            // The picker: the colour changes, so the text the user typed no
            // longer says what it is.
            let Event::Changed { text, .. } = event else {
                return;
            };
            self.drafts.remove(&draft_key);
            serde_json::json!(text)
        } else {
            match event {
                Event::Toggled { on, .. } => serde_json::json!(on),
                Event::ValueChanged { value, .. } => {
                    serde_json::json!((f64::from(*value) * 100.0).round() / 100.0)
                }
                Event::Selected { index, .. } => match setting.options.get(*index as usize) {
                    Some(option) => serde_json::json!(option),
                    None => return,
                },
                Event::Changed { text, .. } => {
                    self.drafts.insert(draft_key.clone(), text.clone());
                    serde_json::json!(text)
                }
                _ => return,
            }
        };
        self.commit(tool, setting, &specs, proposed);
    }

    /// Stores `proposed` as the value of `setting` when it is valid, and says
    /// why on the setting when it is not.
    fn commit(&mut self, tool: String, setting: &Setting, specs: &[Setting], proposed: Value) {
        let draft_key = format!("{tool}/{}", setting.key);
        let checked = setting.accept(&proposed).and_then(|value| match &value {
            Value::String(text) if setting.kind == Kind::Keys && !text.is_empty() => {
                bones_kernel::window_manager::Hotkey::parse(text)?;
                let current = bones_kernel::consent::values(specs, &self.settings.chosen(&tool));
                let taken = specs.iter().find(|other| {
                    other.kind == Kind::Keys
                        && other.key != setting.key
                        && current.get(&other.key) == Some(&value)
                });
                match taken {
                    Some(other) => Err(format!("Already used for {}", other.title())),
                    None => Ok(value.clone()),
                }
            }
            _ => Ok(value),
        });
        match checked {
            Ok(value) => {
                self.refused.remove(&draft_key);
                match self.settings.choose(&tool, &setting.key, value) {
                    Ok(()) => self.unapplied = Some((tool, Instant::now())),
                    Err(err) => self.notice = Some(format!("Could not save settings: {err}")),
                }
            }
            Err(why) => {
                self.refused.insert(draft_key, why);
            }
        }
    }

    /// While a hotkey setting listens, reads the keyboard once per frame.
    fn poll_recording(&mut self) {
        use bones_kernel::window_manager::Capture;
        let Some((tool, key)) = self.recording.clone() else {
            return;
        };
        let text = match bones_kernel::window_manager::capture_hotkey() {
            Capture::Waiting => return,
            Capture::Combo(text) => text,
            Capture::Cleared => String::new(),
            Capture::Cancelled | Capture::Unsupported => {
                self.recording = None;
                return;
            }
        };
        self.recording = None;
        if let Ok(manifest) = self.manifest(&tool) {
            if let Some(setting) = manifest.settings.iter().find(|s| s.key == key) {
                self.commit(tool, setting, &manifest.settings, serde_json::json!(text));
            }
        }
    }

    /// The controls of one setting, in a card.
    fn setting_card(&mut self, tool: &str, id: u32, setting: &Setting, value: &Value) -> Node {
        let draft_key = format!("{tool}/{}", setting.key);
        // Only typed text is refused; the field shows why.
        let refused = self.refused.get(&draft_key).cloned().unwrap_or_default();
        let title = || {
            Strong {
                text: setting.title().into(),
            }
            .node(0)
        };
        let mut card = Vec::new();
        match setting.kind {
            Kind::Bool => card.push(
                Checkbox {
                    label: setting.title().into(),
                    checked: value.as_bool().unwrap_or(false),
                }
                .node(id),
            ),
            Kind::Int | Kind::Number => {
                // The slider shows the value, with the setting's unit after it.
                let (min, max) = setting.range();
                card.push(title());
                card.push(
                    Slider {
                        value: value.as_f64().unwrap_or(0.0) as f32,
                        min: min as f32,
                        max: max as f32,
                        suffix: if setting.unit.is_empty() {
                            String::new()
                        } else {
                            format!(" {}", setting.unit)
                        },
                    }
                    .node(id),
                );
            }
            Kind::Choice => {
                card.push(title());
                card.push(
                    Select {
                        selected: setting
                            .options
                            .iter()
                            .position(|o| Some(o.as_str()) == value.as_str())
                            .map(|i| i as u32),
                        placeholder: "Choose".into(),
                        options: setting.options.clone(),
                    }
                    .node(id),
                );
            }
            Kind::Keys if cfg!(windows) => {
                let text = value.as_str().unwrap_or_default();
                let listening = self
                    .recording
                    .as_ref()
                    .is_some_and(|(t, k)| t == tool && *k == setting.key);
                let label = if listening {
                    "Press the keys…".to_string()
                } else if text.is_empty() {
                    "Not set · click to record".to_string()
                } else {
                    pretty_keys(text)
                };
                card.push(title());
                card.push(Node::container(
                    Layout::Horizontal,
                    vec![
                        Button::new(label).node(id),
                        Button::new("Clear").disabled(text.is_empty()).node(id + 1),
                    ],
                ));
                if listening {
                    card.push(
                        Weak {
                            text:
                                "Hold the modifiers and press a key. Esc cancels, Delete unbinds."
                                    .into(),
                        }
                        .node(0),
                    );
                }
            }
            Kind::String | Kind::Keys => {
                let text = self
                    .drafts
                    .get(&draft_key)
                    .cloned()
                    .unwrap_or_else(|| value.as_str().unwrap_or_default().to_string());
                card.push(title());
                card.push(TextEdit::new(text).error(refused).node(id));
            }
            Kind::Color => {
                let text = self
                    .drafts
                    .get(&draft_key)
                    .cloned()
                    .unwrap_or_else(|| value.as_str().unwrap_or_default().to_string());
                card.push(title());
                card.push(Node::container(
                    Layout::Horizontal,
                    vec![
                        ColorPicker {
                            color: value.as_str().unwrap_or_default().to_string(),
                            alpha: false,
                        }
                        .node(id + 1),
                        TextEdit::new(text).error(refused).node(id),
                    ],
                ));
            }
        }
        if !setting.description.is_empty() {
            card.push(
                Weak {
                    text: setting.description.clone(),
                }
                .node(0),
            );
        }
        Node::container(Layout::Frame, card)
    }

    /// The Settings page: a tab for each section, each holding its
    /// settings, one card each, and the reset button below.
    fn settings_section(&mut self, tool: &str, index: u32, specs: &[Setting]) -> Vec<Node> {
        let sections = section_names(specs);
        let base = SETTINGS + index * TOOL_IDS;
        let current = bones_kernel::consent::values(specs, &self.settings.chosen(tool));
        let mut pages: Vec<Vec<Node>> = sections.iter().map(|_| Vec::new()).collect();
        for (slot, setting) in specs.iter().enumerate().take(MAX_SLOTS) {
            let page = sections
                .iter()
                .position(|name| name == section_of(setting))
                .unwrap_or(0);
            let value = current[&setting.key].clone();
            pages[page].push(self.setting_card(
                tool,
                base + slot as u32 * SLOT_IDS,
                setting,
                &value,
            ));
        }
        let mut nodes = Vec::new();
        if pages.len() > 1 {
            let pages = sections
                .iter()
                .zip(pages)
                .map(|(name, cards)| page(name, cards))
                .collect();
            nodes.push(Node::Container {
                id: base + SECTION_TABS,
                layout: Layout::Tabs,
                children: pages,
            });
        } else {
            nodes.extend(pages.into_iter().flatten());
        }
        nodes.push(Space { amount: 4.0 }.node(0));
        nodes.push(Button::new("Reset all settings to defaults").node(base + RESET));
        nodes
    }

    fn answer(&mut self, tool: &str, answer: PromptAnswer) {
        let Ok(manifest) = self.manifest(tool) else {
            return;
        };
        let granted = match answer {
            PromptAnswer::Allow => manifest.requests.clone(),
            PromptAnswer::Refuse => Vec::new(),
        };
        if let Err(err) = self.consent.answer(tool, &manifest, &granted) {
            self.notice = Some(format!("Could not save the answer: {err}"));
            return;
        }
        let deny = self.consent.deny_list(tool, &manifest);
        self.control.set_permissions(tool, Permissions::deny(deny));
        if self.settings.enabled(tool) {
            self.control.start(tool);
        }
    }

    fn set_enabled(&mut self, tool: &str, on: bool) {
        if let Err(err) = self.settings.set_enabled(tool, on) {
            self.notice = Some(format!("Could not save settings: {err}"));
        }
        if !on {
            self.control.stop(tool);
        } else if !self.pending(tool) {
            self.control.start(tool);
        }
    }

    /// The tray menu, set once: bones' tray module shows it.
    fn publish_tray_menu(bus: &bones_kernel::bus::Bus) {
        use bones_kernel::messages::tray::{Item, ItemKind, Menu};
        use bones_kernel::messages::{EncodeMessage, Message};
        let item = |id, label| Item {
            id,
            label,
            kind: ItemKind::Action,
            checked: false,
            enabled: true,
        };
        let menu = Menu {
            tooltip: NAME,
            items: vec![
                item(TRAY_SHOW, "Show Tools"),
                item(TRAY_RELOAD, "Reload all Tools"),
                item(TRAY_QUIT, "Quit"),
            ],
        };
        bus.publish(bones_kernel::bus::Envelope {
            topic: Menu::TOPIC.into(),
            sender: NAME.into(),
            correlation: None,
            payload: menu.encode(),
        });
    }

    /// Brings the window back from the tray, in front.
    fn show_window(&self) {
        if let Some(window) = &self.window {
            let _ = window.raise();
        }
    }

    fn on_tray_pick(&mut self, id: &str) {
        match id {
            TRAY_SHOW => self.show_window(),
            TRAY_RELOAD => self.reload_all(),
            TRAY_QUIT => {
                if let Some(exit) = &self.exit {
                    exit.request();
                }
            }
            _ => {}
        }
    }

    fn state_text(&mut self, tool: &str, state: GuestState) -> String {
        if !self.settings.enabled(tool) {
            return "off".into();
        }
        if self.pending(tool) {
            return "waiting for permission".into();
        }
        match state {
            GuestState::Running => "running".into(),
            GuestState::Faulted => "faulted".into(),
            GuestState::Stopped => "stopped".into(),
        }
    }

    fn list_panel(&mut self) -> Node {
        let records = self.control.records();
        self.rows = records.iter().map(|r| r.name.clone()).collect();
        if self.selected.is_none() {
            self.selected = self.rows.first().cloned();
        }
        let mut children = vec![
            Heading {
                text: "Tools".into(),
            }
            .node(0),
            Button::new("Reload all").node(RELOAD),
            Button::new("Open Tools folder").node(OPEN_FOLDER),
            Separator.node(0),
        ];
        for (index, record) in records.iter().enumerate() {
            let base = ROWS + index as u32 * 10;
            let state = self.state_text(&record.name, record.state);
            children.push(
                Selectable {
                    label: format!("{} · {state}", record.name),
                    selected: !self.app_page
                        && self.selected.as_deref() == Some(record.name.as_str()),
                }
                .node(base + SELECT),
            );
        }
        if records.is_empty() {
            children.push(
                Weak {
                    text: "No Tools in the folder.".into(),
                }
                .node(0),
            );
        }
        children.push(Separator.node(0));
        children.push(
            Selectable {
                label: "cozy-tools settings".into(),
                selected: self.app_page,
            }
            .node(APP_PAGE),
        );
        Node::container(
            Layout::Panel {
                side: PanelSide::Left,
            },
            vec![Node::container(Layout::Vertical, children)],
        )
    }

    fn detail_panel(&mut self) -> Node {
        let mut children = Vec::new();
        if let Some(notice) = &self.notice {
            children.push(
                Weak {
                    text: notice.clone(),
                }
                .node(0),
            );
        }
        for file in &self.offered {
            children.push(
                Weak {
                    text: format!("A newer built-in {file} is beside yours as {file}.new."),
                }
                .node(0),
            );
        }
        if self.app_page {
            children.push(
                Heading {
                    text: "cozy-tools".into(),
                }
                .node(0),
            );
            children.extend(self.app_section());
            return Node::container(
                Layout::Panel {
                    side: PanelSide::Central,
                },
                vec![Node::container(
                    Layout::Scroll,
                    vec![Node::container(Layout::Vertical, children)],
                )],
            );
        }
        let selected = self.selected.clone();
        let record = selected
            .as_ref()
            .and_then(|name| self.control.records().into_iter().find(|r| &r.name == name));
        if let Some(record) = record {
            let index = self
                .rows
                .iter()
                .position(|n| n == &record.name)
                .unwrap_or(0) as u32;
            let base = ROWS + index * 10;
            children.push(
                Heading {
                    text: record.name.clone(),
                }
                .node(0),
            );
            let mut specs = Vec::new();
            match self.manifest(&record.name) {
                Ok(manifest) => {
                    specs = manifest.settings.clone();
                    if !manifest.description.is_empty() {
                        children.push(
                            Label {
                                text: manifest.description.clone(),
                            }
                            .node(0),
                        );
                    }
                    let unknown = self.consent.unknown(&manifest);
                    if !unknown.is_empty() {
                        children.push(
                            Weak {
                                text: format!(
                                    "Requests unknown capabilities: {}",
                                    unknown.join(", ")
                                ),
                            }
                            .node(0),
                        );
                    }
                    if self.consent.status(&record.name, &manifest) == Status::Pending {
                        children.push(self.consent.prompt(&record.name, &manifest, base + PROMPT));
                    }
                }
                Err(err) => children.push(Label { text: err }.node(0)),
            }
            let mut overview = Vec::new();
            overview.push(
                Checkbox {
                    label: "Enabled".into(),
                    checked: self.settings.enabled(&record.name),
                }
                .node(base + ENABLE),
            );
            if let Some(error) = &record.last_error {
                overview.push(
                    Strong {
                        text: "Last error".into(),
                    }
                    .node(0),
                );
                overview.push(
                    Label {
                        text: error.clone(),
                    }
                    .node(0),
                );
            }
            overview.push(Strong { text: "Log".into() }.node(0));
            for line in record.log.iter().rev().take(100) {
                overview.push(
                    Label {
                        text: format!("[{}] {}", line.level, line.text),
                    }
                    .node(0),
                );
            }
            if specs.is_empty() {
                children.push(Separator.node(0));
                children.extend(overview);
            } else {
                let settings = self.settings_section(&record.name, index, &specs);
                children.push(Node::Container {
                    id: base + PAGES,
                    layout: Layout::Tabs,
                    children: vec![page("Overview", overview), page("Settings", settings)],
                });
            }
        }
        // The whole page scrolls: the settings alone outgrow the window.
        Node::container(
            Layout::Panel {
                side: PanelSide::Central,
            },
            vec![Node::container(
                Layout::Scroll,
                vec![Node::container(Layout::Vertical, children)],
            )],
        )
    }
}

impl ToolsWindow {
    /// The app's settings page: version, starting, updates, and installation
    /// (UC-INSTALL, UC-UPDATE).
    fn app_section(&mut self) -> Vec<Node> {
        while let Ok(state) = self.updates.results.try_recv() {
            if state == UpdateState::Installed {
                self.notice = Some(match installation::register() {
                    Ok(()) => "Installed. Start cozy-tools from your application list.".into(),
                    Err(err) => format!("Installed, but not added to the application list: {err}"),
                });
            }
            self.update = Some(state);
        }
        let mut nodes = vec![Weak {
            text: format!("{} {}", installation::NAME, installation::VERSION),
        }
        .node(0)];
        if cfg!(windows) {
            let app = self.settings.app();
            nodes.push(
                Checkbox {
                    label: "Start when I sign in".into(),
                    checked: app.autostart,
                }
                .node(AUTOSTART),
            );
            nodes.push(
                Checkbox {
                    label: "Start in the tray".into(),
                    checked: app.start_minimized,
                }
                .node(START_MINIMIZED),
            );
        }
        if !installation::running_installed() {
            nodes.push(Button::new("Install").node(INSTALL));
            return nodes;
        }
        match &self.update {
            Some(UpdateState::Available(version)) => {
                nodes.push(Button::new(format!("Update to {version}")).node(STAGE_UPDATE))
            }
            Some(UpdateState::Staged(version)) => nodes.push(
                Label {
                    text: format!("{version} is ready; restart the app to use it."),
                }
                .node(0),
            ),
            Some(UpdateState::UpToDate) => {
                nodes.push(
                    Weak {
                        text: "Up to date.".into(),
                    }
                    .node(0),
                );
                nodes.push(Button::new("Check for updates").node(CHECK_UPDATE));
            }
            Some(UpdateState::Failed(reason)) => {
                nodes.push(
                    Label {
                        text: format!("Update failed: {reason}"),
                    }
                    .node(0),
                );
                nodes.push(Button::new("Check for updates").node(CHECK_UPDATE));
            }
            _ => nodes.push(Button::new("Check for updates").node(CHECK_UPDATE)),
        }
        if installation::is_registered() {
            nodes.push(Button::new("Unregister").node(UNREGISTER));
        }
        nodes
    }

    /// Starting with the session, and starting in the tray.
    fn set_startup(&mut self, id: u32, on: bool) {
        let mut app = self.settings.app();
        if id == AUTOSTART {
            app.autostart = on;
        } else {
            app.start_minimized = on;
        }
        self.notice = match crate::installation::set_autostart(app.autostart, app.start_minimized) {
            Ok(()) => self
                .settings
                .set_app(AppSettings { ..app })
                .err()
                .map(|err| format!("Could not save settings: {err}")),
            Err(err) => Some(format!("Could not change the startup entry: {err}")),
        };
    }

    fn app_action(&mut self, id: u32) {
        match id {
            CHECK_UPDATE => {
                self.update = None;
                let _ = self.updates.requests.send(Action::Check);
            }
            STAGE_UPDATE => {
                let _ = self.updates.requests.send(Action::Stage);
            }
            INSTALL => {
                self.notice = Some("Installing...".into());
                let _ = self.updates.requests.send(Action::Install);
            }
            UNREGISTER => {
                self.notice = Some(match installation::unregister() {
                    Ok(()) => format!(
                        "Removed from the application list. Delete {} to finish; your Tools folder stays.",
                        installation::install_dir().unwrap_or_default().display()
                    ),
                    Err(err) => format!("Could not unregister: {err}"),
                });
            }
            _ => {}
        }
    }
}

/// `alt+shift+left` as `Alt + Shift + Left`.
fn pretty_keys(text: &str) -> String {
    text.split('+')
        .map(|part| {
            if part == "capslock" {
                return "Caps Lock".to_string();
            }
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<String>>()
        .join(" + ")
}

/// The section a setting is listed under.
fn section_of(setting: &Setting) -> &str {
    if setting.section.is_empty() {
        GENERAL
    } else {
        &setting.section
    }
}

/// The sections of a Tool's settings, in the order they first appear.
fn section_names(specs: &[Setting]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for setting in specs {
        if !names.iter().any(|name| name == section_of(setting)) {
            names.push(section_of(setting).to_string());
        }
    }
    names
}

impl UiView for ToolsWindow {
    fn init(&mut self, ctx: &mut bones_kernel::bus::ModuleContext) -> Result<(), String> {
        ctx.subscribe(bones_kernel::messages::instance::Launched::TOPIC);
        self.window = ctx.get_service::<WindowControl>().cloned();
        self.exit = ctx.get_service::<ExitRequest>().cloned();
        ctx.subscribe(bones_kernel::messages::tray::Selected::TOPIC);
        if let Some(bus) = ctx.get_service::<bones_kernel::bus::Bus>() {
            Self::publish_tray_menu(bus);
        }
        Ok(())
    }

    fn on_message(&mut self, envelope: &bones_kernel::bus::Envelope) {
        if envelope.topic == bones_kernel::messages::tray::Selected::TOPIC {
            use bones_kernel::messages::DecodeMessage;
            if let Ok(pick) = bones_kernel::messages::tray::Selected::decode(&envelope.payload) {
                let id = pick.id.to_string();
                self.on_tray_pick(&id);
            }
            return;
        }
        // A later launch handed over to this copy: bring the window back,
        // unless it was only the session starting the app again.
        if envelope.topic == bones_kernel::messages::instance::Launched::TOPIC {
            use bones_kernel::messages::DecodeMessage;
            let quiet = bones_kernel::messages::instance::Launched::decode(&envelope.payload)
                .is_ok_and(|launch| launch.args.contains(&"--minimized"));
            if !quiet {
                self.show_window();
            }
        }
    }

    fn on_event(&mut self, event: Event) {
        let id = match &event {
            Event::Clicked { id }
            | Event::Toggled { id, .. }
            | Event::ValueChanged { id, .. }
            | Event::Selected { id, .. }
            | Event::Changed { id, .. } => *id,
            _ => return,
        };
        match id {
            id if id >= SETTINGS => self.setting_event(&event),
            RELOAD => self.reload_all(),
            OPEN_FOLDER => {
                let _ = std::fs::create_dir_all(&self.tools_dir);
                if let Err(err) = open::that(&self.tools_dir) {
                    self.notice = Some(format!("Could not open the folder: {err}"));
                }
            }
            CHECK_UPDATE | STAGE_UPDATE | INSTALL | UNREGISTER => self.app_action(id),
            APP_PAGE => self.app_page = true,
            AUTOSTART | START_MINIMIZED => {
                if let Event::Toggled { on, .. } = event {
                    self.set_startup(id, on);
                }
            }
            id if id >= ROWS => {
                let index = ((id - ROWS) / 10) as usize;
                let Some(tool) = self.rows.get(index).cloned() else {
                    return;
                };
                let base = ROWS + index as u32 * 10;
                if let Some(answer) = PromptAnswer::from_event(base + PROMPT, &event) {
                    self.answer(&tool, answer);
                } else if id == base + ENABLE {
                    if let Event::Toggled { on, .. } = event {
                        self.set_enabled(&tool, on);
                    }
                } else if id == base + SELECT {
                    self.app_page = false;
                    self.selected = Some(tool);
                }
            }
            _ => {}
        }
    }

    fn view(&mut self, _frame: &mut Frame<'_>) -> Spec {
        self.poll_recording();
        self.apply_settled();
        let list = self.list_panel();
        let detail = self.detail_panel();
        Spec {
            root: Root::Screen,
            body: Node::container(Layout::Vertical, vec![list, detail]),
        }
    }
}

/// A page of a `Tabs` container: its title, then its content.
fn page(title: &str, content: Vec<Node>) -> Node {
    let mut children = vec![Strong { text: title.into() }.node(0)];
    children.extend(content);
    Node::container(Layout::Vertical, children)
}
