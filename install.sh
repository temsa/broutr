#!/bin/sh
set -eu
cd -P -- "$(dirname -- "$0")"

bin="$HOME/.local/bin/broutr"
data_home=${XDG_DATA_HOME:-"$HOME/.local/share"}
case "$data_home" in /*) ;; *) data_home="$HOME/.local/share" ;; esac
applications="$data_home/applications"
icons="$data_home/icons/hicolor"
icon="$icons/scalable/apps/broutr.svg"

if [ -f Cargo.toml ]; then
    cargo build --release --locked
    executable=target/release/broutr
else
    executable=./broutr  # Prebuilt release bundle.
fi
install -Dm755 "$executable" "$bin"
install -Dm644 assets/broutr.svg "$icon"

# Exec is parsed first as a desktop-entry string, then as a quoted command.
exec_path=$(printf '%s' "$bin" | sed -e 's/\\/\\\\\\\\/g' -e 's/["`$]/\\\\&/g' -e 's/%/%%/g')
mkdir -p "$applications"
cat > "$applications/broutr.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=broutr
Comment=Choose a browser profile for web links
Icon=broutr
Exec="$exec_path" --desktop -- %u
Terminal=false
NoDisplay=true
MimeType=x-scheme-handler/http;x-scheme-handler/https;
DESKTOP
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$applications"
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -f -t "$icons"
fi
printf '%s\n' "Installed $bin" "Installed $icon" "Installed $applications/broutr.desktop" 'Default handlers left unchanged. See README.md to enable.'
