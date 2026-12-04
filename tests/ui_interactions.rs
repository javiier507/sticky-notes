//! Exercise separate note windows with Slint's headless software renderer.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{
    ElementHandle, TestingBackend, TestingBackendOptions, mock_elapsed_time,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use sticky_notes::app::Application;
use sticky_notes::ui::{Desktop, NoteWindow};

fn tick() {
    mock_elapsed_time(Duration::from_millis(1));
}
fn key(window: &NoteWindow, text: impl Into<slint::SharedString>) {
    let text = text.into();
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    tick();
}
fn press(window: &NoteWindow, key: slint::SharedString) {
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: key });
}
fn release(window: &NoteWindow, key: slint::SharedString) {
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: key });
}
fn shortcut(window: &NoteWindow, letter: impl Into<slint::SharedString>, shift: bool) {
    press_modified(window, letter, true, shift, false, false);
}
fn press_modified(
    window: &NoteWindow,
    letter: impl Into<slint::SharedString>,
    control: bool,
    shift: bool,
    alt: bool,
    meta: bool,
) {
    let mut held: Vec<slint::SharedString> = Vec::new();
    if control {
        held.push(Key::Control.into());
    }
    if meta {
        held.push(Key::Meta.into());
    }
    if alt {
        held.push(Key::Alt.into());
    }
    if shift {
        held.push(Key::Shift.into());
    }
    for modifier in &held {
        press(window, modifier.clone());
    }
    key(window, letter);
    for modifier in held.iter().rev() {
        release(window, modifier.clone());
    }
    tick();
}
fn type_text(window: &NoteWindow, text: &str) {
    for c in text.chars() {
        key(window, c.to_string());
    }
}
fn click(window: &NoteWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    window
        .window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    tick();
}
fn snapshot(window: &NoteWindow, name: &str) {
    let Some(directory) = std::env::var_os("STICKY_NOTES_SCREENSHOT_DIR") else {
        return;
    };
    tick();
    let pixels = window.window().take_snapshot().unwrap();
    let directory = std::path::PathBuf::from(directory);
    std::fs::create_dir_all(&directory).unwrap();
    let mut file = std::fs::File::create(directory.join(format!("{name}.ppm"))).unwrap();
    write!(file, "P6\n{} {}\n255\n", pixels.width(), pixels.height()).unwrap();
    for pixel in pixels.as_slice() {
        file.write_all(&[pixel.r, pixel.g, pixel.b]).unwrap();
    }
}

#[test]
fn independent_window_lifecycle_and_editing() {
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        renderer_name: Some("software".into()),
        ..Default::default()
    })))
    .unwrap();
    let saved = Rc::new(RefCell::new(Vec::new()));
    let sink = saved.clone();
    let app = Rc::new(RefCell::new(Application::new(
        Vec::new(),
        1,
        Box::new(move |notes, _| {
            *sink.borrow_mut() = notes.to_vec();
            true
        }),
    )));
    let desktop = Desktop::new(app.clone(), true);
    desktop.start().unwrap();
    tick();
    assert_eq!(
        desktop.window_count(),
        1,
        "only a paper window, no host board"
    );
    let first_id = app.borrow().notes()[0].id.clone();
    let first = desktop.window(&first_id).unwrap();
    assert_eq!(first.window().size(), slint::PhysicalSize::new(252, 252));
    assert!(
        !first.get_pinned(),
        "new windows must not stay over other applications"
    );
    assert!(!app.borrow().notes()[0].pinned);
    type_text(&first, "remember the little things");
    assert_eq!(app.borrow().notes()[0].text, "remember the little things");

    // Creating a new note creates a different root Window, not another card.
    shortcut(&first, "n", false);
    assert_eq!(desktop.window_count(), 2);
    let second_id = app.borrow().notes()[1].id.clone();
    let second = desktop.window(&second_id).unwrap();
    type_text(&second, "a second thought");
    assert_eq!(app.borrow().notes()[1].text, "a second thought");
    assert_eq!(first.get_text(), "remember the little things");

    // Native close / Alt+F4 and the header cross must preserve stored notes.
    click(&second, 237.0, 14.0);
    tick();
    assert_eq!(desktop.window_count(), 1);
    assert_eq!(app.borrow().notes().len(), 2);
    assert_eq!(saved.borrow().len(), 2);
    first.invoke_show_all_requested();
    tick();
    assert_eq!(desktop.window_count(), 2);
    assert_eq!(
        desktop.window(&second_id).unwrap().get_text(),
        "a second thought"
    );

    // Existing editors keep their native undo history across other window changes.
    first.invoke_focus_editor();
    shortcut(&first, "z", false);
    assert_ne!(app.borrow().notes()[0].text, "remember the little things");
    shortcut(&first, "z", true);

    // Pinning is explicit, per note, and reversible rather than a creation default.
    assert!(!desktop.window(&second_id).unwrap().get_pinned());
    first.invoke_pin_changed(true);
    assert!(first.get_pinned());
    assert!(app.borrow().notes()[0].pinned);
    assert!(!desktop.window(&second_id).unwrap().get_pinned());
    first.invoke_pin_changed(false);
    assert!(!first.get_pinned());
    assert!(!app.borrow().notes()[0].pinned);
    first.invoke_pin_changed(true);

    // The same color swatches remain available without a background window.
    first.set_controls_active(true);
    click(&first, 207.0, 14.0);
    snapshot(&first, "note-options");
    click(&first, 105.0, 78.0);
    assert_eq!(app.borrow().notes()[0].color, 2);

    // Deletion is explicit and separate from closing; undo restores a new window.
    desktop
        .window(&second_id)
        .unwrap()
        .invoke_delete_requested();
    tick();
    assert_eq!(desktop.window_count(), 1);
    assert_eq!(app.borrow().notes().len(), 1);
    assert!(first.get_can_undo_delete());
    shortcut(&first, "t", true);
    assert_eq!(desktop.window_count(), 2);
    assert_eq!(
        desktop.window(&second_id).unwrap().get_text(),
        "a second thought"
    );

    // Size changes affect only the selected native window.
    first.invoke_resized(310.0, 360.0);
    tick();
    assert_eq!(first.window().size(), slint::PhysicalSize::new(310, 360));
    assert_eq!(
        desktop.window(&second_id).unwrap().window().size(),
        slint::PhysicalSize::new(252, 252)
    );
    first.invoke_focus_editor();
    shortcut(&first, "a", false);
    type_text(
        &first,
        "A little reminder\n\nKeep the things that matter\nclose at hand.\n\nOne thought at a time.",
    );
    snapshot(&first, "floating-note");

    // Long text scrolls within its paper, not a desktop-sized invisible window.
    let editor = ElementHandle::find_by_accessible_label(&first, "Note text")
        .next()
        .unwrap();
    let top = editor.absolute_position().y;
    shortcut(&first, "a", false);
    type_text(&first, &"another line\n".repeat(40));
    assert!(editor.absolute_position().y < top - 100.0);
    shortcut(&first, Key::Home, false);
    assert!((editor.absolute_position().y - top).abs() < 1.0);

    // Text size follows the focused note only. Unmodified + − = 0 still type.
    assert_eq!(first.get_font_size(), 15);
    assert_eq!(desktop.window(&second_id).unwrap().get_font_size(), 15);
    let text_before = first.get_text().to_string();
    let height_before = editor.size().height;
    type_text(&first, "+-=0");
    let edited = first.get_text().to_string();
    assert_eq!(edited.chars().count(), text_before.chars().count() + 4);
    shortcut(&first, "=", false);
    shortcut(&first, "+", true);
    assert_eq!(first.get_text().as_str(), edited.as_str());
    assert_eq!(first.get_font_size(), 19);
    assert_eq!(
        app.borrow()
            .notes()
            .iter()
            .find(|note| note.id == first_id)
            .unwrap()
            .font_size,
        19
    );
    assert_eq!(desktop.window(&second_id).unwrap().get_font_size(), 15);
    shortcut(&first, "-", false);
    assert_eq!(first.get_font_size(), 17);
    shortcut(&first, "0", false);
    assert_eq!(first.get_font_size(), 15);
    // Meta is Super/Windows here. Command on macOS is delivered as control.
    let before_meta = first.get_text().to_string();
    press_modified(&first, "=", false, false, false, true);
    assert_eq!(first.get_font_size(), 15);
    assert_eq!(
        first.get_text().chars().count(),
        before_meta.chars().count() + 1
    );
    let before_alt = first.get_text().to_string();
    press_modified(&first, "=", true, false, true, false);
    assert_eq!(first.get_font_size(), 15);
    assert_eq!(first.get_text().as_str(), before_alt.as_str());
    for _ in 0..40 {
        shortcut(&first, "=", false);
    }
    assert_eq!(first.get_font_size(), 48);
    assert!(editor.size().height > height_before);
    for _ in 0..40 {
        shortcut(&first, "-", false);
    }
    assert_eq!(first.get_font_size(), 10);
    shortcut(&first, "0", false);
    assert_eq!(first.get_font_size(), 15);
    shortcut(&first, "=", false);
    shortcut(&first, "=", false);
    assert_eq!(first.get_font_size(), 19);

    // Closing the final window exits without deleting anything. A new session
    // reopens each note at its own saved position and size.
    assert!(desktop.save());
    let records = saved.borrow().clone();
    desktop.quit();
    assert_eq!(desktop.window_count(), 0);
    let next_id = 100;
    let restarted = Desktop::new(
        Rc::new(RefCell::new(Application::new(
            records.clone(),
            next_id,
            Box::new(|_, _| true),
        ))),
        true,
    );
    restarted.start().unwrap();
    tick();
    assert_eq!(restarted.window_count(), records.len());
    assert!(restarted.window(&first_id).unwrap().get_pinned());
    assert!(!restarted.window(&second_id).unwrap().get_pinned());
    assert_eq!(restarted.window(&first_id).unwrap().get_font_size(), 19);
    assert_eq!(restarted.window(&second_id).unwrap().get_font_size(), 15);
    assert_eq!(
        restarted.window(&first_id).unwrap().window().size(),
        slint::PhysicalSize::new(310, 360)
    );
    restarted.quit();

    // Native creation is deferred: an unavailable monitor list must not make
    // valid right-hand desktop positions look disconnected or overwrite them.
    let mut right_hand_records = records.clone();
    for (index, note) in right_hand_records.iter_mut().enumerate() {
        note.x = 7400.0;
        note.y = 150.0 + index as f32 * 700.0;
    }
    let app = Rc::new(RefCell::new(Application::new(
        right_hand_records.clone(),
        next_id,
        Box::new(|_, _| true),
    )));
    let desktop = Desktop::new(app.clone(), true);
    desktop.start().unwrap();
    tick();
    desktop.capture_geometry(&first_id);
    assert!(desktop.save());
    for original in &right_hand_records {
        let state = app.borrow();
        let note = state.notes().iter().find(|n| n.id == original.id).unwrap();
        assert_eq!((note.x, note.y), (original.x, original.y));
        assert_eq!((note.width, note.height), (original.width, original.height));
    }
    desktop.quit();

    // Deleting the last note leaves Undo delete reachable instead of a hidden process.
    let app = Rc::new(RefCell::new(Application::new(
        Vec::new(),
        1,
        Box::new(|_, _| true),
    )));
    let desktop = Desktop::new(app.clone(), true);
    desktop.start().unwrap();
    let id = app.borrow().notes()[0].id.clone();
    desktop.delete_note(&id);
    tick();
    assert_eq!(desktop.window_count(), 1);
    assert!(app.borrow().can_undo_delete());
    desktop.undo_delete().unwrap();
    assert_eq!(desktop.window_count(), 2);
    desktop.quit();

    // Failed saves must not close, delete, or hide the only copy of a note.
    let app = Rc::new(RefCell::new(Application::new(
        Vec::new(),
        1,
        Box::new(|_, _| false),
    )));
    let desktop = Desktop::new(app.clone(), false);
    desktop.start().unwrap();
    tick();
    let id = app.borrow().notes()[0].id.clone();
    let window = desktop.window(&id).unwrap();
    mock_elapsed_time(Duration::from_millis(500));
    assert!(!window.get_save_error().is_empty());
    assert!(
        !window.get_pin_supported(),
        "Wayland limitations must not be hidden"
    );
    desktop.close_note(&id);
    tick();
    assert_eq!(desktop.window_count(), 1);
    desktop.delete_note(&id);
    tick();
    assert_eq!(desktop.window_count(), 1);
    assert_eq!(app.borrow().notes().len(), 1);
    desktop.quit();
    assert_eq!(desktop.window_count(), 1);
}
