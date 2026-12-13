# Sticky Notes

Offline desktop sticky notes, built with [Slint](https://slint.dev/) and Rust.

Classic paper inspired by the early Windows 10 app: soft pastel shading, square corners, and a slim header. **Every note is its own frameless desktop window**, floating over your wallpaper and other applications. There is no board, background window, or full-screen overlay to intercept clicks between notes.

Everything is stored on your machine. No account, cloud, or network access.

## Features

- Independent, movable and resizable desktop windows
- Normal focus-based stacking: activate a note to bring it forward; activate another app to cover it
- Optional **Always on top**, disabled by default and explicitly enabled per note in the `···` menu
- Native header dragging and resizing, including OS/window-manager operations
- Six paper colors, scrolling text, right-click editing actions and text undo/redo
- Creating or closing another note never resets the current editor's selection or undo history
- Autosave of text, text size, color, pin setting, desktop position, size and note stacking order
- Support for negative monitor coordinates and DPI-scaled displays
- Recovery of unreachable notes after a monitor is disconnected or its resolution changes
- Visible save errors; failed saves prevent closing or hiding the only copy of a note
- Existing JSON files from the older board-based app remain compatible

## Use

Launch the app to restore your saved notes. The first launch opens one blank note.

- **`+`** creates another independent window and focuses its editor.
- **Drag the header** to move a note; drag an edge or the dotted corner to resize.
- **`×` / `Alt+F4`** closes just that window, **keeping its content**. Closing the last window exits the app. Launching again restores all saved notes.
- **`···` → Always on top** explicitly pins this note over other apps. Leave it unchecked for normal window behavior.
- **`···` → Show all notes** reopens notes closed during the current session.
- **`···` → Delete note** removes a note. **Undo delete** restores the last deletion during the current session. Deleting the last note opens a blank one so Undo remains accessible.
- **`···` → Save and quit** saves and closes all windows without deleting notes.

The options menu scrolls when the note is too small to display every action. Header controls appear when the note is active or its header is hovered.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New note |
| `Ctrl+Shift+T` | Restore the last deleted note |
| `Ctrl+Q` | Save and quit all notes |
| `Alt+F4` | Close this window, keeping its content |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / redo text editing |
| `Ctrl+A`, `Ctrl+C`, `Ctrl+X`, `Ctrl+V` | Select all, copy, cut, paste |
| `Ctrl++` / `Ctrl+=` | Increase this note's text size |
| `Ctrl+-` | Decrease this note's text size |
| `Ctrl+0` | Reset this note's text size |
| `Tab` / `Shift+Tab` | Move between controls |

Text size is saved with that note and does not change the others. Steps are 2px, clamped between 10px and 48px, and reset returns to 15px. The modifier is the same one as the other shortcuts: Ctrl on Windows and Linux, and Command on macOS. Numpad `+`, `-`, and `0` do the same when the system reports those characters. `+`, `-`, `=`, and `0` typed without the modifier still go into the note.

## Requirements

- Rust 1.95 or newer (`rustc --version`), as required by Slint 1.19
- A graphical desktop session
- On Linux, X11 or XWayland is recommended for reliable positioning and always-on-top
- Git hooks need [Node.js](https://nodejs.org/) 24 or newer and pnpm 12. The pnpm version is `packageManager` in `package.json`. With Corepack: `corepack enable`. The hooks run Commitlint on the commit message and `cargo fmt` on staged Rust files.

### Linux: Wayland and XWayland

Wayland intentionally does not expose portable absolute window placement or always-on-top requests. On Linux, the app therefore **automatically uses X11/XWayland when `DISPLAY` is available**, including GNOME Wayland sessions. Windows remain independently movable, pinned and restorable through XWayland.

If X11 is unavailable, native Wayland still opens independent note windows, but the compositor decides their placement and **Always on top** is disabled. Last known desktop coordinates are not replaced with Wayland's unavailable position information.

To explicitly select a window system:

```bash
STICKY_NOTES_WINDOW_SYSTEM=x11 cargo run
STICKY_NOTES_WINDOW_SYSTEM=wayland cargo run
```

The default is `auto`. As with other desktop apps, window-manager rules can override stacking requests.

## Run

```bash
cargo run
```

Release build:

```bash
cargo build --release
./target/release/sticky-notes
```

## Install and app icon

The icon lives in `assets/icons/`. Running windows show it in the taskbar and title bar on Windows and X11. Launchers, docks and Wayland sessions read it from each platform's install format:

| Platform | How to install | Icon source |
| --- | --- | --- |
| Linux | `cargo build --release`, then `packaging/linux/install.sh` (per user, into `~/.local`) or `sudo packaging/linux/install.sh /usr/local`. Remove with `--uninstall [PREFIX]`. GitHub Releases also publish an Ubuntu `.deb`, a Fedora `.rpm`, and a portable `.tar.gz`. | `sticky-notes.desktop` and hicolor icons (SVG + PNG, 16–512 px) |
| Windows | `cargo build --release`. The icon is embedded in `sticky-notes.exe`. | `sticky-notes.ico` (16–256 px), via `winresource` |
| macOS | `cargo build --release`, then `packaging/macos/bundle-app.sh` creates `Sticky Notes.app`. `cargo bundle --release` does the same from `package.metadata.bundle`. | `sticky-notes.icns` (16–1024 px) |

On GNOME and other Wayland sessions, the dock and window icon come only from the installed `sticky-notes.desktop`, whose name matches the app id, so `cargo build` alone does not change them. Rerun `packaging/linux/install.sh` after rebuilding: the launcher starts the installed copy in `~/.local/bin`, not `target/release`. Embedding the Windows icon needs the Windows SDK's `rc.exe` (MSVC) or `windres` (GNU toolchain, e.g. mingw-w64 binutils when cross-compiling from Linux). A cross build without `windres` still succeeds, with a warning and no embedded icon.

`assets/icons/sticky-notes.svg` is the source. After editing it, regenerate the PNG, ICO and ICNS files (requires ImageMagick 7 with librsvg):

```bash
python3 scripts/generate_icons.py
```

## Tests

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

Headless interface tests cover independent window lifecycles, editing and focus, close versus delete, undo, colors, per-note pin settings, resizing, scrolling, restart and save failures. They never read or modify your personal notes.

Export paper-window visual fixtures as PPM images:

```bash
STICKY_NOTES_SCREENSHOT_DIR=/tmp/sticky-notes-preview cargo test --test ui_interactions
```

An additional opt-in smoke test exercises **real native windows** on an X11/XWayland desktop:

```bash
cargo build
python3 tests/native_desktop.py
```

It requires Python 3, libX11, libXtst and libXrandr. It temporarily opens two test notes and an unrelated test window, verifies that activating another app covers inactive notes (even during autosave), checks legacy pin migration and explicit opt-in pins, moves/resizes through the window manager, checks autosave, closes individual windows and verifies exact geometry after restarting. On a sufficiently large display, it also checks two vertically arranged notes on the rightmost monitor across three launches and recovery of off-screen notes without DPI-induced overlap. Header mouse gestures are also tested when the compositor permits XTest; GNOME Wayland can block synthetic pointer input. The test uses a temporary configuration directory, closes only its own windows, and attempts to restore the original pointer and focus.

## Data location

| Platform | Path |
| --- | --- |
| Linux | `~/.config/sticky-notes/notes.json` (or `$XDG_CONFIG_HOME/sticky-notes/notes.json`) |
| macOS | `~/Library/Application Support/sticky-notes/notes.json` |
| Windows | `%APPDATA%\sticky-notes\notes.json` |

Positions are physical desktop coordinates; note sizes are logical pixels. Intentional overlaps are preserved. Older, unversioned files have their automatic pin settings cleared once on upgrade, without changing note content or geometry. Notes without a pin setting are normal windows; explicitly enabled pins in the new format survive restarts. On startup, saved positions are kept untouched until the native monitor layout and DPI scales are available. Only then are notes outside the current display layout brought back onto a visible screen.

## Project layout

| Path | Role |
| --- | --- |
| `app-window.slint` | One frameless note window |
| `ui/` | Classic paper, editor, header and options |
| `src/ui.rs` | Multi-window controller and lifecycle |
| `src/native.rs` | Native window integration and Linux window-system selection |
| `src/app.rs` | Shared note state |
| `src/layout.rs` | Multi-monitor placement and recovery |
| `src/store.rs` | Atomic local JSON persistence |
| `src/icon.rs` | Embedded window icon |
| `assets/icons/` | App icon source (SVG) and generated PNG, ICO and ICNS files |
| `packaging/linux/` | Desktop entry, installer, and Debian package script |
| `packaging/macos/` | `Sticky Notes.app` bundle script and Info.plist |
| `scripts/generate_icons.py` | Regenerates every icon from the SVG |

## Commits

Messages follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/). Commitlint rejects a malformed message in the `commit-msg` hook. `pnpm commit` opens the Commitizen prompts after the changes are staged. While the version is still `0.x.x`, `feat` and `fix` bump the patch version and a breaking change bumps the minor version (`bump-minor-pre-major` and `bump-patch-for-minor-pre-major` in `release-please-config.json`), so a release stays below `1.0.0`. `docs`, `test`, `ci`, `build`, and `chore` do not produce a release.

## Release builds

[release-please](https://github.com/googleapis/release-please) opens a release pull request from those commits on `main`. Merging it updates `Cargo.toml`, `Cargo.lock`, and `CHANGELOG.md`, tags the version, and creates the GitHub Release. `bootstrap-sha` in `release-please-config.json` is the commit on `main` before this tooling. On the first run, release-please ignores older commits, so the features already in `0.1.0` stay at `0.1.0`. After the first release pull request merges, that key is unused and can be removed.

The [Build](./.github/workflows/build.yml) workflow runs on demand: Actions → Build → Run workflow, or `gh workflow run build.yml`. It attaches the artifacts to that run. When release-please creates a release, the [Release](./.github/workflows/release.yml) workflow calls the same build and that build uploads the artifacts to the GitHub Release, plus a `SHA256SUMS` file of those artifacts. A release created with the default `GITHUB_TOKEN` does not start another workflow, which is why the upload is part of this call. To attach a rebuild to an existing release, run Build and set the `tag_name` input. Pull requests and pushes to `main` run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --locked` in [CI](./.github/workflows/ci.yml).

- `sticky-notes-windows-x86_64`: `sticky-notes.exe`. The Windows runner embeds `assets/icons/sticky-notes.ico` through `winresource`.
- `sticky-notes-linux-x86_64-rpm`: an RPM for Fedora and RHEL-like distributions. It installs the binary in `/usr/bin`, the desktop entry, and the hicolor icons.
- `sticky-notes-linux-x86_64-deb`: an Ubuntu `.deb` built from the same portable binary as the tarball. It installs that binary in `/usr/bin`, the desktop entry, and the hicolor icons. `packaging/linux/package-deb.sh` only packs the binary; it does not compile, so the package keeps the glibc 2.31 linkage.
- `sticky-notes-linux-x86_64-tar`: the portable Linux binary (glibc 2.31 or newer), `LICENSE`, and `share/` with the desktop entry and hicolor icons. Copy `share/` to `/usr/share` to register the launcher icon. At run time the binary still needs the distro's Fontconfig, X11/XCB, and xkbcommon libraries.
- `sticky-notes-<version>-macos-<arch>`: a zip of `Sticky Notes.app`. The GitHub-hosted macOS runner is Apple Silicon, so the archive name ends in `macos-aarch64`. `packaging/macos/bundle-app.sh` reads the version from `Cargo.toml` and substitutes the `__VERSION__` placeholder in `packaging/macos/Info.plist`. The desktop entry has no version. The RPM and Debian versions come from `Cargo.toml` as well. None of those files store their own copy of the version, so release-please has no `extra-files` for them.
- `SHA256SUMS`: SHA-256 checksums of every file attached to that GitHub Release. Check a download with `sha256sum -c SHA256SUMS`.

`cargo portable` is an alias in `.cargo/config.toml`. A `cargo build --release` binary requires a glibc at least as new as the one on the build machine; the alias builds against glibc 2.31 (Ubuntu 20.04, Debian 11, Fedora 32, and later). The result is `target/x86_64-unknown-linux-gnu/release/sticky-notes`. Once:

```bash
cargo install --locked cargo-zigbuild
python3 -m pip install --user ziglang    # or the zig package from your distribution
```

The RPM is built locally after `cargo portable`, with `cargo install --locked cargo-generate-rpm` once:

```bash
cargo generate-rpm --target x86_64-unknown-linux-gnu   # target/x86_64-unknown-linux-gnu/generate-rpm/
```

The Debian package uses that same binary. `dpkg-dev` provides `dpkg-shlibdeps`, which records the shared libraries the portable binary actually needs:

```bash
packaging/linux/package-deb.sh   # dist/sticky-notes_<version>_amd64.deb
```

## License

MIT
