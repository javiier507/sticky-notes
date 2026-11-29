//! Integration checks for persistence and non-overlapping layout.

use sticky_notes::layout::{self, Rect};
use sticky_notes::store::{self, NoteRecord};

#[test]
fn new_notes_never_start_stacked() {
    let mut existing = Vec::new();
    for _ in 0..8 {
        let (x, y) = layout::find_free_position(
            &existing,
            layout::DEFAULT_WIDTH,
            layout::DEFAULT_HEIGHT,
            1400.0,
        );
        let rect = Rect {
            x,
            y,
            width: layout::DEFAULT_WIDTH,
            height: layout::DEFAULT_HEIGHT,
        };
        assert!(
            !existing.iter().any(|other| rect.overlaps(other)),
            "new note at ({x},{y}) overlapped an existing note"
        );
        existing.push(rect);
    }
}

#[test]
fn load_separates_identical_coordinates() {
    let dir = std::env::temp_dir().join(format!(
        "sticky-notes-itest-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("notes.json");

    let stacked = vec![
        NoteRecord {
            id: "note-1".into(),
            text: "one".into(),
            color: 0,
            x: 80.0,
            y: 100.0,
            width: 240.0,
            height: 240.0,
            z: 1,
        },
        NoteRecord {
            id: "note-2".into(),
            text: "two".into(),
            color: 1,
            x: 80.0,
            y: 100.0,
            width: 240.0,
            height: 240.0,
            z: 2,
        },
    ];
    store::save_notes(&stacked, 3, &path).unwrap();
    let (loaded, _) = store::load_notes(&path);
    assert!(!loaded[0].rect().overlaps(&loaded[1].rect()));
    let _ = std::fs::remove_dir_all(&dir);
}
