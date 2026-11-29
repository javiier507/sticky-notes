# Sticky Notes

Offline sticky notes for the desktop, built with [Slint](https://slint.dev/) and Rust.

Classic desktop-style notes inspired by the early Windows 10 app: softly shaded paper, square corners, a slim header, and no permanent formatting or color toolbar. Everything is stored on your machine — there is no account and no network use.

Notes live on a single scrollable workspace, not in independent desktop windows.

## Why this exists

Some Linux sticky-note apps forget or collapse window positions after a restart, so notes pile on top of each other. This app keeps notes on an in-app board and writes each note’s exact `x` / `y` / size and stacking order to a local JSON file. New notes are placed in free space; intentional overlaps are preserved on restart.

## Features

- Create notes from the main toolbar or the `+` in any note's header
- Start typing immediately; new notes focus their editor automatically
- Drag by the header strip and resize using the dotted bottom-right grip
- Six paper colors in the header's `···` menu
- Scroll long notes without growing the paper; right-click for editing actions
- Keep text selection and editing undo history when other notes are created or deleted
- Restore the most recently deleted note with **Undo delete** (during the current session)
- Scroll a crowded workspace; new notes are brought into view automatically
- Debounced local autosave, visible save errors, and protection against closing after a failed save
- No internet connection required

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New note |
| `Ctrl+Shift+T` | Restore the last deleted note |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / redo text editing |
| `Ctrl+A`, `Ctrl+C`, `Ctrl+X`, `Ctrl+V` | Select all, copy, cut, paste |
| `Tab` / `Shift+Tab` | Move between controls |

Header controls appear on active notes or when hovering over the header.

## Requirements

- Rust 1.95 or newer (`rustc --version`), as required by Slint 1.19
- A graphical session (X11 or Wayland)

## Run

```bash
cargo run
```

Release build:

```bash
cargo build --release
./target/release/sticky-notes
```

## Tests

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

The interface tests use Slint's headless software renderer, including pointer drags, resizing, focus, keyboard shortcuts, color selection, scrolling, undo, and save failures. They never open your personal notes file.

To export visual fixtures as PPM images:

```bash
STICKY_NOTES_SCREENSHOT_DIR=/tmp/sticky-notes-preview cargo test --test ui_interactions
```

## Data location

Notes are saved as JSON:

| Platform | Path |
| --- | --- |
| Linux | `~/.config/sticky-notes/notes.json` |
| macOS | `~/Library/Application Support/sticky-notes/notes.json` |
| Windows | `%APPDATA%\sticky-notes\notes.json` |

You can delete that file to start with an empty board.

## Project layout

| Path | Role |
| --- | --- |
| `app-window.slint` | Main window and board |
| `ui/` | Note card and theme |
| `src/app.rs` | Board logic |
| `src/store.rs` | Load / save JSON |
| `src/layout.rs` | Non-overlapping placement |
| `src/ui.rs` | Slint bindings |

## License

MIT
