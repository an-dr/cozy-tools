# Architecture

cozy-tools is a native desktop application that embeds the [bones](https://github.com/an-dr/bones) engine. It owns its binary and composes bones modules with modules of its own. It reads Tools from a folder in the user's home, controls the operating system through native modules, and updates itself from GitHub Releases.

```mermaid
flowchart LR
  user["Desktop user / Tool author"] --> app["cozy-tools"]
  app --> os["Operating system: windows, monitors, hotkeys"]
  app --> gh["GitHub Releases: updates"]
  app --> folder["Tools folder: Lua files the user edits"]
```

## Components

```mermaid
flowchart TD
  launcher["cozy-tools-launcher"] --> host
  host["cozy-tools: composition, Tools window, tray"] --> lua["bones lua: Lua guest host"]
  host --> consent["bones consent: requested to granted"]
  host --> desk["bones window-manager: windows, monitors, hotkeys, overlays"]
  host --> builtin["cozy-tools-tools: built-in Tools"]
  lua --> bones["vendor/bones: kernel, bus, ui, install, launcher"]
  consent --> bones
  desk --> bones
  tiler["Tool: tiler"] -. bus .-> lua
```

| Component | Responsibility | Use cases |
| --- | --- | --- |
| `apps/cozy-tools` | Composition root: composes bones and the modules below; owns the Tools window, where it shows consent prompts, and the tray menu, which bones' tray module shows (`bones_kernel::tray`); copies built-in Tools into the Tools folder and never overwrites a file the user edited | TOOLS, INSTALL |
| `apps/cozy-tools-launcher` | Stable entry point that starts the newest installed version | INSTALL, UPDATE |
| `crates/cozy-tools-tools` | The built-in Lua Tools, embedded for the app to copy into the Tools folder. First Tool, `tiler`: dwindle layout per monitor, gaps, the minimum-size float rule, hotkey actions, and the focus border; its settings are declared in its manifest ([ADR-007](adr/ADR-007-tools-declare-their-settings-and-the-app-draws-the-page.md)) | TILE |
| `xtask` | Packaging: a zip and an update manifest per platform ([ADR-006](adr/ADR-006-distribution-follows-crosswall.md)) | RELEASE |
| `vendor/bones` | Submodule: kernel, bus, ui module, install, launcher | all |

Dependencies point one way. The app depends on the modules, the modules depend only on bones, and Tools depend only on bus topics. The app runs Tools on bones' Lua host (`bones_kernel::lua`, bones ADR-051) and connects bones' consent library (`bones_kernel::consent`, bones ADR-050) to it, and composes bones' window manager (`bones_kernel::window_manager`, bones ADR-053), whose `window-manager/*` messages the tiler reads.

## Guarantees

- **Tools reach everything only through the bus.** A Tool has the four operations of a bones WASM extension (subscribe, publish, send, log) and draws only through `ui/spec` widget trees. It cannot open files, sockets, or processes: its Lua library is limited to pure computation.
- **A Tool cannot hang or crash the app.** Every call into a Tool runs under a time budget. A Tool that exceeds it, raises an error, or floods the bus is quarantined, and other Tools keep running.
- **Reload is atomic per Tool.** The replacement is loaded and initialised before the old instance shuts down. If it fails, the old instance keeps running. In-memory state does not survive a reload; a Tool persists what it needs through bones persistence.
- **Stopping a Tool releases what it owns.** Its hotkeys, subscriptions, overlays, and UI are released when it stops or reloads.
- **Permissions are granted, never self-declared.** A Tool's manifest only requests capabilities. The user's answer, recorded by bones' consent library, becomes the deny-list the composition root gives the Lua host.
- **Overlays never interfere.** An overlay takes no clicks, keyboard focus, or taskbar entry.
- **The user's files stay the user's.** An update replaces the installed app, never the Tools folder.
- **The frame thread never waits on the operating system.** The desktop module gathers OS events on its own thread and delivers them as bus messages.

## Platform support in v1

| Capability | Windows | Linux |
| --- | --- | --- |
| Core, Tools window, reload, consent | yes | yes |
| Tray icon | yes | on desktops with a StatusNotifierItem tray (KDE Plasma, COSMIC); elsewhere closing the window quits |
| Window management, hotkeys, overlays | yes | reported unsupported |
| Install and self-update | yes | yes |

The Tools folder is the user's configuration folder plus `cozy-tools/tools` (`%APPDATA%\cozy-tools\tools` on Windows, `~/.config/cozy-tools/tools` on Linux), outside the install folder, and `COZY_TOOLS_TOOLS_DIR` overrides it.

Wayland lets no ordinary client manage other applications' windows, so Linux tiling needs a backend per compositor. It is out of scope for v1.
