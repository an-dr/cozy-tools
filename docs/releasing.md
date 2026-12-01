# Building and releasing

`cargo xtask package --platform <windows-x64|windows-arm64|linux-x64>` builds a release and writes the zip and its update manifest to `release/`. It builds for the machine it runs on unless given `--target <triple>`.

Work lands on `dev`; `main` holds released versions only. The root `Cargo.toml` holds the version being released, never a pre-release part; a release candidate exists only as a tag. A release goes in three steps:

1. On `dev`, add the version's section to [CHANGELOG.md](../CHANGELOG.md), set the version in `[workspace.package]` of the root `Cargo.toml`, such as `0.1.0`, and push a release candidate tag such as `v0.1.0-rc.1`.
2. Try the pre-release. Another candidate is a new tag on a later commit, `v0.1.0-rc.2`.
3. Merge `dev` into `main` through a pull request with a merge commit, titled `Merge release 0.1.0 from dev`, and tag the merge commit `v0.1.0`. Never delete `dev`; the next release comes from it.

`cargo xtask package --tag <tag>` builds the version the tag names, so a candidate's app and update manifest report `0.1.0-rc.1`; a tag that is neither `v<version>` nor a pre-release of it fails the build.

```sh
git tag v0.1.0-rc.1 && git push origin v0.1.0-rc.1
# later, once the candidate passes:
gh pr create --base main --head dev --title "Merge release 0.1.0 from dev"
gh pr merge --merge
git switch main && git pull && git tag v0.1.0 && git push origin v0.1.0
```

The [build workflow](../.github/workflows/build.yml) tests and packages on all three platforms, then publishes a GitHub release with the version's CHANGELOG section as its notes; a tag with a pre-release part publishes a pre-release. Installed apps never update to a pre-release. Installed apps look for updates in the latest release of `an-dr/cozy-tools`, and the install scripts download from it, so the repository must be public for either to work.

Release builds for Linux run in an `ubuntu:22.04` container, so the binary runs on glibc 2.35 or newer whatever the CI runner ships. Do not move it to a newer image without raising the requirement in the README.

An update replaces the app in the install folder (`~/.cozy-tools`), never the Tools folder. A built-in Tool the user edited is left alone; its newer version is written beside it as `<file>.new`.
