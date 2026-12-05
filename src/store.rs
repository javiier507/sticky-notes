//! Local JSON persistence for sticky notes. No network access.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::layout::{self, Rect};
use crate::logging;

/// Classic sticky-note palette indices used by the UI.
pub const COLOR_COUNT: i32 = 6;

/// Editor text size in logical pixels. This is the size the paper editor used
/// before text size could be changed, so older notes open unchanged.
pub const DEFAULT_FONT_SIZE: i32 = 15;
pub const MIN_FONT_SIZE: i32 = 10;
pub const MAX_FONT_SIZE: i32 = 48;
/// Each shortcut moves by this many pixels, then the result is clamped.
pub const FONT_SIZE_STEP: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontSizeAdjustment {
    Increase,
    Decrease,
    Reset,
}

fn default_font_size() -> i32 {
    DEFAULT_FONT_SIZE
}

/// A non-positive size means the field was missing or corrupt and should use
/// the original editor size. Other values are clamped into the editable range.
pub fn clamp_font_size(size: i32) -> i32 {
    if size <= 0 {
        DEFAULT_FONT_SIZE
    } else {
        size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
    }
}

pub fn next_font_size(current: i32, adjustment: FontSizeAdjustment) -> i32 {
    let current = clamp_font_size(current);
    match adjustment {
        FontSizeAdjustment::Increase => clamp_font_size(current.saturating_add(FONT_SIZE_STEP)),
        FontSizeAdjustment::Decrease => clamp_font_size(current.saturating_sub(FONT_SIZE_STEP)),
        FontSizeAdjustment::Reset => DEFAULT_FONT_SIZE,
    }
}

// Version 1 makes pinning an explicit opt-in. Older floating-note releases
// saved every note as pinned by default, which must not survive this migration.
const FILE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoteRecord {
    pub id: String,
    pub text: String,
    pub color: i32,
    #[serde(default)]
    pub pinned: bool,
    /// Logical pixels. Files written before this field existed omit it and
    /// open at [`DEFAULT_FONT_SIZE`].
    #[serde(default = "default_font_size")]
    pub font_size: i32,
    /// Physical desktop coordinates (may be negative on secondary monitors).
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub z: i32,
}

impl NoteRecord {
    pub fn rect(&self) -> Rect {
        Rect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
struct NotesFile {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    notes: Vec<NoteRecord>,
    #[serde(default)]
    next_id: u64,
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

#[allow(deprecated)] // `home_dir` is the right call on current Rust versions.
fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

pub fn config_path() -> PathBuf {
    let base = if cfg!(windows) {
        env_dir("APPDATA").unwrap_or_else(|| home().join("AppData").join("Roaming"))
    } else if cfg!(target_os = "macos") {
        home().join("Library").join("Application Support")
    } else {
        env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
    };
    base.join("sticky-notes").join("notes.json")
}

fn clamp_color(color: i32) -> i32 {
    color.clamp(0, COLOR_COUNT - 1)
}

fn sanitize_note(mut note: NoteRecord) -> Option<NoteRecord> {
    if note.id.trim().is_empty() {
        return None;
    }
    note.color = clamp_color(note.color);
    note.font_size = clamp_font_size(note.font_size);
    if !note.width.is_finite() || note.width < layout::MIN_SIZE {
        note.width = layout::DEFAULT_WIDTH;
    }
    if !note.height.is_finite() || note.height < layout::MIN_SIZE {
        note.height = layout::DEFAULT_HEIGHT;
    }
    if !note.x.is_finite() {
        note.x = layout::SCREEN_PADDING;
    }
    if !note.y.is_finite() {
        note.y = layout::SCREEN_PADDING;
    }
    Some(note)
}

/// Loads notes from disk, migrating legacy automatic pinning to normal windows.
/// Preserve content, positions, intentional overlaps and note stacking order.
pub fn load_notes(path: &Path) -> (Vec<NoteRecord>, u64) {
    let Ok(text) = fs::read_to_string(path) else {
        return (Vec::new(), 1);
    };
    let Ok(file) = serde_json::from_str::<NotesFile>(&text) else {
        logging::warning(&format!(
            "Could not parse notes file {}; starting empty",
            path.display()
        ));
        return (Vec::new(), 1);
    };

    let notes: Vec<NoteRecord> = file
        .notes
        .into_iter()
        .map(|mut note| {
            if file.version < FILE_VERSION {
                note.pinned = false;
            }
            note
        })
        .filter_map(sanitize_note)
        .collect();

    // A stale counter must not reuse an existing note's identity.
    let next_id = notes
        .iter()
        .filter_map(|note| note.id.strip_prefix("note-")?.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
        .saturating_add(1)
        .max(file.next_id)
        .max(1);

    (notes, next_id)
}

/// Atomic save: write a temporary file in the same directory, then rename.
pub fn save_notes(notes: &[NoteRecord], next_id: u64, path: &Path) -> Result<(), std::io::Error> {
    let directory = path.parent().unwrap_or(Path::new("."));
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let temporary = directory.join(format!(".notes-{}-{nonce}.tmp", std::process::id()));
    let payload = NotesFile {
        version: FILE_VERSION,
        notes: notes.to_vec(),
        next_id,
    };
    let text = serde_json::to_string_pretty(&payload)
        .unwrap_or_else(|_| "{\"notes\":[],\"next_id\":1}\n".into());

    let result = fs::create_dir_all(directory)
        .and_then(|()| {
            let mut file = fs::File::create(&temporary)?;
            file.write_all(text.as_bytes())?;
            if !text.ends_with('\n') {
                file.write_all(b"\n")?;
            }
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, path));

    if let Err(error) = &result {
        logging::warning(&format!(
            "Could not save notes to {}: {error}",
            path.display()
        ));
        if temporary.exists()
            && let Err(cleanup) = fs::remove_file(&temporary)
        {
            logging::warning(&format!(
                "Could not remove temporary file {}: {cleanup}",
                temporary.display()
            ));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("sticky-notes-test-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn notes_path(&self) -> PathBuf {
            self.0.join("sticky-notes").join("notes.json")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_file_returns_no_notes() {
        let dir = TempDir::new("missing");
        let (notes, next_id) = load_notes(&dir.notes_path());
        assert!(notes.is_empty());
        assert_eq!(next_id, 1);
    }

    #[test]
    fn round_trip_preserves_positions() {
        let dir = TempDir::new("round-trip");
        let path = dir.notes_path();
        let notes = vec![
            NoteRecord {
                id: "note-1".into(),
                text: "Buy milk".into(),
                color: 2,
                pinned: true,
                font_size: 19,
                x: 40.0,
                y: 100.0,
                width: 240.0,
                height: 240.0,
                z: 1,
            },
            NoteRecord {
                id: "note-2".into(),
                text: "Call Ana".into(),
                color: 4,
                pinned: false,
                font_size: DEFAULT_FONT_SIZE,
                x: 320.0,
                y: 140.0,
                width: 240.0,
                height: 240.0,
                z: 2,
            },
        ];
        save_notes(&notes, 3, &path).unwrap();
        let (loaded, next_id) = load_notes(&path);
        assert_eq!(next_id, 3);
        assert_eq!(loaded, notes);
    }

    #[test]
    fn stale_next_id_does_not_reuse_an_existing_id() {
        let dir = TempDir::new("stale-id");
        let path = dir.notes_path();
        let note = NoteRecord {
            id: "note-42".into(),
            text: "Keep me".into(),
            color: 0,
            pinned: true,
            font_size: DEFAULT_FONT_SIZE,
            x: 0.0,
            y: 0.0,
            width: 240.0,
            height: 240.0,
            z: 1,
        };
        save_notes(&[note], 2, &path).unwrap();
        assert_eq!(load_notes(&path).1, 43);
    }

    #[test]
    fn intentional_overlaps_are_preserved_on_load() {
        let dir = TempDir::new("stacked");
        let path = dir.notes_path();
        let notes = vec![
            NoteRecord {
                id: "note-1".into(),
                text: "A".into(),
                color: 0,
                pinned: true,
                font_size: 32,
                x: 40.0,
                y: 90.0,
                width: 240.0,
                height: 240.0,
                z: 1,
            },
            NoteRecord {
                id: "note-2".into(),
                text: "B".into(),
                color: 1,
                pinned: true,
                font_size: 10,
                x: 40.0,
                y: 90.0,
                width: 240.0,
                height: 240.0,
                z: 2,
            },
        ];
        save_notes(&notes, 3, &path).unwrap();
        let (loaded, _) = load_notes(&path);
        assert_eq!(loaded, notes);
    }

    #[test]
    fn font_size_steps_stay_inside_the_limits() {
        use FontSizeAdjustment::{Decrease, Increase, Reset};

        assert_eq!(
            next_font_size(DEFAULT_FONT_SIZE, Increase),
            DEFAULT_FONT_SIZE + FONT_SIZE_STEP
        );
        assert_eq!(
            next_font_size(DEFAULT_FONT_SIZE, Decrease),
            DEFAULT_FONT_SIZE - FONT_SIZE_STEP
        );
        assert_eq!(next_font_size(99, Reset), DEFAULT_FONT_SIZE);
        assert_eq!(next_font_size(MAX_FONT_SIZE, Increase), MAX_FONT_SIZE);
        assert_eq!(next_font_size(MAX_FONT_SIZE - 1, Increase), MAX_FONT_SIZE);
        assert_eq!(next_font_size(MIN_FONT_SIZE, Decrease), MIN_FONT_SIZE);
        assert_eq!(next_font_size(MIN_FONT_SIZE + 1, Decrease), MIN_FONT_SIZE);
        // A missing or corrupt size is treated as the default before stepping.
        assert_eq!(
            next_font_size(0, Increase),
            DEFAULT_FONT_SIZE + FONT_SIZE_STEP
        );
        assert_eq!(next_font_size(-5, Reset), DEFAULT_FONT_SIZE);
        assert_eq!(clamp_font_size(0), DEFAULT_FONT_SIZE);
        assert_eq!(clamp_font_size(3), MIN_FONT_SIZE);
        assert_eq!(clamp_font_size(1_000), MAX_FONT_SIZE);
        assert_eq!(clamp_font_size(DEFAULT_FONT_SIZE), DEFAULT_FONT_SIZE);
    }

    #[test]
    fn legacy_files_and_out_of_range_sizes_are_normalized() {
        let dir = TempDir::new("font-size");
        let path = dir.notes_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"notes":[
                {"id":"note-1","text":"old","color":1,"x":1,"y":2,"width":240,"height":240,"z":1},
                {"id":"note-2","text":"huge","color":1,"font_size":400,"x":1,"y":2,"width":240,"height":240,"z":2},
                {"id":"note-3","text":"tiny","color":1,"font_size":4,"x":1,"y":2,"width":240,"height":240,"z":3},
                {"id":"note-4","text":"blank","color":1,"font_size":0,"x":1,"y":2,"width":240,"height":240,"z":4}
            ],"next_id":5}"#,
        )
        .unwrap();
        let (notes, _) = load_notes(&path);
        assert_eq!(
            notes.iter().map(|note| note.font_size).collect::<Vec<_>>(),
            vec![
                DEFAULT_FONT_SIZE,
                MAX_FONT_SIZE,
                MIN_FONT_SIZE,
                DEFAULT_FONT_SIZE
            ]
        );
    }
}
