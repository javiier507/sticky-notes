//! Slint window: mirrors application state and wires callbacks.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::app::{Application, ViewNote};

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

fn sorted_notes(app: &Application) -> Vec<NoteData> {
    let mut notes: Vec<&ViewNote> = app.notes().iter().collect();
    notes.sort_by_key(|note| note.z);
    notes.into_iter().map(note_data).collect()
}

fn sync_model(model: &VecModel<NoteData>, app: &Application) {
    model.set_vec(sorted_notes(app));
}

fn find_row(model: &VecModel<NoteData>, id: &str) -> Option<usize> {
    (0..model.row_count()).find(|&index| {
        model
            .row_data(index)
            .is_some_and(|row| row.id.as_str() == id)
    })
}

fn schedule_save(app: &SharedApp, timer: &Timer) {
    let app = app.clone();
    timer.start(TimerMode::SingleShot, SAVE_DEBOUNCE, move || {
        app.borrow_mut().persist_if_dirty();
    });
}

pub fn bind(
    window: &AppWindow,
    app: &SharedApp,
    notes_model: &SharedNotes,
    save_timer: &Rc<Timer>,
) {
    window.set_notes(ModelRc::from(notes_model.clone()));
    sync_model(notes_model, &app.borrow());

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let window_weak = window.as_weak();
        window.on_create_requested(move || {
            let created = {
                let mut app = app.borrow_mut();
                app.create_note().id.clone()
            };
            sync_model(&notes_model, &app.borrow());
            if let Some(window) = window_weak.upgrade() {
                window.set_active_id(created.into());
            }
            schedule_save(&app, &save_timer);
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let window_weak = window.as_weak();
        window.on_delete_requested(move |id| {
            let id = id.to_string();
            app.borrow_mut().delete_note(&id);
            sync_model(&notes_model, &app.borrow());
            if let Some(window) = window_weak.upgrade()
                && window.get_active_id().as_str() == id
            {
                window.set_active_id(slint::SharedString::default());
            }
            schedule_save(&app, &save_timer);
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        window.on_text_changed(move |id, text| {
            let id = id.to_string();
            let text = text.to_string();
            app.borrow_mut().set_text(&id, text.clone());
            if let Some(index) = find_row(&notes_model, &id)
                && let Some(mut row) = notes_model.row_data(index)
            {
                row.text = text.into();
                notes_model.set_row_data(index, row);
            }
            schedule_save(&app, &save_timer);
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        window.on_color_changed(move |id, color| {
            let id = id.to_string();
            app.borrow_mut().set_color(&id, color);
            if let Some(index) = find_row(&notes_model, &id)
                && let Some(mut row) = notes_model.row_data(index)
            {
                row.color_index = color;
                notes_model.set_row_data(index, row);
            }
            schedule_save(&app, &save_timer);
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        window.on_geometry_changed(move |id, x, y, width, height| {
            let id = id.to_string();
            app.borrow_mut()
                .set_geometry(&id, x, y, width, height);
            if let Some(index) = find_row(&notes_model, &id)
                && let Some(mut row) = notes_model.row_data(index)
            {
                row.x = x;
                row.y = y;
                row.width = width;
                row.height = height;
                notes_model.set_row_data(index, row);
            }
            schedule_save(&app, &save_timer);
        });
    }

    {
        let app = app.clone();
        let notes_model = notes_model.clone();
        let save_timer = save_timer.clone();
        let window_weak = window.as_weak();
        window.on_activated(move |id| {
            let id = id.to_string();
            app.borrow_mut().bring_to_front(&id);
            // Update only this row's z. A full set_vec here would recreate items
            // and cancel an in-progress drag.
            if let Some(note) = app.borrow().notes().iter().find(|note| note.id == id)
                && let Some(index) = find_row(&notes_model, &id)
                && let Some(mut row) = notes_model.row_data(index)
            {
                row.z = note.z;
                notes_model.set_row_data(index, row);
            }
            if let Some(window) = window_weak.upgrade() {
                window.set_active_id(id.into());
            }
            schedule_save(&app, &save_timer);
        });
    }

    {
        let app = app.clone();
        window.on_board_resized(move |width| {
            app.borrow_mut().set_board_width(width);
        });
    }

    let seed_width = {
        let size = window.window().size();
        if size.width > 0 {
            size.width as f32 / window.window().scale_factor()
        } else {
            1100.0
        }
    };
    app.borrow_mut().set_board_width(seed_width);
}

pub fn run() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    slint::set_xdg_app_id("sticky-notes")?;
    // Preferred size alone can leave a tiny first frame on some WMs; set an
    // explicit starting size before the event loop runs.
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
        move || {
            save_timer.stop();
            app.borrow_mut().persist();
            slint::CloseRequestResponse::HideWindow
        }
    });

    let result = window.run();
    save_timer.stop();
    app.borrow_mut().persist();
    result
}
