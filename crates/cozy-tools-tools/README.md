# Built-in Tools

The Tools that ship with cozy-tools. On first run the app copies each into your Tools folder, where it is yours to edit; press Reload all in the Tools window to apply a change. A file you edited is never overwritten: a newer built-in version is put beside it as `<file>.new`.

| Tool | Does | Asks for |
| --- | --- | --- |
| [tiler](tiler/) | Tiles windows on each monitor in a dwindle layout, with gaps, a minimum tile size below which windows float, keyboard focus and swap, and a focus border. Windows only. | windows, hotkeys, overlays |

A Tool is a folder with `init.lua` and a `manifest.toml` listing the capabilities it asks for and its settings.

The settings are `[[settings]]` tables with a dotted `key`, a `type` (`bool`, `int`, `number`, `string`, `color`, `choice`, `keys`), and a `default`; `label`, `description`, `section`, `min`, `max`, `unit` (shown after a number), and `options` are optional. The Tools window draws a control for each, and `init.lua` reads the values, nested by the dots in the keys, from the global `config`. A `config.lua` returning a table is still read beneath them for undeclared keys. The Lua API is in [bones' Lua host](../../vendor/bones/crates/bones-kernel/bones-module-lua/README.md); the window topics are bones' `window-manager/*`, described in [its window manager](../../vendor/bones/crates/bones-kernel/bones-module-window-manager/README.md) and read with `bones.messages.decode`.
