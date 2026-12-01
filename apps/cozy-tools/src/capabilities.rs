//! The powers the app guards, as the user reads them in a consent prompt.
//! Each covers the window manager's topics, and its endpoint, for it.
use bones_kernel::consent::Capability;

pub fn all() -> Vec<Capability> {
    vec![
        Capability::new(
            "windows",
            "See, move, resize, and focus your windows",
            &[
                // The snapshot endpoint, and every window and monitor message.
                "window-manager",
                "window-manager/window-*",
                "window-manager/drag*",
                "window-manager/monitors-changed",
                "window-manager/move",
                "window-manager/focus",
                "window-manager/minimize",
                "window-manager/restore",
                "window-manager/trace",
            ],
        ),
        Capability::new(
            "hotkeys",
            "Use global keyboard shortcuts",
            &[
                "window-manager/register-hotkey",
                "window-manager/unregister-hotkey",
                "window-manager/hotkey-pressed",
            ],
        ),
        Capability::new(
            "overlays",
            "Draw on top of the desktop",
            &[
                "window-manager/set-overlay",
                "window-manager/clear-overlay",
                "window-manager/overlay-clicked",
                "window-manager/menu",
                "window-manager/menu-chosen",
            ],
        ),
        Capability::new("os", "Open links, files, and dialogs", &["os/*", "files"]),
    ]
}
