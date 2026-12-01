# <img src="apps/cozy-tools/assets/icon.png" alt="" height="40"> Cozy Tools

[![build](https://github.com/an-dr/cozy-tools/actions/workflows/build.yml/badge.svg)](https://github.com/an-dr/cozy-tools/actions/workflows/build.yml) [![release](https://img.shields.io/github/v/release/an-dr/cozy-tools)](https://github.com/an-dr/cozy-tools/releases/latest) [![license](https://img.shields.io/github/license/an-dr/cozy-tools)](LICENSE) [![Powered by bones](https://img.shields.io/badge/powered%20by-bones-e8e2d4?labelColor=2b2b2b)](https://github.com/an-dr/bones) [![AI Level 3](https://ai-level.dev/badge/standard/3.svg)](https://ai-level.dev/level-3)

Extensible desktop tools for Windows and Linux, built on [bones](https://github.com/an-dr/bones), where each **Tool** is a Lua script you edit and reload with one button.

![The Tools window with the tiler asking to use global shortcuts, draw on the desktop, and manage windows](docs/media/tools-window.png)

## Why

Desktop utilities such as a tiling window manager are usually compiled programs: changing how one behaves means a rebuild or waiting for a feature. In Cozy Tools each Tool is a Lua script in your own folder, so you change it in any text editor and press Reload all. A Tool runs in a sandbox and only gets the capabilities you allow, so a broken or hostile script cannot take the desktop down. The first Tool is a tiling window manager for Windows.

## Install

Releases are published from version tags. Windows x64 or ARM64, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/an-dr/cozy-tools/main/scripts/install.ps1 | iex
```

Linux x64 with glibc 2.35 or newer, which also needs `curl` and `unzip`:

```sh
curl -fsSL https://raw.githubusercontent.com/an-dr/cozy-tools/main/scripts/install.sh | sh
```

Both verify the download's checksum, install into `~/.cozy-tools`, and add the app with its icon to your application list.

## Quickstart

1. Start Cozy Tools. The Tools window lists your Tools; on Windows a tray icon brings it back.
2. Select the tiler and press **Allow** to grant what it asks for.
3. Open a few windows: the tiler arranges them on each monitor.

Default tiler hotkeys: `Alt+Arrow` moves focus, `Alt+Shift+Arrow` swaps with the neighbour, `Alt+Shift+Space` toggles floating.

## Features

- **Tools in Lua:** each Tool is a folder with `init.lua` and a `manifest.toml`. Edit, save, press Reload all. A broken edit keeps the previous version running and shows the error with file and line.
- **Sandboxed:** a Tool reaches the system only through the bones message bus, under a time budget. A Tool that hangs or floods the bus is stopped and the rest keep running.
- **You approve what a Tool may do:** a Tool asks for capabilities such as moving windows or global hotkeys, and runs only with the ones you allow.
- **Tiler (Windows):** a dwindle layout on each monitor, with a configurable gap, a minimum tile size below which a new window floats, hotkeys to move focus, swap windows and toggle floating, and a border around the focused window.
- **Self-updating:** installs per user, with no administrator rights, and never touches your Tools folder.

## Configuration

- **App:** Start with Windows, Start in the tray, and updates are on the **cozy-tools settings** page, below the list of Tools.
- **A Tool:** each Tool's **Settings** in the Tools window hold what its manifest declares; for the tiler, the gap, minimum size, active window frame (on or off, colour, thickness, corners), and hotkeys. Changes apply a moment after you make them.
- **Tools folder:** `%APPDATA%\cozy-tools\tools` on Windows and `~/.config/cozy-tools/tools` on Linux; set `COZY_TOOLS_TOOLS_DIR` to use another. [crates/cozy-tools-tools/README.md](crates/cozy-tools-tools/README.md) describes a Tool's files.

If the tiler places a window wrongly, turn on **Trace window positions** under the tiler's **Settings → Diagnostics**, reproduce the problem, and turn it off. The app writes every window event the system reported and every move the tiler requested, one JSON object per line, to `%LOCALAPPDATA%\cozy-tools\window-trace.jsonl` (`~/.local/share/cozy-tools/window-trace.jsonl` on Linux). Window titles are included, so check the file before you share it. Tracing is off by default and stays on across restarts until you turn it off.

## Not yet supported

- On Linux the core and the Tools window work, but the tiler reports that window management is not supported, and there is no tray icon.

## Development

```sh
git clone --recurse-submodules https://github.com/an-dr/cozy-tools
cd cozy-tools
cargo run -p cozy-tools
```

Needs a Rust toolchain, a C and C++ compiler, CMake, and Ninja, because bones builds SDL3 and mlua builds Luau from source. On Linux, run `cargo xtask linux-packages` inside `vendor/bones` to list the packages it also needs.

Run the tests with `cargo test --workspace`. To package and publish, see [docs/releasing.md](docs/releasing.md).

With [just](https://github.com/casey/just) installed, `just` lists shortcuts for these commands: `just run`, `just test`, `just check` for the checks CI runs, `just package` for a release zip, `just dist` to unpack this machine's release into `dist/` and run it from there, and others.

### Repository map

| Path                        | Holds                                                                |
| --------------------------- | -------------------------------------------------------------------- |
| `apps/cozy-tools`           | The app: composition, Tools window, tray, installation, and its icon |
| `apps/cozy-tools-launcher`  | The stable entry point that starts the newest installed version      |
| `crates/cozy-tools-tools`   | The built-in Lua Tools, starting with the tiler                      |
| `crates/cozy-tools-desktop` | Windows, monitors, hotkeys, and overlays on the bus                  |
| `crates/bones-module-lua`   | The Lua host that runs Tools as bus guests                           |
| `crates/bones-consent`      | Capability requests and the user's answers                           |
| `xtask`                     | Release packaging                                                    |
| `vendor/bones`              | The bones engine, as a git submodule                                 |

## Documentation

Start at [docs/index.md](docs/index.md) for use cases, architecture, and decisions.

## Contributing

Report problems and ideas in [GitHub issues](https://github.com/an-dr/cozy-tools/issues).

## License

MIT. See [LICENSE](LICENSE). The app icon is [Tools](https://icons8.com/icon/tools) by [Icons8](https://icons8.com).

## Status

Actively maintained.
