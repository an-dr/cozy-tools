//! Embeds the app icon into the launcher, the executable Explorer, the
//! taskbar, and Start Menu shortcuts point at. bones-launcher's own build
//! script only reaches its own binary, not this one.
fn main() {
    let icon = "../cozy-tools/assets/icon.ico";
    println!("cargo:rerun-if-changed={icon}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    winresource::WindowsResource::new()
        .set_icon(icon)
        .compile()
        .expect("failed to embed the launcher's Windows exe icon");
}
