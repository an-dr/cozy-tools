#!/bin/sh
# Installs the latest cozy-tools release for this user. Needs curl and unzip.
set -eu
base=https://github.com/an-dr/cozy-tools/releases/latest/download
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -fsSL "$base/cozy-tools-linux-x64.json" -o "$work/manifest.json"
url=$(sed -n 's/.*"url": *"\([^"]*\)".*/\1/p' "$work/manifest.json")
sha=$(sed -n 's/.*"sha256": *"\([^"]*\)".*/\1/p' "$work/manifest.json")
curl -fsSL "$url" -o "$work/cozy-tools.zip"
echo "$sha  $work/cozy-tools.zip" | sha256sum -c - >/dev/null
unzip -q "$work/cozy-tools.zip" -d "$work/app"
"$work/app/cozy-tools-app" --install
echo "cozy-tools is installed. Start it from your application list."
