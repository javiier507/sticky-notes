//! Persistence and placement compatibility across desktop window sessions.

use sticky_notes::layout::{self, Rect, Screen};
use sticky_notes::store::{self, NoteRecord};

#[test]
fn new_notes_use_free_desktop_space() {
    let mut existing = Vec::new();
    let screens = [Screen {
        bounds: Rect {
            x: 0.0,
            y: 0.0,
            width: 1400.0,
            height: 1000.0,
        },
        scale: 1.0,
    }];
    for _ in 0..8 {
        let (x, y) = layout::find_free_position(
            &existing,
            layout::DEFAULT_WIDTH,
            layout::DEFAULT_HEIGHT,
            &screens,
        );
        let rect = Rect {
            x,
            y,
            width: layout::DEFAULT_WIDTH,
            height: layout::DEFAULT_HEIGHT,
        };
        assert!(!existing.iter().any(|other| rect.overlaps(other)));
        assert!(layout::header_visible(&screens, x, y, rect.width));
        existing.push(rect);
    }
}

#[test]
fn desktop_round_trip_preserves_stacking_negative_positions_and_pin_state() {
    let dir = std::env::temp_dir().join(format!("sticky-notes-itest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("notes.json");
    let stacked = vec![
        NoteRecord {
            id: "note-1".into(),
            text: "one".into(),
            color: 0,
            pinned: true,
            font_size: 21,
            x: -800.0,
            y: 100.0,
            width: 240.0,
            height: 240.0,
            z: 1,
        },
        NoteRecord {
            id: "note-2".into(),
            text: "two".into(),
            color: 1,
            pinned: false,
            font_size: store::DEFAULT_FONT_SIZE,
            x: -800.0,
            y: 100.0,
            width: 240.0,
            height: 240.0,
            z: 2,
        },
    ];
    store::save_notes(&stacked, 3, &path).unwrap();
    assert_eq!(store::load_notes(&path), (stacked, 3));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn legacy_automatic_pinning_is_migrated_once_without_changing_notes() {
    let dir = std::env::temp_dir().join(format!(
        "sticky-notes-pinning-migration-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("notes.json");
    let legacy = NoteRecord {
        id: "note-9".into(),
        text: "Keep my content and position".into(),
        color: 4,
        pinned: true,
        font_size: store::DEFAULT_FONT_SIZE,
        x: -800.0,
        y: 150.0,
        width: 330.0,
        height: 270.0,
        z: 7,
    };
    std::fs::write(
        &path,
        serde_json::to_string(&serde_json::json!({
            "notes": [legacy], "next_id": 10,
        }))
        .unwrap(),
    )
    .unwrap();
    let (mut migrated, next_id) = store::load_notes(&path);
    let mut expected = legacy;
    expected.pinned = false;
    assert_eq!(migrated, vec![expected]);
    assert_eq!(next_id, 10);

    store::save_notes(&migrated, next_id, &path).unwrap();
    assert_eq!(store::load_notes(&path).0, migrated);
    // A pin explicitly enabled after the migration must survive future launches.
    migrated[0].pinned = true;
    store::save_notes(&migrated, next_id, &path).unwrap();
    assert_eq!(store::load_notes(&path).0, migrated);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn legacy_board_files_open_as_normal_desktop_windows() {
    let dir = std::env::temp_dir().join(format!("sticky-notes-legacy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("notes.json");
    std::fs::write(&path, r#"{"notes":[{"id":"note-1","text":"My existing note","color":3,"x":24,"y":88,"width":240,"height":240,"z":7}],"next_id":2}"#).unwrap();
    let (notes, next_id) = store::load_notes(&path);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].text, "My existing note");
    assert!(!notes[0].pinned);
    assert_eq!(notes[0].font_size, store::DEFAULT_FONT_SIZE);
    assert_eq!((notes[0].x, notes[0].y, notes[0].z), (24.0, 88.0, 7));
    assert_eq!(next_id, 2);
    std::fs::remove_dir_all(&dir).unwrap();
}
