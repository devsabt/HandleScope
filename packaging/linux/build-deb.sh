#!/usr/bin/env bash
# Builds a .deb for the machine's architecture. Run from anywhere.
# Needs: dpkg-dev. Set MAINTAINER="Your Name <you@example.com>".
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
id=app.handlescout.Handlescout
maintainer="${MAINTAINER:-Handlescout developer <noreply@example.com>}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
arch="$(dpkg --print-architecture)"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

cargo build --release --locked -p handlescout-app
binary="${CARGO_TARGET_DIR:-target}/release/handlescout"

install -Dm755 "$binary" "$stage/pkg/usr/bin/handlescout"
install -Dm644 "packaging/linux/$id.desktop" "$stage/pkg/usr/share/applications/$id.desktop"
install -Dm644 "packaging/linux/$id.svg" \
    "$stage/pkg/usr/share/icons/hicolor/scalable/apps/$id.svg"

# Ask dpkg which system libraries the binary actually needs.
mkdir -p "$stage/shlibs/debian"
touch "$stage/shlibs/debian/control"
depends="$(cd "$stage/shlibs" && dpkg-shlibdeps -O "$stage/pkg/usr/bin/handlescout" \
    | sed 's/^shlibs:Depends=//')"

mkdir -p "$stage/pkg/DEBIAN"
cat > "$stage/pkg/DEBIAN/control" <<CONTROL
Package: handlescout
Version: $version
Architecture: $arch
Maintainer: $maintainer
Depends: $depends, adwaita-icon-theme
Recommends: gnome-keyring
Section: net
Priority: optional
Description: Find consistent usernames across platforms
 Checks GitHub, X, Instagram, LinkedIn and YouTube where their official
 APIs allow it, and links to the profile where they do not.
CONTROL

mkdir -p dist
dpkg-deb --root-owner-group --build "$stage/pkg" "dist/handlescout_${version}_${arch}.deb"
