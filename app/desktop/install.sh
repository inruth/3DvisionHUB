#!/usr/bin/env bash
# Adds Sensorloom Studio to the app menu and ~/Desktop (click to open; pin it to the dock from there).
#   In a release (binaries in <release>/bin): uses them as they are.
#   In a git checkout: builds the release binaries first (cargo build --release).
# Usage: app/desktop/install.sh [--no-build] [--uninstall]
set -euo pipefail
here="$(cd "$(dirname "$(readlink -f "$0")")" && pwd)"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"
desktop="$apps/loom-studio.desktop"
dd="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"

build=1; uninstall=0
while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) build=0 ;;
    --uninstall) uninstall=1 ;;
    -h|--help) sed -n '2,5p' "$0"; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

# launchers of the app's earlier name (GSP Studio)
rm -f "$apps/gsp-studio.desktop" "$icons/gsp-studio.svg" "$dd/gsp-studio.desktop"

if [ "$uninstall" = 1 ]; then
  rm -f "$desktop" "$icons/loom-studio.svg" "$dd/loom-studio.desktop"
  update-desktop-database "$apps" 2>/dev/null || true
  echo "removed Sensorloom Studio launcher"; exit 0
fi

root="$(cd "$here/../.." && pwd)"
if [ -x "$root/bin/loom-studio" ]; then           # release: prebuilt binaries
  [ -f "$root/VERSION" ] && echo "release $(head -1 "$root/VERSION") in $root"
elif [ "$build" = 1 ]; then                      # git checkout
  (cd "$here/.." && cargo build --release)
fi
exec_line="\"$here/loom-studio-launch\""

mkdir -p "$apps" "$icons"
install -m 644 "$here/loom-studio.svg" "$icons/loom-studio.svg"
cat > "$desktop" <<DESK
[Desktop Entry]
Type=Application
Name=Sensorloom Studio
GenericName=3D Gaussian splats from sensor rigs
Comment=Configure, start and watch 3D Gaussian Splatting pipeline runs
Exec=$exec_line
Path=$root
Icon=loom-studio
Terminal=false
Categories=Graphics;3DGraphics;
Keywords=3dgs;gaussian;splatting;colmap;pipeline;
StartupWMClass=loom-studio
StartupNotify=true
DESK
chmod 644 "$desktop"
desktop-file-validate "$desktop" 2>/dev/null || true
update-desktop-database "$apps" 2>/dev/null || true
gtk-update-icon-cache -q "${icons%/scalable/apps}" 2>/dev/null || true

# Desktop shortcut too, if there is a Desktop folder
if [ -d "$dd" ] && [ "$dd" != "$HOME" ]; then
  install -m 755 "$desktop" "$dd/loom-studio.desktop"
  gio set "$dd/loom-studio.desktop" metadata::trusted true 2>/dev/null || true
fi
echo "installed: $desktop"
echo "Open it from the app grid (search 'Sensorloom Studio'); right-click > Pin to Dash to keep it in the dock."
