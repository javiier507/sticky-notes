//! Placement helpers so sticky notes do not stack on top of each other.

/// Default size of a new sticky note, in logical pixels.
pub const DEFAULT_WIDTH: f32 = 252.0;
pub const DEFAULT_HEIGHT: f32 = 252.0;
pub const MIN_SIZE: f32 = 160.0;

/// Board padding and cascade step used when creating notes.
pub const BOARD_PADDING: f32 = 24.0;
pub const CASCADE_STEP: f32 = 28.0;

/// Minimum overlap-free gap between note edges.
const EDGE_GAP: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.x + other.width + EDGE_GAP
            && self.x + self.width + EDGE_GAP > other.x
            && self.y < other.y + other.height + EDGE_GAP
            && self.y + self.height + EDGE_GAP > other.y
    }
}

/// Finds a free top-left position for a new note of the given size.
///
/// Fills each row before moving down. Coordinates are local to the workspace;
/// the toolbar must not be counted a second time here.
pub fn find_free_position(
    existing: &[Rect],
    width: f32,
    height: f32,
    board_width: f32,
) -> (f32, f32) {
    let start_y = BOARD_PADDING;
    let usable_width = board_width.max(width + BOARD_PADDING * 2.0);

    let step_x = width + BOARD_PADDING;
    let step_y = height + BOARD_PADDING;
    let columns = ((usable_width - BOARD_PADDING) / step_x).floor().max(1.0) as i32;
    for row in 0..64 {
        for column in 0..columns {
            let x = BOARD_PADDING + column as f32 * step_x;
            let y = start_y + row as f32 * step_y;
            let candidate = Rect {
                x,
                y,
                width,
                height,
            };
            if !overlaps_any(&candidate, existing) {
                return (x, y);
            }
        }
    }

    // The workspace scrolls, so prefer another row to an obscured note.
    let bottom = existing
        .iter()
        .map(|rect| rect.y + rect.height)
        .fold(start_y, f32::max);
    (BOARD_PADDING, bottom + BOARD_PADDING)
}

/// Nudges notes that overlap so a corrupted or migrated save file still opens
/// with a readable layout. Order is preserved; earlier notes keep their place.
pub fn resolve_overlaps(rects: &mut [Rect]) {
    for index in 0..rects.len() {
        for earlier in 0..index {
            let mut guard = 0;
            while rects[index].overlaps(&rects[earlier]) && guard < 64 {
                rects[index].x += CASCADE_STEP;
                rects[index].y += CASCADE_STEP;
                guard += 1;
            }
        }
    }
}

fn overlaps_any(candidate: &Rect, existing: &[Rect]) -> bool {
    existing.iter().any(|rect| candidate.overlaps(rect))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_note_uses_workspace_coordinates() {
        let (x, y) = find_free_position(&[], DEFAULT_WIDTH, DEFAULT_HEIGHT, 1200.0);
        assert_eq!(x, BOARD_PADDING);
        assert_eq!(y, BOARD_PADDING);
    }

    #[test]
    fn second_note_fills_the_first_row() {
        let first = Rect {
            x: BOARD_PADDING,
            y: BOARD_PADDING,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        };
        let (x, y) = find_free_position(&[first], DEFAULT_WIDTH, DEFAULT_HEIGHT, 1200.0);
        assert!(x > first.x);
        assert_eq!(y, first.y);
        let second = Rect {
            x,
            y,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        };
        assert!(!first.overlaps(&second));
    }

    #[test]
    fn crowded_workspace_places_notes_below_existing_content() {
        let huge = Rect {
            x: 0.0,
            y: 0.0,
            width: 1200.0,
            height: 30_000.0,
        };
        let (x, y) = find_free_position(&[huge], DEFAULT_WIDTH, DEFAULT_HEIGHT, 1200.0);
        assert!(!huge.overlaps(&Rect {
            x,
            y,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT
        }));
    }

    #[test]
    fn resolve_overlaps_separates_stacked_notes() {
        let mut rects = vec![
            Rect {
                x: 40.0,
                y: 80.0,
                width: DEFAULT_WIDTH,
                height: DEFAULT_HEIGHT,
            },
            Rect {
                x: 40.0,
                y: 80.0,
                width: DEFAULT_WIDTH,
                height: DEFAULT_HEIGHT,
            },
            Rect {
                x: 40.0,
                y: 80.0,
                width: DEFAULT_WIDTH,
                height: DEFAULT_HEIGHT,
            },
        ];
        resolve_overlaps(&mut rects);
        assert!(!rects[0].overlaps(&rects[1]));
        assert!(!rects[0].overlaps(&rects[2]));
        assert!(!rects[1].overlaps(&rects[2]));
    }
}
