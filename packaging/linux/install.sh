#!/bin/sh
# Installs FeStar for the current user (no root needed).
set -e
here="$(cd "$(dirname "$0")" && pwd)"
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor/256x256/apps"
mkdir -p "$bin" "$apps" "$icons"
install -m 755 "$here/festar" "$bin/festar"
install -m 644 "$here/festar.png" "$icons/festar.png"
sed "s|^Exec=.*|Exec=$bin/festar|" "$here/festar.desktop" > "$apps/festar.desktop"
echo "FeStar installed. Start it from your applications menu, or run: $bin/festar"
