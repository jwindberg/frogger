#!/bin/bash
# Puts Frogger in the desktop's app menu, for this user: its menu entry
# (from packaging/linux) and icon (from packaging/icon.png), pointing at the
# `frogger` binary installed by tools/install.sh.
set -euo pipefail

if [ "$(uname -s)" = "Darwin" ]; then
    echo "On a Mac, use tools/make_mac_app.sh instead." >&2
    exit 1
fi

cd "$(dirname "$0")/.."
bin=$(command -v frogger || true)
if [ -z "$bin" ] && [ -x "${CARGO_HOME:-$HOME/.cargo}/bin/frogger" ]; then
    bin="${CARGO_HOME:-$HOME/.cargo}/bin/frogger"
fi
if [ -z "$bin" ]; then
    echo "frogger isn't installed yet; run tools/install.sh first." >&2
    exit 1
fi

data="${XDG_DATA_HOME:-$HOME/.local/share}"
install -D -m 644 packaging/icon.png "$data/icons/hicolor/512x512/apps/frogger.png"
mkdir -p "$data/applications"
sed "s|^Exec=[^ ]*|Exec=$bin|" packaging/linux/io.github.jwindberg.Frogger.desktop \
    > "$data/applications/io.github.jwindberg.Frogger.desktop"

if command -v update-desktop-database >/dev/null; then
    update-desktop-database "$data/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null; then
    gtk-update-icon-cache -q -t "$data/icons/hicolor" || true
fi
echo "Frogger is in the app menu, running $bin."
