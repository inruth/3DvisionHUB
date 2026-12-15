#!/usr/bin/env bash
# Builds GSP Studio and packages it as a versioned Linux tarball:
#   app/dist/gsp-studio-<version>-linux-<arch>.tar.gz  (+ .sha256)
# containing bin/gsp-studio, bin/gsp-cli, the launcher, icon, install.sh and VERSION.
# The version comes from [workspace.package] in app/Cargo.toml; the tag is v<version>.
#
# Usage: app/release.sh [--tag] [--no-test] [--allow-dirty]
#   --tag          create the annotated git tag v<version> on HEAD (local only; push it yourself)
#   --no-test      skip `cargo test`
#   --allow-dirty  package with uncommitted changes (VERSION then says "dirty"; never with --tag)
set -euo pipefail
app="$(cd "$(dirname "$(readlink -f "$0")")" && pwd)"
root="$(cd "$app/.." && pwd)"

tag=0; test=1; dirty_ok=0
for a in "$@"; do
  case "$a" in
    --tag) tag=1 ;;
    --no-test) test=0 ;;
    --allow-dirty) dirty_ok=1 ;;
    -h|--help) sed -n '2,11p' "$0"; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$app/Cargo.toml" | head -1)"
[ -n "$version" ] || { echo "no version in [workspace.package] of app/Cargo.toml" >&2; exit 1; }
vtag="v$version"
arch="$(uname -m)"
name="gsp-studio-$version-linux-$arch"

cd "$root"
dirty=""
if [ -n "$(git status --porcelain)" ]; then
  [ "$dirty_ok" = 1 ] && [ "$tag" = 0 ] || { echo "working tree has uncommitted changes; commit them (or --allow-dirty without --tag)" >&2; exit 1; }
  dirty="-dirty"
fi
commit="$(git rev-parse HEAD)"
if [ "$tag" = 1 ] && git rev-parse -q --verify "refs/tags/$vtag" >/dev/null; then
  [ "$(git rev-parse "$vtag^{commit}")" = "$commit" ] || { echo "tag $vtag already exists on another commit; bump version in app/Cargo.toml" >&2; exit 1; }
  tag=0; echo "tag $vtag already on HEAD"
fi

cd "$app"
cargo build --release --locked
[ "$test" = 0 ] || cargo test --release --locked

dist="$app/dist"; stage="$dist/$name"
rm -rf "$stage" "$dist/$name.tar.gz" "$dist/$name.tar.gz.sha256"
mkdir -p "$stage/bin"
install -m 755 target/release/gsp-studio target/release/gsp-cli "$stage/bin/"
strip "$stage/bin/"* 2>/dev/null || true
install -m 755 desktop/gsp-studio-launch desktop/install.sh "$stage/"
install -m 644 desktop/gsp-studio.svg "$stage/"
{
  echo "$version"
  echo "commit $commit$dirty"
  echo "built $(date -u +%Y-%m-%dT%H:%M:%SZ) on $(uname -sr) $arch, $(ldd --version 2>/dev/null | head -1 | sed 's/.* //;s/^/glibc /')"
  echo "rustc $(rustc --version | cut -d' ' -f2)"
} > "$stage/VERSION"
cat > "$stage/README.txt" <<EOF
GSP Studio $version ($name)

Desktop app (gsp-studio) and headless runner (gsp-cli) for the 3dgs-pipeline module tree.
They run against a 3dgs-pipeline checkout; use one at tag $vtag (commit in VERSION) so the
module contract matches these binaries.

Install (app menu + Desktop icon):
  ./install.sh --root /path/to/3dgs-pipeline
Uninstall:
  ./install.sh --uninstall
Without installing:
  GSP_ROOT=/path/to/3dgs-pipeline ./gsp-studio-launch
  GSP_ROOT=/path/to/3dgs-pipeline bin/gsp-cli list

Linux $arch only; needs the glibc listed in VERSION or newer, and an X11 or Wayland desktop.
Keep this folder where it is after installing: the launcher points into it.
EOF

tar -C "$dist" --owner=0 --group=0 --numeric-owner -czf "$dist/$name.tar.gz" "$name"
(cd "$dist" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")

if [ "$tag" = 1 ]; then
  git -C "$root" tag -a "$vtag" -m "GSP Studio $version"
  echo "tagged $vtag on ${commit:0:7} (not pushed: git push origin $vtag)"
fi
echo "release: $dist/$name.tar.gz"
cat "$dist/$name.tar.gz.sha256"
