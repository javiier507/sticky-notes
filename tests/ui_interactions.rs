//! Exercise the actual Slint components without a graphical session.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{
    ElementHandle, TestingBackend, TestingBackendOptions, mock_elapsed_time,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, Timer, VecModel};
use sticky_notes::app::Application;
use sticky_notes::ui::{self, AppWindow, NoteData};

fn tick() {
    mock_elapsed_time(Duration::from_millis(1));
}

fn pointer(window: &AppWindow, x: f32, y: f32, pressed: Option<bool>) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.window().dispatch_event(match pressed {
        Some(true) => WindowEvent::PointerPressed { position, button },
        Some(false) => WindowEvent::PointerReleased { position, button },
        None => WindowEvent::PointerMoved { position },
    });
    tick();
}

fn click(window: &AppWindow, x: f32, y: f32) {
    pointer(window, x, y, None);
    pointer(window, x, y, Some(true));
    pointer(window, x, y, Some(false));
}

fn key(window: &AppWindow, text: impl Into<slint::SharedString>) {
    let text = text.into();
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    tick();
}

fn shortcut(window: &AppWindow, letter: &str, shift: bool) {
    window.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    if shift {
        window.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Shift.into(),
        });
    }
    key(window, letter);
    if shift {
        window.window().dispatch_event(WindowEvent::KeyReleased {
            text: Key::Shift.into(),
        });
    }
    window.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    tick();
}

fn type_text(window: &AppWindow, text: &str) {
    for c in text.chars() {
        key(window, c.to_string());
    }
}

// Optional visual fixtures: no personal notes are ever loaded or modified.
// STICKY_NOTES_SCREENSHOT_DIR=/tmp/sticky-notes-preview cargo test --test ui_interactions
fn snapshot(window: &AppWindow, name: &str) {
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
fn note_interactions_and_visual_fixtures() {
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        renderer_name: Some("software".into()),
        ..Default::default()
    })))
    .unwrap();

    let window = AppWindow::new().unwrap();
    window.window().set_size(LogicalSize::new(1100.0, 720.0));
    let app = Rc::new(RefCell::new(Application::new(
        Vec::new(),
        1,
        Box::new(|_, _| true),
    )));
    let model = Rc::new(VecModel::<NoteData>::default());
    let timer = Rc::new(Timer::default());
    ui::bind(&window, &app, &model, &timer);
    window.show().unwrap();
    tick();
    snapshot(&window, "empty");

    click(&window, 1020.0, 24.0);
    assert_eq!(app.borrow().notes().len(), 1);
    let first = app.borrow().notes()[0].clone();
    type_text(&window, "remember the little things");
    assert_eq!(
        app.borrow().notes()[0].text,
        "remember the little things",
        "new notes must focus their editor"
    );

    // Header drags must remain captured while their model coordinates change.
    let (x, y) = (first.x + 100.0, first.y + 48.0 + 12.0);
    pointer(&window, x, y, None);
    pointer(&window, x, y, Some(true));
    pointer(&window, x + 40.0, y + 20.0, None);
    pointer(&window, x + 70.0, y + 35.0, None);
    pointer(&window, x + 70.0, y + 35.0, Some(false));
    let moved = app.borrow().notes()[0].clone();
    assert_eq!((moved.x, moved.y), (first.x + 70.0, first.y + 35.0));

    let (x, y) = (
        moved.x + moved.width - 5.0,
        moved.y + moved.height + 48.0 - 5.0,
    );
    pointer(&window, x, y, None);
    pointer(&window, x, y, Some(true));
    pointer(&window, x + 60.0, y + 40.0, None);
    pointer(&window, x + 90.0, y + 60.0, None);
    pointer(&window, x + 90.0, y + 60.0, Some(false));
    assert_eq!(
        (
            app.borrow().notes()[0].width,
            app.borrow().notes()[0].height
        ),
        (moved.width + 90.0, moved.height + 60.0)
    );

    // Shortcuts also work while a TextInput has focus.
    shortcut(&window, "n", false);
    assert_eq!(app.borrow().notes().len(), 2);
    type_text(&window, "a second thought");
    let second = app.borrow().notes()[1].clone();
    assert_eq!(second.text, "a second thought");

    // Each note has its own working new/delete controls.
    click(&window, second.x + 15.0, second.y + 48.0 + 14.0);
    assert_eq!(app.borrow().notes().len(), 3);
    let third = app.borrow().notes()[2].clone();
    click(&window, third.x + third.width - 15.0, third.y + 48.0 + 14.0);
    assert_eq!(app.borrow().notes().len(), 2);

    window.invoke_delete_requested(second.id.clone().into());
    tick();
    assert!(window.get_can_undo_delete());
    shortcut(&window, "t", true);
    assert_eq!(app.borrow().notes().len(), 2);
    assert_eq!(app.borrow().notes()[1].text, second.text);

    // Creating/deleting other rows must not erase the first editor's undo stack.
    click(&window, moved.x + 20.0, moved.y + 48.0 + 50.0);
    shortcut(&window, "z", false);
    assert_ne!(app.borrow().notes()[0].text, "remember the little things");
    shortcut(&window, "z", true);
    let notes = app.borrow();
    assert_eq!(
        notes.notes()[0].z,
        notes.notes().iter().map(|n| n.z).max().unwrap()
    );
    drop(notes);

    // The color menu replaces the permanently visible row of circles.
    let resized = app.borrow().notes()[0].clone();
    click(
        &window,
        resized.x + resized.width - 44.0,
        resized.y + 48.0 + 14.0,
    );
    snapshot(&window, "color-menu");
    click(
        &window,
        resized.x + 24.0 + (resized.width - 16.0) / 6.0 * 2.0,
        resized.y + 48.0 + 28.0 + 51.0,
    );
    assert_eq!(app.borrow().notes()[0].color, 2);

    // More notes than the viewport can hold are revealed, rather than lost below it.
    for _ in 0..12 {
        window.invoke_create_requested();
        tick();
    }
    assert!(window.get_content_height() > 720.0);
    let last = app.borrow().notes().last().unwrap().id.clone();
    type_text(&window, "still reachable");
    assert_eq!(app.borrow().notes().last().unwrap().text, "still reachable");
    assert_eq!(window.get_active_id(), last);
    let editor = ElementHandle::find_by_accessible_label(&window, "Note text")
        .find(|e| e.accessible_value().is_some_and(|v| v == "still reachable"))
        .unwrap();
    assert!(editor.absolute_position().y >= 48.0);
    assert!(editor.absolute_position().y < 720.0);

    // Long text scrolls inside its paper, and Ctrl+Home brings its beginning back.
    let top = editor.absolute_position().y;
    shortcut(&window, "a", false);
    type_text(&window, &"another line\n".repeat(30));
    assert!(editor.absolute_position().y < top - 100.0);
    window.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    key(&window, Key::Home);
    window.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    tick();
    assert!((editor.absolute_position().y - top).abs() < 1.0);

    // Scrolling the workspace must not require dragging (or moving) a note.
    window
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(1080.0, 600.0),
            delta_x: 0.0,
            delta_y: 10_000.0,
        });
    tick();
    let first_editor = ElementHandle::find_by_accessible_label(&window, "Note text")
        .next()
        .unwrap();
    assert!(first_editor.absolute_position().y >= 48.0);

    // A small, deterministic composition for reviewing the new appearance.
    while app.borrow().notes().len() > 3 {
        let id = app.borrow().notes().last().unwrap().id.clone();
        window.invoke_delete_requested(id.into());
        tick();
    }
    let ids: Vec<_> = app.borrow().notes().iter().map(|n| n.id.clone()).collect();
    let fixtures = [
        (
            0,
            "A little reminder\n\nKeep the things that matter\nclose at hand.\n\nOne thought at a time.",
            82.0,
            52.0,
            276.0,
            354.0,
        ),
        (
            2,
            "Today\n\nPick up a book\nTake a walk\nMake something you love",
            434.0,
            88.0,
            252.0,
            252.0,
        ),
        (1, "An idea for later...", 740.0, 280.0, 230.0, 208.0),
    ];
    for (id, (color, text, x, y, w, h)) in ids.iter().zip(fixtures) {
        window.invoke_color_changed(id.as_str().into(), color);
        window.invoke_text_changed(id.as_str().into(), text.into());
        window.invoke_geometry_changed(id.as_str().into(), x, y, w, h);
    }
    window.set_can_undo_delete(false);
    window.set_active_id(ids[2].as_str().into());
    window.invoke_reveal_note(0.0, 0.0, 1000.0, 600.0);
    mock_elapsed_time(Duration::from_millis(500));
    snapshot(&window, "classic-notes");
    assert!(
        ElementHandle::find_by_accessible_label(&window, "Note text").any(|e| e
            .accessible_value()
            .is_some_and(|v| v.starts_with("A little reminder"))),
        "model updates must not be disconnected by editing"
    );
    window.window().set_size(LogicalSize::new(560.0, 420.0));
    tick();
    snapshot(&window, "small-window");
    let active_editor = ElementHandle::find_by_accessible_label(&window, "Note text")
        .find(|e| {
            e.accessible_value()
                .is_some_and(|v| v == "An idea for later...")
        })
        .unwrap();
    let pos = active_editor.absolute_position();
    assert!(pos.x >= 0.0 && pos.y >= 48.0);
    assert!(pos.x + active_editor.size().width <= 560.0);
    window.hide().unwrap();
    timer.stop();

    // A failed save must be visible, rather than falsely claiming success.
    let window = AppWindow::new().unwrap();
    let app = Rc::new(RefCell::new(Application::new(
        Vec::new(),
        1,
        Box::new(|_, _| false),
    )));
    let model = Rc::new(VecModel::<NoteData>::default());
    let timer = Rc::new(Timer::default());
    ui::bind(&window, &app, &model, &timer);
    window.invoke_create_requested();
    mock_elapsed_time(Duration::from_millis(500));
    assert!(window.get_save_error());
    assert!(window.get_status_text().contains("Could not save"));
    assert_eq!(model.row_count(), 1);
    timer.stop();
}
