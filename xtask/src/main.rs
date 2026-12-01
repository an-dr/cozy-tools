//! `cargo xtask package --platform <p> [--target <triple>] [--tag v<version>]`
//! builds a release and writes `release/cozy-tools-<version>-<p>.zip` with the
//! `cozy-tools-<p>.json` manifest the self-updater reads.
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};
use zip::{write::SimpleFileOptions, ZipWriter};

const PLATFORMS: [&str; 3] = ["windows-x64", "windows-arm64", "linux-x64"];
const BINARIES: [&str; 2] = ["cozy-tools-app", "cozy-tools-launcher"];
const REPOSITORY: &str = "an-dr/cozy-tools";

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() {
    if let Err(error) = run() {
        eprintln!("xtask: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("package") {
        return Err(
            "usage: cargo xtask package --platform <platform> [--target <triple>] [--tag <tag>]"
                .into(),
        );
    }
    let option = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let platform = option("--platform").ok_or("--platform is required")?;
    if !PLATFORMS.contains(&platform.as_str()) {
        return Err(format!("unsupported platform {platform}; use one of {PLATFORMS:?}").into());
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let workspace = app_version(&fs::read_to_string(root.join("Cargo.toml"))?)?;
    let version = match option("--tag") {
        Some(tag) => release_version(&workspace, &tag)?,
        None => workspace,
    };
    let tag = format!("v{version}");
    let target = option("--target");
    build(&root, target.as_deref(), &version)?;
    let bin_dir = match &target {
        Some(triple) => root.join("target").join(triple).join("release"),
        None => root.join("target/release"),
    };
    let suffix = if platform.starts_with("windows") {
        ".exe"
    } else {
        ""
    };
    let output = root.join("release");
    fs::create_dir_all(&output)?;
    let zip_name = format!("cozy-tools-{version}-{platform}.zip");
    let zip_path = output.join(&zip_name);
    write_zip(&bin_dir, suffix, &zip_path)?;
    let mut hash = Sha256::new();
    io::copy(&mut File::open(&zip_path)?, &mut hash)?;
    let sha256 = format!("{:x}", hash.finalize());
    let manifest = serde_json::json!({
        "version": version,
        "url": format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{zip_name}"),
        "sha256": sha256,
    });
    fs::write(
        output.join(format!("cozy-tools-{platform}.json")),
        serde_json::to_string_pretty(&manifest)?,
    )?;
    println!("{}", zip_path.display());
    Ok(())
}

fn build(root: &Path, target: Option<&str>, version: &str) -> Result {
    let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    // The app reports this version, so a release candidate's build says so.
    cargo.env("COZY_TOOLS_VERSION", version);
    cargo.current_dir(root).args([
        "build",
        "--release",
        "-p",
        "cozy-tools",
        "-p",
        "cozy-tools-launcher",
    ]);
    if let Some(triple) = target {
        cargo.args(["--target", triple]);
    }
    if !cargo.status()?.success() {
        return Err("cargo build failed".into());
    }
    Ok(())
}

fn write_zip(bin_dir: &Path, suffix: &str, path: &Path) -> Result {
    let mut zip = ZipWriter::new(File::create(path)?);
    // Linux needs the execute bit to survive the archive.
    let options = SimpleFileOptions::default().unix_permissions(0o755);
    for name in BINARIES {
        let file = format!("{name}{suffix}");
        zip.start_file(file.as_str(), options)?;
        io::copy(&mut File::open(bin_dir.join(&file))?, &mut zip)?;
    }
    zip.finish()?;
    Ok(())
}

fn app_version(manifest: &str) -> Result<String> {
    manifest
        .lines()
        .find_map(|line| line.strip_prefix("version = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .map(String::from)
        .ok_or_else(|| "no version in the workspace manifest".into())
}

/// The version a release tag builds: `v<workspace>` itself, or a pre-release of
/// it such as `v<workspace>-rc.1`. Any other tag is refused.
fn release_version(workspace: &str, tag: &str) -> Result<String> {
    let refuse = || {
        format!("release tag {tag} must be v{workspace} or a pre-release of it, such as v{workspace}-rc.1")
    };
    let version = tag.strip_prefix('v').ok_or_else(refuse)?;
    let matches = version == workspace
        || version
            .strip_prefix(workspace)
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(|pre| !pre.is_empty());
    if matches {
        Ok(version.to_string())
    } else {
        Err(refuse().into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_package_version() {
        assert_eq!(
            app_version("[package]\nname = \"a\"\nversion = \"1.2.3\"\n").unwrap(),
            "1.2.3"
        );
        assert!(app_version("[package]\n").is_err());
    }

    #[test]
    fn a_tag_builds_its_own_version() {
        assert_eq!(release_version("0.2.0", "v0.2.0").unwrap(), "0.2.0");
        assert_eq!(
            release_version("0.2.0", "v0.2.0-rc.1").unwrap(),
            "0.2.0-rc.1"
        );
    }

    #[test]
    fn a_tag_of_another_version_is_refused() {
        for tag in [
            "0.2.0",
            "v0.3.0",
            "v0.3.0-rc.1",
            "v0.2.0-",
            "v0.2.01",
            "v0.2.0.1",
        ] {
            assert!(release_version("0.2.0", tag).is_err(), "{tag}");
        }
    }
}
