# Sticky Notes

Offline sticky notes for the desktop, built with [Slint](https://slint.dev/) and Rust.

Create several notes, pick a color, drag them around the board, and resize them. Everything is stored on your machine — there is no account and no network use.

## Why this exists

Some Linux sticky-note apps forget or collapse window positions after a restart, so notes pile on top of each other. This app keeps notes on an in-app board and writes each note’s exact `x` / `y` / size to a local JSON file. On launch it restores that layout, and if a save file somehow contains overlaps it nudges notes apart before showing the board.

## Features

- Create, edit, recolor, resize, and delete notes
- Drag notes by the header strip
- Six paper colors
- Local persistence under the usual config directory
- No internet connection required

## Requirements

- Rust 1.85 or newer (`rustc --version`)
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
