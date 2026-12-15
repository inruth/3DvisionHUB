#!/usr/bin/env bash
# Adds GSP Studio to the app menu and ~/Desktop (click to open; pin it to the dock from there).
#   In the repo (app/desktop/install.sh): builds the release binaries first.
#   In a release tarball (./install.sh): uses the bundled binaries; needs the pipeline checkout
#   to run against, given with --root or GSP_ROOT.
# Usage: install.sh [--no-build] [--root DIR] [--uninstall]
set -euo pipefail
here="$(cd "$(dirname "$(readlink -f "$0")")" && pwd)"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"
desktop="$apps/gsp-studio.desktop"
dd="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"

build=1; uninstall=0; root="${GSP_ROOT:-}"
while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) build=0 ;;
    --uninstall) uninstall=1 ;;
    --root) root="${2:?--root needs a directory}"; shift ;;
    --root=*) root="${1#--root=}" ;;
    -h|--help) sed -n '2,7p' "$0"; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

if [ "$uninstall" = 1 ]; then
  rm -f "$desktop" "$icons/gsp-studio.svg" "$dd/gsp-studio.desktop"
  update-desktop-database "$apps" 2>/dev/null || true
  echo "removed GSP Studio launcher"; exit 0
fi

if [ -x "$here/bin/gsp-studio" ]; then          # release tarball
  if [ -z "$root" ]; then
    echo "release install needs the 3dgs-pipeline checkout: ./install.sh --root /path/to/3dgs-pipeline" >&2; exit 2
  fi
  root="$(cd "$root" && pwd)"
  if [ ! -d "$root/modules" ] || [ ! -d "$root/pipelines" ]; then
    echo "$root is not a 3dgs-pipeline checkout (no modules/ and pipelines/)" >&2; exit 2
  fi
  exec_line="env \"GSP_ROOT=$root\" \"$here/gsp-studio-launch\""
  [ -f "$here/VERSION" ] && echo "release $(head -1 "$here/VERSION"); pipeline checkout: $root"
else                                             # repo
  root="$(cd "$here/../.." && pwd)"
  [ "$build" = 0 ] || (cd "$here/.." && cargo build --release)
  exec_line="\"$here/gsp-studio-launch\""
fi

mkdir -p "$apps" "$icons"
install -m 644 "$here/gsp-studio.svg" "$icons/gsp-studio.svg"
cat > "$desktop" <<DESK
[Desktop Entry]
Type=Application
Name=GSP Studio
GenericName=3DGS Pipeline
Comment=Configure, start and watch 3D Gaussian Splatting pipeline runs
Exec=$exec_line
Path=$root
Icon=gsp-studio
Terminal=false
Categories=Graphics;3DGraphics;
Keywords=3dgs;gaussian;splatting;colmap;pipeline;
StartupWMClass=gsp-studio
StartupNotify=true
DESK
chmod 644 "$desktop"
desktop-file-validate "$desktop" 2>/dev/null || true
update-desktop-database "$apps" 2>/dev/null || true
gtk-update-icon-cache -q "${icons%/scalable/apps}" 2>/dev/null || true

# Desktop shortcut too, if there is a Desktop folder
if [ -d "$dd" ] && [ "$dd" != "$HOME" ]; then
  install -m 755 "$desktop" "$dd/gsp-studio.desktop"
  gio set "$dd/gsp-studio.desktop" metadata::trusted true 2>/dev/null || true
fi
echo "installed: $desktop"
echo "Open it from the app grid (search 'GSP Studio'); right-click > Pin to Dash to keep it in the dock."
