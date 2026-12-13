#!/bin/bash
# Build an Ubuntu/Debian package from the portable Linux binary.
#
# This script does not compile. `cargo deb` would rebuild with the host
# linker and a newer glibc, so the package copies the binary already produced
# by `cargo portable` (glibc 2.31) and records the shared libraries that
# binary actually needs.
#
#   cargo portable
#   packaging/linux/package-deb.sh
#   packaging/linux/package-deb.sh path/to/sticky-notes
#
# Requires dpkg-deb and dpkg-shlibdeps (Debian/Ubuntu package dpkg-dev).
set -euo pipefail
export LC_ALL=C

APP=sticky-notes
ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
BINARY=${1:-"$ROOT/target/x86_64-unknown-linux-gnu/release/$APP"}

if [[ ! -f "$BINARY" ]]; then
    echo "Missing portable binary: $BINARY" >&2
    echo "Run 'cargo portable' first, or pass the binary path." >&2
    exit 1
fi
if ! command -v dpkg-deb >/dev/null 2>&1 || ! command -v dpkg-shlibdeps >/dev/null 2>&1; then
    echo "dpkg-deb and dpkg-shlibdeps are required. Install the dpkg-dev package." >&2
    exit 1
fi

VERSION=$(awk -F '"' '/^version = / { print $2; exit }' "$ROOT/Cargo.toml")
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Cargo version '$VERSION' is not a plain X.Y.Z, so it cannot be used as a Debian version." >&2
    exit 1
fi

STAGE=$(mktemp -d)
SHLIB=$(mktemp -d)
cleanup() {
    rm -rf "$STAGE" "$SHLIB"
}
trap cleanup EXIT

install -Dm755 "$BINARY" "$STAGE/usr/bin/$APP"
install -Dm644 "$ROOT/packaging/linux/$APP.desktop" "$STAGE/usr/share/applications/$APP.desktop"
install -Dm644 "$ROOT/assets/icons/$APP.svg" \
    "$STAGE/usr/share/icons/hicolor/scalable/apps/$APP.svg"
for size in 16 24 32 48 64 128 256 512; do
    install -Dm644 "$ROOT/assets/icons/png/$APP-$size.png" \
        "$STAGE/usr/share/icons/hicolor/${size}x${size}/apps/$APP.png"
done
install -Dm644 "$ROOT/LICENSE" "$STAGE/usr/share/doc/$APP/copyright"

# dpkg-shlibdeps reads debian/control from the working directory. Point it at
# the staged binary so Depends follows that file, not a host rebuild.
mkdir -p "$SHLIB/debian"
cat > "$SHLIB/debian/control" <<EOF
Source: $APP

Package: $APP
Architecture: amd64
Description: placeholder for shlibdeps
EOF
(
    cd "$SHLIB"
    dpkg-shlibdeps -O "$STAGE/usr/bin/$APP"
) >"$SHLIB/substvars"
DEPENDS=$(sed -n 's/^shlibs:Depends=//p' "$SHLIB/substvars")
if [[ -z "$DEPENDS" ]]; then
    echo "dpkg-shlibdeps produced no Depends line for $BINARY." >&2
    exit 1
fi

INSTALLED_SIZE=$(du -sk "$STAGE/usr" | awk '{ print $1 }')
mkdir -p "$STAGE/DEBIAN"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: $APP
Version: $VERSION
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Carlos Javier <8405694+javiier507@users.noreply.github.com>
Installed-Size: $INSTALLED_SIZE
Depends: $DEPENDS
Homepage: https://github.com/javiier507/sticky-notes
Description: Offline sticky notes desktop app
 Each note is its own frameless desktop window. Notes stay on this machine.
 There is no account, cloud, or network access.
EOF

cat > "$STAGE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -eu
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q /usr/share/icons/hicolor || :
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || :
fi
EOF
cp "$STAGE/DEBIAN/postinst" "$STAGE/DEBIAN/postrm"
chmod 755 "$STAGE/DEBIAN/postinst" "$STAGE/DEBIAN/postrm"
chmod 644 "$STAGE/DEBIAN/control"

(
    cd "$STAGE"
    find usr -type f -print0 | sort -z | xargs -0 md5sum
) > "$STAGE/DEBIAN/md5sums"
chmod 644 "$STAGE/DEBIAN/md5sums"

# mktemp creates the stage as mode 700. The archive root should be 755.
chmod 755 "$STAGE"
mkdir -p "$ROOT/dist"
DEB="$ROOT/dist/${APP}_${VERSION}_amd64.deb"
rm -f "$DEB"
dpkg-deb --root-owner-group --build "$STAGE" "$DEB" >/dev/null
echo "Wrote ${DEB#"$ROOT"/}"
