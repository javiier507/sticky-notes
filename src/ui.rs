//! Slint window: mirrors application state and wires callbacks.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::app::{Application, ViewNote};
use crate::layout::BOARD_PADDING;

slint::include_modules!();

pub type SharedApp = Rc<RefCell<Application>>;
type SharedNotes = Rc<VecModel<NoteData>>;

const SAVE_DEBOUNCE: Duration = Duration::from_millis(350);

fn note_data(note: &ViewNote) -> NoteData {
    NoteData {
        id: note.id.as_str().into(),
        text: note.text.as_str().into(),
        color_index: note.color,
        x: note.x,
        y: note.y,
        width: note.width,
        height: note.height,
        z: note.z,
    }
}

fn find_row(model: &VecModel<NoteData>, id: &str) -> Option<usize> {
    (0..model.row_count()).find(|&index| {
        model
            .row_data(index)
            .is_some_and(|row| row.id.as_str() == id)
    })
}

fn sync_row(model: &VecModel<NoteData>, app: &Application, id: &str) {
    if let Some(note) = app.notes().iter().find(|note| note.id == id)
        && let Some(index) = find_row(model, id)
    {
        model.set_row_data(index, note_data(note));
    }
}

fn update_workspace(window: &AppWindow, app: &Application) {
    window.set_content_width(
        app.notes()
            .iter()
            .map(|n| n.x + n.width + BOARD_PADDING)
            .fold(0.0, f32::max),
    );
    window.set_content_height(
        app.notes()
            .iter()
            .map(|n| n.y + n.height + BOARD_PADDING)
            .fold(0.0, f32::max),
    );
    window.set_can_undo_delete(app.can_undo_delete());
}

fn reveal_note(window: &AppWindow, app: &Application, id: &str) {
    update_workspace(window, app);
    window.set_active_id(id.into());
    if let Some(note) = app.notes().iter().find(|note| note.id == id) {
        window.invoke_reveal_note(note.x, note.y, note.width, note.height);
    }
}

fn schedule_save(app: &SharedApp, timer: &Timer, window: &slint::Weak<AppWindow>) {
    if let Some(window) = window.upgrade() {
        update_workspace(&window, &app.borrow());
        window.set_status_text("Saving…".into());
    }
    let app = app.clone();
    let window = window.clone();
    timer.start(TimerMode::SingleShot, SAVE_DEBOUNCE, move || {
        let saved = app.borrow_mut().persist_if_dirty();
        if let Some(window) = window.upgrade() {
            window.set_save_error(!saved);
            window.set_status_text(if saved {
                "Saved on this computer".into()
            } else {
                "Could not save · check disk access".into()
            });
        }
    });
}

pub fn bind(
    window: &AppWindow,
    app: &SharedApp,
    notes_model: &SharedNotes,
    save_timer: &Rc<Timer>,
) {
    window.set_notes(ModelRc::from(notes_model.clone()));
    notes_model.set_vec(
        app.borrow()
            .notes()
            .iter()
            .map(note_data)
            .collect::<Vec<_>>(),
    );
    update_workspace(window, &app.borrow());

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let weak = window.as_weak();
        window.on_create_requested(move || {
            let created = app.borrow_mut().create_note().clone();
            // Insert/remove rows rather than resetting the model: other editors
            // retain their caret, selection and native undo history.
            notes_model.push(note_data(&created));
            if let Some(window) = weak.upgrade() {
                reveal_note(&window, &app.borrow(), &created.id);
            }
            schedule_save(&app, &save_timer, &weak);
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let weak = window.as_weak();
        window.on_delete_requested(move |id| {
            if app.borrow_mut().delete_note(&id) {
                if let Some(index) = find_row(&notes_model, &id) {
                    notes_model.remove(index);
                }
                if let Some(window) = weak.upgrade()
                    && window.get_active_id() == id
                {
                    let next = app
                        .borrow()
                        .notes()
                        .iter()
                        .max_by_key(|n| n.z)
                        .map(|n| n.id.clone());
                    window.set_active_id(next.unwrap_or_default().into());
                }
                schedule_save(&app, &save_timer, &weak);
            }
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let weak = window.as_weak();
        window.on_undo_delete_requested(move || {
            let restored = app.borrow_mut().undo_delete();
            if let Some(id) = restored {
                let note = app
                    .borrow()
                    .notes()
                    .iter()
                    .find(|n| n.id == id)
                    .cloned()
                    .unwrap();
                notes_model.push(note_data(&note));
                if let Some(window) = weak.upgrade() {
                    reveal_note(&window, &app.borrow(), &id);
                }
                schedule_save(&app, &save_timer, &weak);
            }
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let weak = window.as_weak();
        window.on_text_changed(move |id, text| {
            app.borrow_mut().set_text(&id, text.to_string());
            sync_row(&notes_model, &app.borrow(), &id);
            schedule_save(&app, &save_timer, &weak);
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let weak = window.as_weak();
        window.on_color_changed(move |id, color| {
            app.borrow_mut().set_color(&id, color);
            sync_row(&notes_model, &app.borrow(), &id);
            schedule_save(&app, &save_timer, &weak);
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let weak = window.as_weak();
        window.on_geometry_changed(move |id, x, y, width, height| {
            app.borrow_mut().set_geometry(&id, x, y, width, height);
            // Echo the validated geometry, never the raw pointer coordinates.
            sync_row(&notes_model, &app.borrow(), &id);
            schedule_save(&app, &save_timer, &weak);
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let weak = window.as_weak();
        window.on_activated(move |id| {
            app.borrow_mut().bring_to_front(&id);
            sync_row(&notes_model, &app.borrow(), &id);
            if let Some(window) = weak.upgrade() {
                window.set_active_id(id);
            }
            schedule_save(&app, &save_timer, &weak);
        });
    }

    {
        let app = app.clone();
        let weak = window.as_weak();
        window.on_board_resized(move |width| {
            app.borrow_mut().set_board_width(width);
            if let Some(window) = weak.upgrade() {
                let id = window.get_active_id();
                if let Some(note) = app.borrow().notes().iter().find(|n| n.id == id.as_str()) {
                    window.invoke_reveal_note(note.x, note.y, note.width, note.height);
                }
            }
        });
    }

    let size = window.window().size();
    let width = if size.width > 0 {
        size.width as f32 / window.window().scale_factor()
    } else {
        1100.0
    };
    app.borrow_mut().set_board_width(width);
}

pub fn run() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    slint::set_xdg_app_id("sticky-notes")?;
    window
        .window()
        .set_size(slint::LogicalSize::new(1100.0, 720.0));

    let app: SharedApp = Rc::new(RefCell::new(Application::system()));
    let notes_model: SharedNotes = Rc::new(VecModel::from(Vec::<NoteData>::new()));
    let save_timer = Rc::new(Timer::default());
    bind(&window, &app, &notes_model, &save_timer);

    window.window().on_close_requested({
        let app = app.clone();
        let save_timer = save_timer.clone();
        let weak = window.as_weak();
        move || {
            save_timer.stop();
            if app.borrow_mut().persist() {
                slint::CloseRequestResponse::HideWindow
            } else {
                if let Some(window) = weak.upgrade() {
                    window.set_save_error(true);
                    window.set_status_text(
                        "Could not save · window kept open to protect your notes".into(),
                    );
                }
                slint::CloseRequestResponse::KeepWindowShown
            }
        }
    });

    let result = window.run();
    save_timer.stop();
    app.borrow_mut().persist();
    result
}
