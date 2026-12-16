#!/usr/bin/env sh
# Install (or remove) Sticky Notes with its launcher entry and icons.
#
#   cargo build --release
#   packaging/linux/install.sh               # per user, into ~/.local
#   sudo packaging/linux/install.sh /usr/local
#   packaging/linux/install.sh --uninstall [PREFIX]
#
# The desktop file name matches the app id set at runtime ("sticky-notes"),
# which is how GNOME/KDE on Wayland find the window's icon.
set -eu

APP=sticky-notes
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)

uninstall=0
if [ "${1:-}" = "--uninstall" ]; then
    uninstall=1
    shift
fi
PREFIX=${1:-"$HOME/.local"}
SHARE="$PREFIX/share"
ICONS="$SHARE/icons/hicolor"
SIZES="16 24 32 48 64 128 256 512"

refresh_icon_cache() {
    # GTK trusts an icon-theme.cache while the theme folder looks unchanged, so
    # an existing (often stale, created by another app) cache would hide the new
    # icon. Rebuild it when present, but never create one: a cache that other
    # apps don't update would hide their icons later.
    if [ -d "$ICONS" ]; then
        touch "$ICONS"
    fi
    if [ -f "$ICONS/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q -t -f "$ICONS" 2>/dev/null || true
    fi
}

refresh_desktop_database() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q "$SHARE/applications" 2>/dev/null || true
    fi
}

if [ "$uninstall" -eq 1 ]; then
    rm -f "$PREFIX/bin/$APP" "$SHARE/applications/$APP.desktop" "$ICONS/scalable/apps/$APP.svg"
    for size in $SIZES; do
        rm -f "$ICONS/${size}x${size}/apps/$APP.png"
    done
    refresh_icon_cache
    refresh_desktop_database
    echo "Removed $APP from $PREFIX"
    exit 0
fi

BINARY="$ROOT/target/release/$APP"
if [ ! -x "$BINARY" ]; then
    echo "Missing $BINARY. Run 'cargo build --release' first." >&2
    exit 1
fi

# Icons first and the launcher last: the desktop (e.g. GNOME Shell) reloads the
# app as soon as its .desktop file changes, and an icon missing at that moment
# can leave a stale or generic icon cached in the shell.
install -Dm644 "$ROOT/assets/icons/$APP.svg" "$ICONS/scalable/apps/$APP.svg"
for size in $SIZES; do
    install -Dm644 "$ROOT/assets/icons/png/$APP-$size.png" "$ICONS/${size}x${size}/apps/$APP.png"
done
refresh_icon_cache
install -Dm755 "$BINARY" "$PREFIX/bin/$APP"

# Point the launcher at the installed binary so it works without PATH changes,
# and replace it atomically so it is never read half-written.
mkdir -p "$SHARE/applications"
DESKTOP="$SHARE/applications/$APP.desktop"
sed "s|^Exec=.*|Exec=\"$PREFIX/bin/$APP\"|" "$ROOT/packaging/linux/$APP.desktop" > "$DESKTOP.tmp"
chmod 644 "$DESKTOP.tmp"
mv -f "$DESKTOP.tmp" "$DESKTOP"
refresh_desktop_database

echo "Installed $APP into $PREFIX"
