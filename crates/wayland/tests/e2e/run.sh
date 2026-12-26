#!/bin/sh
# Runs the portal test in a headless GNOME Shell on Wayland with a session bus, settings and a
# runtime folder of its own. Pictures and logs stay in the folder named first, e2e by default.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../../.." && pwd)
mkdir -p "${1:-e2e}"
out=$(cd "${1:-e2e}" && pwd)
home=$(mktemp -d)
mkdir -m 700 "$home/run"
mkdir -p "$home/config/glib-2.0/settings" "$home/data/gnome-shell/extensions"
cp -r "$repo/linux/tests/shell-helper" "$home/data/gnome-shell/extensions/smoke-helper@knightsight.test"
cat > "$home/config/glib-2.0/settings/keyfile" <<'EOF'
[org/gnome/shell]
enabled-extensions=['smoke-helper@knightsight.test']
disable-extension-version-validation=true
welcome-dialog-last-shown-version='999'

[org/gnome/desktop/interface]
enable-hot-corners=false

[org/gnome/desktop/session]
idle-delay=uint32 0

[org/gnome/desktop/screensaver]
lock-enabled=false

[org/gnome/TextEditor]
restore-session=false
EOF

# Cargo and rustup keep finding their homes once HOME points elsewhere.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
unset DISPLAY
export HOME="$home" XDG_RUNTIME_DIR="$home/run" XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" \
  XDG_CACHE_HOME="$home/cache" XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=wayland-0 \
  GDK_BACKEND=wayland GSETTINGS_BACKEND=keyfile LANGUAGE=en E2E_OUT="$out" E2E_REPO="$repo"
exec dbus-run-session -- python3 "$here/driver.py"
