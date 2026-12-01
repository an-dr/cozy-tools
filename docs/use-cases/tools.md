# Tools

Seeing, changing, reloading, and trusting Tools. A Tool is a Lua script with its manifest, in its own folder inside the user's Tools folder.

## UC-TOOLS-01: See and control my Tools

- **Actor**: Desktop user.
- **Goal**: Know which Tools are installed and turn each on or off.
- **Flow**: Open the Tools window, from the tray icon on Windows. It lists every Tool with its state (running, stopped, faulted, waiting for permission), and each Tool has an enable switch.
- **Success**: A disabled Tool stops at once and stays stopped after a restart. An enabled one starts.

## UC-TOOLS-06: Keep it in the tray

- **Actor**: Desktop user.
- **Goal**: Have the app running without a window in the way.
- **Flow**: Close the Tools window: the app keeps running in the tray, and so do its Tools. Choose Show Tools in the tray menu, or launch the app again to bring the window back; Quit in the tray menu ends it. On the cozy-tools settings page of the Tools window, Start when I sign in starts the app with the user's session on Windows and Linux, and Start in the tray makes that start open no window.
- **Success**: Closing the window never stops the Tools. A second launch never opens a second copy; it shows the running one, except when it is the startup entry starting an app that already runs. Quit stops everything.

## UC-TOOLS-02: Change a Tool and reload it

- **Actor**: Tool author.
- **Goal**: See an edit to a Tool's code or config take effect without restarting the app.
- **Flow**: Edit `init.lua` or `manifest.toml` in the Tool's folder, save, and press Reload all in the Tools window or the tray menu.
- **Success**: The Tool runs the new code. If the new version fails to load, the previous one keeps running and the Tools window shows the error with file and line.

## UC-TOOLS-03: Find out why a Tool failed

- **Actor**: Tool author.
- **Goal**: Fix a broken Tool.
- **Flow**: Open the Tool in the Tools window.
- **Success**: Its log and its last error are shown: a Lua error with file and line, a refused permission naming the topic, or a quarantine naming the exceeded budget. A faulted Tool never stops other Tools or the app.

## UC-TOOLS-04: Approve what a Tool may do

- **Actor**: Desktop user.
- **Goal**: Run a Tool only with the powers I agreed to.
- **Flow**: A new Tool, or one whose manifest asks for more than before, waits in the Tools window until the user reviews the requested capabilities (for example "move and resize windows", "global hotkeys") and allows or refuses them.
- **Success**: The Tool runs only with approved capabilities. Anything it was not granted is refused and logged. The decision is remembered until the request changes.

## UC-TOOLS-05: Adjust a Tool's settings

- **Actor**: Desktop user.
- **Goal**: Change a Tool's options.
- **Flow**: Select the Tool in the Tools window and open its Settings tab. The settings are grouped in sub-tabs by the section each declares in its manifest, one card per setting: a switch, a slider, a choice, a hotkey recorder (click it, then press the keys; Esc cancels, Delete unbinds; a combination another setting uses is refused), or a colour picker (a swatch, a hex field, preset colours, and hue, saturation, and brightness sliders). Reset all settings to defaults clears every choice.
- **Success**: The Tool reloads with the new value a moment after the change and the choice is remembered across restarts. An invalid value in a text field is explained under it and is not applied, so the Tool keeps its previous setting.
