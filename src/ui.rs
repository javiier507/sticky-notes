//! One native window per note; the controller itself has no visible window.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
use slint::{ComponentHandle, Timer, TimerMode};

use crate::app::Application;
use crate::layout::Rect;
use crate::{icon, logging, native};

slint::include_modules!();

pub type SharedApp = Rc<RefCell<Application>>;
const SAVE_DEBOUNCE: Duration = Duration::from_millis(350);

#[derive(Clone, Copy)]
enum PendingGeometry {
    Restore,
    New,
    Applying,
}

pub struct Desktop {
    app: SharedApp,
    windows: RefCell<HashMap<String, NoteWindow>>,
    pending_geometry: RefCell<HashMap<String, PendingGeometry>>,
    save_timer: Timer,
    position_supported: bool,
}

impl Desktop {
    pub fn new(app: SharedApp, position_supported: bool) -> Rc<Self> {
        Rc::new(Self {
            app,
            windows: RefCell::new(HashMap::new()),
            pending_geometry: RefCell::new(HashMap::new()),
            save_timer: Timer::default(),
            position_supported,
        })
    }

    pub fn window(&self, id: &str) -> Option<NoteWindow> {
        self.windows
            .borrow()
            .get(id)
            .map(ComponentHandle::clone_strong)
    }

    pub fn window_count(&self) -> usize {
        self.windows.borrow().len()
    }

    pub fn start(self: &Rc<Self>) -> Result<(), slint::PlatformError> {
        if self.app.borrow().notes().is_empty() {
            self.create_note()?;
        } else {
            self.show_all()?;
        }
        Ok(())
    }

    pub fn create_note(self: &Rc<Self>) -> Result<String, slint::PlatformError> {
        self.capture_all_geometry();
        let id = self.app.borrow_mut().create_note().id.clone();
        self.show_note_with_placement(&id, PendingGeometry::New)?;
        self.schedule_save();
        Ok(id)
    }

    fn show_note(self: &Rc<Self>, id: &str) -> Result<(), slint::PlatformError> {
        self.show_note_with_placement(id, PendingGeometry::Restore)
    }

    fn show_note_with_placement(
        self: &Rc<Self>,
        id: &str,
        placement: PendingGeometry,
    ) -> Result<(), slint::PlatformError> {
        if let Some(window) = self.window(id) {
            native::focus(window.window());
            return Ok(());
        }
        let Some(note) = self
            .app
            .borrow()
            .notes()
            .iter()
            .find(|n| n.id == id)
            .cloned()
        else {
            return Ok(());
        };
        let window = NoteWindow::new()?;
        window.set_app_icon(icon::app_icon());
        window.set_text(note.text.as_str().into());
        window.set_color_index(note.color);
        window.set_font_size(note.font_size);
        window.set_pinned(note.pinned);
        window.set_pin_supported(self.position_supported);
        window.set_can_undo_delete(self.app.borrow().can_undo_delete());
        native::apply_geometry(
            window.window(),
            Rect {
                x: note.x,
                y: note.y,
                width: note.width,
                height: note.height,
            },
            self.position_supported,
        );
        self.bind(&window, id);
        self.pending_geometry
            .borrow_mut()
            .insert(id.to_owned(), placement);
        self.windows
            .borrow_mut()
            .insert(id.to_owned(), window.clone_strong());
        if let Err(error) = window.show() {
            self.windows.borrow_mut().remove(id);
            self.pending_geometry.borrow_mut().remove(id);
            return Err(error);
        }
        // show() may only queue native-window creation. Until a native event
        // supplies real monitors, keep the saved geometry untouched.
        self.initialize_note_geometry(id);
        window.invoke_focus_editor();
        Ok(())
    }

    fn initialize_note_geometry(self: &Rc<Self>, id: &str) {
        let placement = self.pending_geometry.borrow().get(id).copied();
        let Some(placement @ (PendingGeometry::Restore | PendingGeometry::New)) = placement else {
            return;
        };
        let Some(window) = self.window(id) else {
            return;
        };
        let screens: Vec<_> = native::screens(window.window())
            .into_iter()
            .filter(crate::layout::Screen::valid)
            .collect();
        if screens.is_empty() {
            return;
        }
        // Native setters may synchronously deliver events. Keep capture blocked
        // until all setters finish, and do not recursively initialize the note.
        self.pending_geometry
            .borrow_mut()
            .insert(id.to_owned(), PendingGeometry::Applying);
        {
            let mut app = self.app.borrow_mut();
            app.set_screens(screens);
            match placement {
                PendingGeometry::New => app.place_new_note(id),
                PendingGeometry::Restore => app.fit_note_to_desktop(id),
                PendingGeometry::Applying => unreachable!(),
            }
        }
        self.apply_note_geometry(id);
        self.pending_geometry.borrow_mut().remove(id);
        self.schedule_save();
    }

    fn apply_note_geometry(&self, id: &str) {
        // Drop the state borrow before invoking native setters, which can
        // synchronously deliver window events on some platforms.
        let note = self
            .app
            .borrow()
            .notes()
            .iter()
            .find(|n| n.id == id)
            .cloned();
        if let Some(note) = note
            && let Some(window) = self.window(id)
        {
            native::apply_geometry(
                window.window(),
                Rect {
                    x: note.x,
                    y: note.y,
                    width: note.width,
                    height: note.height,
                },
                self.position_supported,
            );
        }
    }

    fn bind(self: &Rc<Self>, window: &NoteWindow, id: &str) {
        let weak = Rc::downgrade(self);
        window.on_create_requested(move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.report(desktop.create_note().map(|_| ()));
            }
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        window.on_close_requested(move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.close_note(&note_id);
            }
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        window.window().on_close_requested(move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.close_note(&note_id);
            }
            // The controller performs a save, then hides only this window on
            // the next turn. Alt+F4 never silently deletes the note's content.
            slint::CloseRequestResponse::KeepWindowShown
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        window.on_delete_requested(move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.delete_note(&note_id);
            }
        });
        let weak = Rc::downgrade(self);
        window.on_undo_delete_requested(move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.report(desktop.undo_delete());
            }
        });
        let weak = Rc::downgrade(self);
        window.on_show_all_requested(move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.report(desktop.show_all());
            }
        });
        let weak = Rc::downgrade(self);
        window.on_quit_requested(move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.quit();
            }
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        window.on_text_changed(move |text| {
            if let Some(desktop) = weak.upgrade() {
                desktop
                    .app
                    .borrow_mut()
                    .set_text(&note_id, text.to_string());
                desktop.schedule_save();
            }
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        window.on_color_changed(move |color| {
            if let Some(desktop) = weak.upgrade() {
                desktop.app.borrow_mut().set_color(&note_id, color);
                if let Some(window) = desktop.window(&note_id) {
                    window.set_color_index(color);
                }
                desktop.schedule_save();
            }
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        window.on_adjust_font_size(move |direction| {
            if let Some(desktop) = weak.upgrade() {
                // 1 grows, -1 shrinks, and any other value restores the default.
                let adjustment = match direction {
                    1 => crate::store::FontSizeAdjustment::Increase,
                    -1 => crate::store::FontSizeAdjustment::Decrease,
                    _ => crate::store::FontSizeAdjustment::Reset,
                };
                let updated = desktop
                    .app
                    .borrow_mut()
                    .adjust_font_size(&note_id, adjustment);
                if let Some(size) = updated
                    && let Some(window) = desktop.window(&note_id)
                {
                    window.set_font_size(size);
                    desktop.schedule_save();
                }
            }
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        window.on_pin_changed(move |pinned| {
            if let Some(desktop) = weak.upgrade() {
                desktop.app.borrow_mut().set_pinned(&note_id, pinned);
                if let Some(window) = desktop.window(&note_id) {
                    window.set_pinned(pinned);
                    native::set_pinned(window.window(), pinned && desktop.position_supported);
                }
                desktop.schedule_save();
            }
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        window.on_activated(move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.app.borrow_mut().bring_to_front(&note_id);
                desktop.schedule_save();
            }
        });
        let weak_window = window.as_weak();
        window.on_resize_started(move || {
            weak_window
                .upgrade()
                .is_some_and(|w| native::start_resize(w.window()))
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        window.on_resized(move |width, height| {
            if let Some(desktop) = weak.upgrade() {
                let note = desktop
                    .app
                    .borrow()
                    .notes()
                    .iter()
                    .find(|n| n.id == note_id)
                    .cloned();
                if let Some(note) = note {
                    desktop
                        .app
                        .borrow_mut()
                        .set_geometry(&note_id, note.x, note.y, width, height);
                    if let Some(window) = desktop.window(&note_id) {
                        window.window().set_size(slint::LogicalSize::new(
                            width.max(crate::layout::MIN_SIZE),
                            height.max(crate::layout::MIN_SIZE),
                        ));
                    }
                    desktop.schedule_save();
                }
            }
        });
        let weak = Rc::downgrade(self);
        let note_id = id.to_owned();
        let pin_applied_after_map = Cell::new(false);
        window
            .window()
            .on_winit_window_event(move |native_window, event| {
                if let Some(desktop) = weak.upgrade() {
                    let was_pending = desktop.pending_geometry.borrow().contains_key(&note_id);
                    if was_pending {
                        desktop.initialize_note_geometry(&note_id);
                    }
                    match event {
                        winit::event::WindowEvent::Moved(_)
                        | winit::event::WindowEvent::Resized(_)
                        | winit::event::WindowEvent::ScaleFactorChanged { .. } => {
                            desktop
                                .app
                                .borrow_mut()
                                .set_screens(native::screens(native_window));
                            // This first event can describe the WM's temporary
                            // placement, before our restored geometry is applied.
                            if !was_pending {
                                desktop.capture_geometry(&note_id);
                            }
                            desktop.schedule_save();
                        }
                        winit::event::WindowEvent::Focused(active) => {
                            if let Some(window) = desktop.window(&note_id) {
                                window.set_controls_active(*active);
                                // X11 emits an initial Focused event on MapNotify.
                                // A pre-map topmost request can be lost by the WM.
                                if !pin_applied_after_map.replace(true) {
                                    native::set_pinned(
                                        native_window,
                                        window.get_pinned() && desktop.position_supported,
                                    );
                                }
                            }
                            if *active {
                                desktop.app.borrow_mut().bring_to_front(&note_id);
                                desktop.schedule_save();
                            }
                        }
                        _ => {}
                    }
                }
                EventResult::Propagate
            });
    }

    /// Capture real desktop positions, including WM/keyboard moves and native
    /// resize operations, not just gestures initiated by our own controls.
    pub fn capture_geometry(&self, id: &str) {
        if self.pending_geometry.borrow().contains_key(id) {
            return;
        }
        let Some(window) = self.window(id) else {
            return;
        };
        let Some(geometry) = native::geometry(window.window()) else {
            return;
        };
        let (width, height) = (geometry.width, geometry.height);
        if width <= 0.0 || height <= 0.0 {
            return;
        } // Ignore minimized/transient zero sizes.
        let note = self
            .app
            .borrow()
            .notes()
            .iter()
            .find(|n| n.id == id)
            .cloned();
        if let Some(note) = note {
            let (x, y) = geometry.position.unwrap_or((note.x, note.y));
            self.app.borrow_mut().set_geometry(id, x, y, width, height);
        }
    }

    fn capture_all_geometry(&self) {
        let ids: Vec<_> = self.windows.borrow().keys().cloned().collect();
        for id in ids {
            self.capture_geometry(&id);
        }
    }

    fn update_delete_action(&self) {
        let can_undo = self.app.borrow().can_undo_delete();
        for window in self.windows.borrow().values() {
            window.set_can_undo_delete(can_undo);
        }
    }

    fn show_save_result(&self, saved: bool) {
        for window in self.windows.borrow().values() {
            window.set_save_error(
                if saved {
                    ""
                } else {
                    "Could not save. Check disk access; your notes are still open."
                }
                .into(),
            );
        }
    }

    fn schedule_save(self: &Rc<Self>) {
        self.update_delete_action();
        let weak = Rc::downgrade(self);
        self.save_timer
            .start(TimerMode::SingleShot, SAVE_DEBOUNCE, move || {
                if let Some(desktop) = weak.upgrade() {
                    let saved = desktop.app.borrow_mut().persist_if_dirty();
                    desktop.show_save_result(saved);
                }
            });
    }

    pub fn save(&self) -> bool {
        self.save_timer.stop();
        self.capture_all_geometry();
        let saved = self.app.borrow_mut().persist();
        self.show_save_result(saved);
        saved
    }

    pub fn close_note(self: &Rc<Self>, id: &str) {
        if !self.save() {
            return;
        }
        let weak = Rc::downgrade(self);
        let id = id.to_owned();
        Timer::single_shot(Duration::ZERO, move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.hide_note(&id);
                if desktop.window_count() == 0 {
                    let _ = slint::quit_event_loop();
                }
            }
        });
    }

    fn hide_note(&self, id: &str) {
        self.pending_geometry.borrow_mut().remove(id);
        let window = self.windows.borrow_mut().remove(id);
        if let Some(window) = window {
            let _ = window.hide();
        }
    }

    pub fn delete_note(self: &Rc<Self>, id: &str) {
        self.capture_geometry(id);
        if !self.app.borrow_mut().delete_note(id) {
            return;
        }
        let saved = self.app.borrow_mut().persist_if_dirty();
        if !saved {
            // Do not remove the only visible copy when the deletion cannot be saved.
            self.app.borrow_mut().undo_delete();
            self.show_save_result(false);
            self.update_delete_action();
            return;
        }
        self.update_delete_action();
        let weak = Rc::downgrade(self);
        let id = id.to_owned();
        Timer::single_shot(Duration::ZERO, move || {
            if let Some(desktop) = weak.upgrade() {
                desktop.hide_note(&id);
                if desktop.window_count() == 0 {
                    // Keep Undo delete accessible even when deleting the last note.
                    let last = desktop
                        .app
                        .borrow()
                        .notes()
                        .iter()
                        .max_by_key(|n| n.z)
                        .map(|n| n.id.clone());
                    let result = if let Some(id) = last {
                        desktop.show_note(&id)
                    } else {
                        desktop.create_note().map(|_| ())
                    };
                    desktop.report(result);
                }
            }
        });
    }

    pub fn undo_delete(self: &Rc<Self>) -> Result<(), slint::PlatformError> {
        let restored = self.app.borrow_mut().undo_delete();
        if let Some(id) = restored {
            self.show_note(&id)?;
            self.schedule_save();
        }
        Ok(())
    }

    pub fn show_all(self: &Rc<Self>) -> Result<(), slint::PlatformError> {
        let mut notes = self.app.borrow().notes().to_vec();
        notes.sort_by_key(|n| n.z);
        for note in notes {
            self.show_note(&note.id)?;
        }
        self.schedule_save();
        Ok(())
    }

    pub fn quit(&self) {
        if !self.save() {
            return;
        }
        let ids: Vec<_> = self.windows.borrow().keys().cloned().collect();
        for id in ids {
            self.hide_note(&id);
        }
        let _ = slint::quit_event_loop();
    }

    fn report(&self, result: Result<(), slint::PlatformError>) {
        if let Err(error) = result {
            logging::error(&format!("Could not open a note window: {error}"));
            for window in self.windows.borrow().values() {
                window.set_save_error(format!("Could not open a note: {error}").into());
            }
        }
    }
}

pub fn run() -> Result<(), slint::PlatformError> {
    let position_supported = native::initialize()?;
    slint::set_xdg_app_id("sticky-notes")?;
    let desktop = Desktop::new(
        Rc::new(RefCell::new(Application::system())),
        position_supported,
    );
    let startup_error = Rc::new(RefCell::new(None));
    Timer::single_shot(Duration::ZERO, {
        let desktop = desktop.clone();
        let startup_error = startup_error.clone();
        move || {
            if let Err(error) = desktop.start() {
                *startup_error.borrow_mut() = Some(error);
                let _ = slint::quit_event_loop();
            }
        }
    });
    let result = slint::run_event_loop_until_quit();
    desktop.save_timer.stop();
    desktop.capture_all_geometry();
    desktop.app.borrow_mut().persist_if_dirty();
    result?;
    if let Some(error) = startup_error.borrow_mut().take() {
        return Err(error);
    }
    Ok(())
}
