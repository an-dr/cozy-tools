//! Embeds the app icon into the Windows executable. Explorer shows it, and
//! SDL takes the window's title-bar and taskbar icon from it, since bones
//! offers no way to set one. The launcher embeds the same icon itself.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .compile()
        .expect("failed to embed the Windows exe icon");
}
