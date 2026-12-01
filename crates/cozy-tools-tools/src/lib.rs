//! The built-in Tools that ship with the app, embedded as text. The app
//! copies them into the user's Tools folder; this crate only owns the files.

/// A built-in Tool: its folder name and its files as (name, contents).
pub struct Tool {
    pub name: &'static str,
    pub files: &'static [(&'static str, &'static str)],
}

/// Every built-in Tool.
pub const BUILTINS: &[Tool] = &[Tool {
    name: "tiler",
    files: &[
        (
            "manifest.toml",
            include_str!("../tools/tiler/manifest.toml"),
        ),
        ("init.lua", include_str!("../tools/tiler/init.lua")),
    ],
}];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_manifest_and_an_entry_script() {
        for tool in BUILTINS {
            let names: Vec<_> = tool.files.iter().map(|(name, _)| *name).collect();
            assert!(
                names.contains(&"manifest.toml"),
                "{} lacks manifest.toml",
                tool.name
            );
            assert!(names.contains(&"init.lua"), "{} lacks init.lua", tool.name);
        }
    }
}
