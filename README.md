# Sticky Notes

Sticky Notes is an offline desktop app built with Rust and [Slint](https://slint.dev/) for sticky notes that float over your desktop.

Its look is classic paper inspired by the early Windows 10 app: soft pastel shading, square corners, and a slim header. **Every note is its own frameless desktop window**, floating over your wallpaper and other applications. There is no board, background window, or full-screen overlay to intercept clicks between notes. Everything is stored on your machine: no account, cloud, or network access.

[GitHub Releases](https://github.com/javiier507/sticky-notes/releases) include `sticky-notes.exe` for Windows, a macOS app for Apple Silicon, a Fedora `.rpm`, and a portable Linux `.tar.gz`. Releases after 0.2.0 also include an Ubuntu `.deb` and a `SHA256SUMS` file to check the downloads with `sha256sum -c SHA256SUMS`.

Sticky Notes is available under the [MIT License](./LICENSE).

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

![Four sticky notes in yellow, pink, blue and green. The active blue note shows its header controls.](docs/screenshots/notes.png)

![The options menu of an orange note: paper colors, Always on top, Show all notes, Undo delete, Delete note, and Save and quit.](docs/screenshots/options-menu.png)

### Usage

Launch the app to restore your saved notes. The first launch opens one blank note.

- **`+`** creates another independent window and focuses its editor.
- **Drag the header** to move a note; drag the dotted bottom-right corner to resize.
- **`×` / `Alt+F4`** closes just that window, **keeping its content**. Closing the last window exits the app. Launching again restores all saved notes.
- **`···` → Always on top** explicitly pins this note over other apps. Leave it unchecked for normal window behavior.
- **`···` → Show all notes** reopens notes closed during the current session.
- **`···` → Delete note** removes a note. **Undo delete** restores the last deletion during the current session. Deleting the last open note reopens the most recent saved note, or a blank one if none are left, so Undo delete remains accessible.
- **`···` → Save and quit** saves and closes all windows without deleting notes.

The options menu scrolls when the note is too small to display every action. Header controls appear when the note is active or its header is hovered.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New note |
| `Ctrl+Shift+T` | Restore the last deleted note |
| `Ctrl+Q` | Save and quit all notes |
| `Alt+F4` | Close this window, keeping its content |
| `Ctrl+Z` / `Ctrl+Shift+Z` (`Ctrl+Y` on Windows) | Undo / redo text editing |
| `Ctrl+A`, `Ctrl+C`, `Ctrl+X`, `Ctrl+V` | Select all, copy, cut, paste |
| `Ctrl++` / `Ctrl+=` | Increase this note's text size |
| `Ctrl+-` | Decrease this note's text size |
| `Ctrl+0` | Reset this note's text size |
| `Tab` / `Shift+Tab` | Move between controls |

Text size is saved with that note and does not change the others. Steps are 2px, clamped between 10px and 48px, and reset returns to 15px. The modifier is the same one as the other shortcuts: Ctrl on Windows and Linux, and Command on macOS. Numpad `+`, `-`, and `0` do the same when the system reports those characters. `+`, `-`, `=`, and `0` typed without the modifier still go into the note.

### Linux: X11 and Wayland

Wayland intentionally does not expose portable absolute window placement or always-on-top requests. On Linux, the app therefore **automatically uses X11/XWayland when `DISPLAY` is available**, including GNOME Wayland sessions. Windows remain independently movable, pinned and restorable through XWayland.

If X11 is unavailable, native Wayland still opens independent note windows, but the compositor decides their placement and **Always on top** is unavailable. Last known desktop coordinates are not replaced with Wayland's unavailable position information.

To select a window system explicitly, set `STICKY_NOTES_WINDOW_SYSTEM` to `x11` or `wayland` (default: `auto`):

```bash
STICKY_NOTES_WINDOW_SYSTEM=x11 sticky-notes
```

As with other desktop apps, window-manager rules can override stacking requests.

### Where notes are saved

| Platform | Path |
| --- | --- |
| Linux | `~/.config/sticky-notes/notes.json` (or `$XDG_CONFIG_HOME/sticky-notes/notes.json`) |
| macOS | `~/Library/Application Support/sticky-notes/notes.json` |
| Windows | `%APPDATA%\sticky-notes\notes.json` |

Intentional overlaps between notes are preserved. Notes outside the current display layout are brought back onto a visible screen once the monitor layout and DPI scales are known. Files from releases before the explicit **Always on top** option have their automatic pin settings cleared once on upgrade, without changing note content or geometry.

## Development

### Prerequisites

- **Rust:** [Rust 1.95 or newer](https://rustup.rs/), as required by Slint 1.19.
- **Linux:** A C compiler, `pkg-config`, and Fontconfig development headers. On Fedora, run `sudo dnf install gcc pkgconf-pkg-config fontconfig-devel`. On Debian or Ubuntu, run `sudo apt install build-essential pkg-config libfontconfig-dev`.
- **Windows:** For the MSVC Rust toolchain, select the **Desktop development with C++** workload and the Windows SDK in [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/). The SDK's `rc.exe` embeds the app icon in `sticky-notes.exe`. A cross build from Linux needs `windres` (mingw-w64 binutils) for the icon.
- **macOS:** Use Xcode or install the standalone Command Line Tools with `xcode-select --install`.
- **Icons:** Python 3 and ImageMagick 7 with librsvg, only to regenerate the icons.
- **Commit tooling:** Node.js 24 or newer and the pnpm version declared in [`package.json`](./package.json). Run `pnpm install` to set up the commit tooling and hooks. The hooks run Commitlint on the commit message and `cargo fmt` on staged Rust files.

On Linux, X11 or XWayland is recommended for reliable positioning and always-on-top (see [Linux: X11 and Wayland](#linux-x11-and-wayland)).

### Run and build locally

Run these commands from the repository root. Launching the app requires a graphical session.

```sh
cargo run             # Run the debug build
cargo build --release # Build the release executable
cargo run --release   # Run the release build
```

The release executable is `target/release/sticky-notes` (`target/release/sticky-notes.exe` on Windows). It includes the interface and the window icon.

On Linux, `cargo portable` builds an x86-64 executable for glibc 2.31 or newer at `target/x86_64-unknown-linux-gnu/release/sticky-notes`. Install Zig 0.14.1 (the version CI uses, for example with `python3 -m pip install --user ziglang==0.14.1`) and run `cargo install --locked cargo-zigbuild` before using the alias. At run time, that executable still needs the distribution's Fontconfig, X11/XCB, and xkbcommon libraries.

### Install locally

Launchers, docks and Wayland sessions read the app icon from each platform's install format:

| Platform | How to install | Icon source |
| --- | --- | --- |
| Linux | `cargo build --release`, then `packaging/linux/install.sh` (per user, into `~/.local`) or `sudo packaging/linux/install.sh /usr/local`. Remove with `packaging/linux/install.sh --uninstall [PREFIX]`. | `sticky-notes.desktop` and hicolor icons (SVG + PNG, 16–512 px) |
| Windows | `cargo build --release`. The icon is embedded in `sticky-notes.exe`. | `sticky-notes.ico` (16–256 px), via `winresource` |
| macOS | `cargo build --release`, then `packaging/macos/bundle-app.sh` creates `target/release/Sticky Notes.app`. | `sticky-notes.icns` (16–1024 px) |

On Linux, the launcher starts the installed copy, not `target/release`: rerun `packaging/linux/install.sh` after rebuilding.

### Linux packages

Build `cargo portable` first. The packages contain that executable, so they run on glibc 2.31 or newer.

```bash
cargo install --locked cargo-generate-rpm             # once
cargo generate-rpm --target x86_64-unknown-linux-gnu  # target/x86_64-unknown-linux-gnu/generate-rpm/
packaging/linux/package-deb.sh                        # dist/sticky-notes_<version>_amd64.deb
```

`package-deb.sh` needs `dpkg-deb` and `dpkg-shlibdeps` (the `dpkg-dev` package on Debian or Ubuntu).

### Useful commands

Run the same checks as [CI](./.github/workflows/ci.yml) from the repository root.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

The default test suite runs without a graphical session and never reads or modifies your notes.

- `cargo fmt` applies Rust formatting.
- `STICKY_NOTES_SCREENSHOT_DIR=/tmp/sticky-notes-preview cargo test --test ui_interactions` exports paper-window visual fixtures as PPM images.
- `cargo build && python3 tests/native_desktop.py` runs an opt-in smoke test with **real native windows** on an X11/XWayland desktop. It needs Python 3, libX11, libXtst and libXrandr, uses a temporary configuration directory, and closes only its own windows.
- `python3 scripts/generate_icons.py` regenerates the PNG, ICO and ICNS icons from `assets/icons/sticky-notes.svg`.
- `pnpm commit` opens the Conventional Commits prompts after you stage your changes.
- `gh workflow run build.yml` runs the [Build](./.github/workflows/build.yml) workflow, which attaches every package to that run.
