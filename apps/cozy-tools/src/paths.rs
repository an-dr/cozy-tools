//! Where the app keeps the user's Tools and its own data.
use std::path::PathBuf;

/// The user's Tools, one folder each. Outside the install folder, so
/// removing or updating the app never touches them (UC-INSTALL-02).
pub fn tools_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("COZY_TOOLS_TOOLS_DIR") {
        return dir.into();
    }
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("cozy-tools")
        .join("tools")
}

/// Settings, consent answers, and built-in bookkeeping.
pub fn data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("cozy-tools")
}
