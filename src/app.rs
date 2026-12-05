//! Application state for independent desktop notes. Independent of Slint so it
//! can be unit-tested without a window.

use crate::layout::{self, Rect, Screen};
use crate::store::{self, NoteRecord};

#[derive(Debug, Clone, PartialEq)]
pub struct ViewNote {
    pub id: String,
    pub text: String,
    pub color: i32,
    pub pinned: bool,
    pub font_size: i32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub z: i32,
}

impl From<&NoteRecord> for ViewNote {
    fn from(note: &NoteRecord) -> Self {
        Self {
            id: note.id.clone(),
            text: note.text.clone(),
            color: note.color,
            pinned: note.pinned,
            font_size: note.font_size,
            x: note.x,
            y: note.y,
            width: note.width,
            height: note.height,
            z: note.z,
        }
    }
}

impl From<&ViewNote> for NoteRecord {
    fn from(note: &ViewNote) -> Self {
        Self {
            id: note.id.clone(),
            text: note.text.clone(),
            color: note.color,
            pinned: note.pinned,
            font_size: note.font_size,
            x: note.x,
            y: note.y,
            width: note.width,
            height: note.height,
            z: note.z,
        }
    }
}

type SaveCallback = Box<dyn FnMut(&[NoteRecord], u64) -> bool>;

pub struct Application {
    notes: Vec<ViewNote>,
    next_id: u64,
    next_z: i32,
    screens: Vec<Screen>,
    dirty: bool,
    deleted_note: Option<(usize, ViewNote)>,
    save: SaveCallback,
}

impl Application {
    pub fn new(notes: Vec<NoteRecord>, next_id: u64, save: SaveCallback) -> Self {
        let next_z = notes.iter().map(|note| note.z).max().unwrap_or(0) + 1;
        Self {
            notes: notes.iter().map(ViewNote::from).collect(),
            next_id: next_id.max(1),
            next_z: next_z.max(1),
            screens: vec![Screen::default()],
            dirty: false,
            deleted_note: None,
            save,
        }
    }

    pub fn system() -> Self {
        let path = store::config_path();
        let (notes, next_id) = store::load_notes(&path);
        Self::new(
            notes,
            next_id,
            Box::new(move |notes, next_id| store::save_notes(notes, next_id, &path).is_ok()),
        )
    }

    pub fn notes(&self) -> &[ViewNote] {
        &self.notes
    }

    pub fn set_screens(&mut self, screens: Vec<Screen>) {
        let screens: Vec<_> = screens.into_iter().filter(Screen::valid).collect();
        if !screens.is_empty() {
            self.screens = screens;
        }
    }

    pub fn fit_note_to_desktop(&mut self, id: &str) {
        let Some(note) = self.notes.iter().find(|n| n.id == id) else {
            return;
        };
        let mut geometry =
            layout::fit_geometry(note.x, note.y, note.width, note.height, &self.screens);
        if !layout::header_visible(&self.screens, note.x, note.y, note.width) {
            let existing = self.desktop_rects();
            (geometry.x, geometry.y) = layout::find_free_position(
                &existing,
                geometry.width,
                geometry.height,
                &self.screens,
            );
        }
        self.set_geometry(id, geometry.x, geometry.y, geometry.width, geometry.height);
    }

    pub fn place_new_note(&mut self, id: &str) {
        let Some(note) = self.notes.iter().find(|n| n.id == id).cloned() else {
            return;
        };
        let existing: Vec<_> = self
            .notes
            .iter()
            .filter(|n| n.id != id)
            .map(|n| {
                let scale = layout::screen_at(&self.screens, n.x, n.y).scale;
                Rect {
                    width: n.width * scale,
                    height: n.height * scale,
                    ..n.rect()
                }
            })
            .collect();
        let (x, y) = layout::find_free_position(&existing, note.width, note.height, &self.screens);
        self.set_geometry(id, x, y, note.width, note.height);
    }

    fn desktop_rects(&self) -> Vec<Rect> {
        self.notes
            .iter()
            .map(|n| {
                let scale = layout::screen_at(&self.screens, n.x, n.y).scale;
                Rect {
                    width: n.width * scale,
                    height: n.height * scale,
                    ..n.rect()
                }
            })
            .collect()
    }

    pub fn create_note(&mut self) -> &ViewNote {
        let existing = self.desktop_rects();
        let (x, y) = layout::find_free_position(
            &existing,
            layout::DEFAULT_WIDTH,
            layout::DEFAULT_HEIGHT,
            &self.screens,
        );
        let id = format!("note-{}", self.next_id);
        self.next_id += 1;
        let color = ((self.notes.len()) as i32) % store::COLOR_COUNT;
        let z = self.next_z;
        self.next_z += 1;
        self.notes.push(ViewNote {
            id,
            text: String::new(),
            color,
            pinned: false,
            font_size: store::DEFAULT_FONT_SIZE,
            x,
            y,
            width: layout::DEFAULT_WIDTH,
            height: layout::DEFAULT_HEIGHT,
            z,
        });
        self.dirty = true;
        self.notes.last().expect("just pushed")
    }

    pub fn delete_note(&mut self, id: &str) -> bool {
        if let Some(index) = self.notes.iter().position(|note| note.id == id) {
            self.deleted_note = Some((index, self.notes.remove(index)));
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn can_undo_delete(&self) -> bool {
        self.deleted_note.is_some()
    }

    /// Restore the last deleted note, including its text, color and geometry.
    pub fn undo_delete(&mut self) -> Option<String> {
        let (index, mut note) = self.deleted_note.take()?;
        note.z = self.next_z;
        self.next_z += 1;
        let id = note.id.clone();
        self.notes.insert(index.min(self.notes.len()), note);
        self.dirty = true;
        Some(id)
    }

    pub fn set_text(&mut self, id: &str, text: String) -> bool {
        if let Some(note) = self.notes.iter_mut().find(|note| note.id == id) {
            if note.text != text {
                note.text = text;
                self.dirty = true;
            }
            true
        } else {
            false
        }
    }

    pub fn set_color(&mut self, id: &str, color: i32) -> bool {
        let color = color.clamp(0, store::COLOR_COUNT - 1);
        if let Some(note) = self.notes.iter_mut().find(|note| note.id == id) {
            if note.color != color {
                note.color = color;
                self.dirty = true;
            }
            true
        } else {
            false
        }
    }

    pub fn set_font_size(&mut self, id: &str, font_size: i32) -> bool {
        let font_size = store::clamp_font_size(font_size);
        if let Some(note) = self.notes.iter_mut().find(|note| note.id == id) {
            if note.font_size != font_size {
                note.font_size = font_size;
                self.dirty = true;
            }
            true
        } else {
            false
        }
    }

    /// Steps this note's text size. `None` when the note does not exist.
    pub fn adjust_font_size(
        &mut self,
        id: &str,
        adjustment: store::FontSizeAdjustment,
    ) -> Option<i32> {
        let current = self.notes.iter().find(|note| note.id == id)?.font_size;
        let next = store::next_font_size(current, adjustment);
        self.set_font_size(id, next).then_some(next)
    }

    pub fn set_pinned(&mut self, id: &str, pinned: bool) -> bool {
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
            if note.pinned != pinned {
                note.pinned = pinned;
                self.dirty = true;
            }
            true
        } else {
            false
        }
    }

    pub fn set_geometry(&mut self, id: &str, x: f32, y: f32, width: f32, height: f32) -> bool {
        if ![x, y, width, height].iter().all(|value| value.is_finite()) {
            return false;
        }
        if let Some(note) = self.notes.iter_mut().find(|note| note.id == id) {
            let width = width.max(layout::MIN_SIZE);
            let height = height.max(layout::MIN_SIZE);
            if note.x != x || note.y != y || note.width != width || note.height != height {
                note.x = x;
                note.y = y;
                note.width = width;
                note.height = height;
                self.dirty = true;
            }
            true
        } else {
            false
        }
    }

    pub fn bring_to_front(&mut self, id: &str) -> bool {
        if let Some(note) = self.notes.iter_mut().find(|note| note.id == id) {
            if note.z != self.next_z - 1 {
                note.z = self.next_z;
                self.next_z += 1;
                self.dirty = true;
            }
            true
        } else {
            false
        }
    }

    pub fn persist_if_dirty(&mut self) -> bool {
        if !self.dirty {
            return true;
        }
        let records: Vec<NoteRecord> = self.notes.iter().map(NoteRecord::from).collect();
        if (self.save)(&records, self.next_id) {
            self.dirty = false;
            true
        } else {
            false
        }
    }

    pub fn persist(&mut self) -> bool {
        self.dirty = true;
        self.persist_if_dirty()
    }
}

impl ViewNote {
    fn rect(&self) -> Rect {
        Rect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn app_with_saver() -> (Application, Rc<RefCell<Vec<NoteRecord>>>) {
        let saved = Rc::new(RefCell::new(Vec::new()));
        let sink = saved.clone();
        let app = Application::new(
            Vec::new(),
            1,
            Box::new(move |notes, _| {
                *sink.borrow_mut() = notes.to_vec();
                true
            }),
        );
        (app, saved)
    }

    #[test]
    fn create_note_assigns_unique_ids_and_positions() {
        let (mut app, _) = app_with_saver();
        let first_id = app.create_note().id.clone();
        let second_id = app.create_note().id.clone();
        assert_ne!(first_id, second_id);
        assert!(!app.notes()[0].rect().overlaps(&app.notes()[1].rect()));
    }

    #[test]
    fn persist_writes_current_notes() {
        let (mut app, saved) = app_with_saver();
        app.create_note();
        assert!(app.persist());
        assert_eq!(saved.borrow().len(), 1);
    }

    #[test]
    fn undo_delete_restores_content_and_geometry() {
        let (mut app, _) = app_with_saver();
        let id = app.create_note().id.clone();
        app.set_text(&id, "Do not lose this".into());
        app.set_color(&id, 4);
        app.set_geometry(&id, 17.0, 0.0, 340.0, 410.0);
        let original = app.notes()[0].clone();
        assert!(app.delete_note(&id));
        assert!(app.can_undo_delete());
        assert!(!app.delete_note("missing"));
        assert_eq!(app.undo_delete(), Some(id));
        let restored = &app.notes()[0];
        assert_eq!(restored.text, original.text);
        assert_eq!(restored.color, original.color);
        assert_eq!(restored.rect(), original.rect());
        assert!(restored.z > original.z);
        assert!(!app.can_undo_delete());
        assert_eq!(app.undo_delete(), None);
    }

    #[test]
    fn geometry_is_finite_and_preserves_negative_desktop_coordinates() {
        let (mut app, _) = app_with_saver();
        let id = app.create_note().id.clone();
        assert!(app.set_geometry(&id, -20.0, -30.0, 1.0, 2.0));
        assert_eq!(
            app.notes()[0].rect(),
            Rect {
                x: -20.0,
                y: -30.0,
                width: layout::MIN_SIZE,
                height: layout::MIN_SIZE
            }
        );
        assert!(!app.set_geometry(&id, f32::NAN, 0.0, 200.0, 200.0));
        assert!(!app.set_geometry(&id, 0.0, 0.0, f32::INFINITY, 200.0));
        assert!(app.persist_if_dirty());
    }

    #[test]
    fn disconnected_monitor_notes_are_recovered_without_collapsing() {
        let (mut app, _) = app_with_saver();
        let first = app.create_note().id.clone();
        let second = app.create_note().id.clone();
        app.set_geometry(&first, 5000.0, 2000.0, 252.0, 252.0);
        app.set_geometry(&second, 5500.0, 2000.0, 252.0, 252.0);
        app.set_screens(vec![Screen::default()]);
        app.fit_note_to_desktop(&first);
        app.fit_note_to_desktop(&second);
        assert!(!app.notes()[0].rect().overlaps(&app.notes()[1].rect()));
        for note in app.notes() {
            assert!(layout::header_visible(
                &[Screen::default()],
                note.x,
                note.y,
                note.width
            ));
        }
    }

    #[test]
    fn restored_right_hand_notes_keep_their_positions_on_scaled_monitors() {
        let (mut app, saved) = app_with_saver();
        let first = app.create_note().id.clone();
        let second = app.create_note().id.clone();
        app.set_geometry(&first, 7400.0, 150.0, 252.0, 252.0);
        app.set_geometry(&second, 7400.0, 850.0, 252.0, 252.0);
        let original = app.notes().to_vec();
        app.set_screens(vec![
            Screen {
                bounds: Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 5120.0,
                    height: 2160.0,
                },
                scale: 2.0,
            },
            Screen {
                bounds: Rect {
                    x: 5120.0,
                    y: 0.0,
                    width: 3072.0,
                    height: 1920.0,
                },
                scale: 2.0,
            },
        ]);
        app.fit_note_to_desktop(&first);
        app.fit_note_to_desktop(&second);
        assert_eq!(app.notes(), original);
        assert!(app.persist());
        assert_eq!(saved.borrow()[0].rect(), original[0].rect());
        assert_eq!(saved.borrow()[1].rect(), original[1].rect());
    }

    #[test]
    fn disconnected_monitor_recovery_uses_physical_sizes_at_double_scale() {
        let (mut app, _) = app_with_saver();
        let first = app.create_note().id.clone();
        let second = app.create_note().id.clone();
        app.set_geometry(&first, 10000.0, 2000.0, 252.0, 252.0);
        app.set_geometry(&second, 10500.0, 2000.0, 252.0, 252.0);
        let screen = Screen {
            bounds: Rect {
                x: 0.0,
                y: 0.0,
                width: 1920.0,
                height: 1080.0,
            },
            scale: 2.0,
        };
        app.set_screens(vec![screen]);
        app.fit_note_to_desktop(&first);
        app.fit_note_to_desktop(&second);
        let rects = app.desktop_rects();
        assert!(!rects[0].overlaps(&rects[1]));
        for note in app.notes() {
            assert!(layout::header_visible(
                &[screen],
                note.x,
                note.y,
                note.width
            ));
        }
    }

    #[test]
    fn new_notes_use_the_discovered_monitor_scale() {
        let (mut app, _) = app_with_saver();
        let id = app.create_note().id.clone();
        app.set_screens(vec![Screen {
            scale: 2.0,
            ..Screen::default()
        }]);
        app.place_new_note(&id);
        assert_eq!((app.notes()[0].x, app.notes()[0].y), (64.0, 64.0));
    }

    #[test]
    fn failed_save_keeps_changes_dirty_for_retry() {
        let calls = Rc::new(RefCell::new(0));
        let sink = calls.clone();
        let mut app = Application::new(
            Vec::new(),
            1,
            Box::new(move |_, _| {
                *sink.borrow_mut() += 1;
                *sink.borrow() > 1
            }),
        );
        app.create_note();
        assert!(!app.persist_if_dirty());
        assert!(app.persist_if_dirty());
        assert!(app.persist_if_dirty());
        assert_eq!(*calls.borrow(), 2);
    }

    #[test]
    fn delete_and_edit_mark_dirty_state() {
        let (mut app, saved) = app_with_saver();
        let id = app.create_note().id.clone();
        app.set_text(&id, "hello".into());
        app.set_color(&id, 3);
        app.set_geometry(&id, 50.0, 90.0, 200.0, 200.0);
        assert!(app.persist_if_dirty());
        assert_eq!(saved.borrow()[0].text, "hello");
        assert_eq!(saved.borrow()[0].color, 3);
        app.delete_note(&id);
        assert!(app.persist_if_dirty());
        assert!(saved.borrow().is_empty());
    }

    #[test]
    fn font_size_is_per_note_clamped_and_saved() {
        let (mut app, saved) = app_with_saver();
        let first = app.create_note().id.clone();
        let second = app.create_note().id.clone();
        assert_eq!(app.notes()[0].font_size, store::DEFAULT_FONT_SIZE);
        assert_eq!(
            app.notes()
                .iter()
                .find(|note| note.id == second)
                .unwrap()
                .font_size,
            store::DEFAULT_FONT_SIZE
        );
        assert_eq!(
            app.adjust_font_size(&first, store::FontSizeAdjustment::Increase),
            Some(store::DEFAULT_FONT_SIZE + store::FONT_SIZE_STEP)
        );
        assert_eq!(
            app.notes()
                .iter()
                .find(|note| note.id == second)
                .unwrap()
                .font_size,
            store::DEFAULT_FONT_SIZE
        );
        assert_eq!(
            app.adjust_font_size("missing", store::FontSizeAdjustment::Increase),
            None
        );
        for _ in 0..100 {
            app.adjust_font_size(&first, store::FontSizeAdjustment::Increase);
        }
        assert_eq!(app.notes()[0].font_size, store::MAX_FONT_SIZE);
        assert_eq!(
            app.adjust_font_size(&first, store::FontSizeAdjustment::Increase),
            Some(store::MAX_FONT_SIZE)
        );
        for _ in 0..100 {
            app.adjust_font_size(&first, store::FontSizeAdjustment::Decrease);
        }
        assert_eq!(app.notes()[0].font_size, store::MIN_FONT_SIZE);
        assert_eq!(
            app.adjust_font_size(&first, store::FontSizeAdjustment::Reset),
            Some(store::DEFAULT_FONT_SIZE)
        );
        assert!(app.set_font_size(&first, 1_000));
        assert_eq!(app.notes()[0].font_size, store::MAX_FONT_SIZE);
        assert!(!app.set_font_size("missing", 20));
        assert!(app.persist_if_dirty());
        assert_eq!(saved.borrow()[0].font_size, store::MAX_FONT_SIZE);
        assert_eq!(saved.borrow()[1].font_size, store::DEFAULT_FONT_SIZE);
    }

    #[test]
    fn undo_delete_restores_font_size() {
        let (mut app, _) = app_with_saver();
        let id = app.create_note().id.clone();
        app.adjust_font_size(&id, store::FontSizeAdjustment::Increase);
        let size = app.notes()[0].font_size;
        assert!(app.delete_note(&id));
        assert_eq!(app.undo_delete(), Some(id));
        assert_eq!(app.notes()[0].font_size, size);
    }
}
