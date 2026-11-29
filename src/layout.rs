//! Placement helpers so sticky notes do not stack on top of each other.

/// Default size of a new sticky note, in logical pixels.
pub const DEFAULT_WIDTH: f32 = 240.0;
pub const DEFAULT_HEIGHT: f32 = 240.0;

/// Board padding and cascade step used when creating notes.
pub const BOARD_PADDING: f32 = 24.0;
pub const CASCADE_STEP: f32 = 28.0;
pub const TOOLBAR_HEIGHT: f32 = 64.0;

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
/// Tries a cascade first (classic sticky-notes feel), then walks a grid so
/// notes never land on top of existing ones when the board still has room.
pub fn find_free_position(existing: &[Rect], width: f32, height: f32, board_width: f32) -> (f32, f32) {
    let start_y = TOOLBAR_HEIGHT + BOARD_PADDING;
    let usable_width = board_width.max(width + BOARD_PADDING * 2.0);

    for index in 0..64 {
        let x = BOARD_PADDING + (index as f32) * CASCADE_STEP;
        let y = start_y + (index as f32) * CASCADE_STEP;
        let candidate = Rect {
            x,
            y,
            width,
            height,
        };
        if x + width + BOARD_PADDING <= usable_width && !overlaps_any(&candidate, existing) {
            return (x, y);
        }
    }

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

    // Last resort: cascade from the origin even if the board is crowded.
    let n = existing.len() as f32;
    (
        BOARD_PADDING + n * CASCADE_STEP,
        start_y + n * CASCADE_STEP,
    )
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
    fn first_note_starts_below_toolbar() {
        let (x, y) = find_free_position(&[], DEFAULT_WIDTH, DEFAULT_HEIGHT, 1200.0);
        assert_eq!(x, BOARD_PADDING);
        assert_eq!(y, TOOLBAR_HEIGHT + BOARD_PADDING);
    }

    #[test]
    fn second_note_cascades_away_from_first() {
        let first = Rect {
            x: BOARD_PADDING,
            y: TOOLBAR_HEIGHT + BOARD_PADDING,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        };
        let (x, y) = find_free_position(&[first], DEFAULT_WIDTH, DEFAULT_HEIGHT, 1200.0);
        assert!(x > first.x || y > first.y);
        let second = Rect {
            x,
            y,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        };
        assert!(!first.overlaps(&second));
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
