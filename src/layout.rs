//! Desktop placement in physical screen coordinates; note sizes are logical pixels.

pub const DEFAULT_WIDTH: f32 = 252.0;
pub const DEFAULT_HEIGHT: f32 = 252.0;
pub const MIN_SIZE: f32 = 160.0;
pub const SCREEN_PADDING: f32 = 32.0;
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

    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub bounds: Rect,
    pub scale: f32,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            bounds: Rect {
                x: 0.0,
                y: 0.0,
                width: 1200.0,
                height: 800.0,
            },
            scale: 1.0,
        }
    }
}

impl Screen {
    pub fn valid(&self) -> bool {
        [
            self.bounds.x,
            self.bounds.y,
            self.bounds.width,
            self.bounds.height,
            self.scale,
        ]
        .iter()
        .all(|v| v.is_finite())
            && self.scale > 0.0
            && self.bounds.width > 0.0
            && self.bounds.height > 0.0
    }
}

pub fn screen_at(screens: &[Screen], x: f32, y: f32) -> Screen {
    screens
        .iter()
        .find(|s| s.bounds.contains(x, y))
        .copied()
        .or_else(|| screens.first().copied())
        .unwrap_or_default()
}

/// A visible header means a user can still recover a partly off-screen window.
pub fn header_visible(screens: &[Screen], x: f32, y: f32, logical_width: f32) -> bool {
    screens.iter().any(|s| {
        let b = s.bounds;
        y >= b.y
            && y + 28.0 * s.scale <= b.y + b.height
            && x + logical_width * s.scale >= b.x + 48.0 * s.scale
            && x <= b.x + b.width - 48.0 * s.scale
    })
}

/// Keep restored windows usable after unplugging a monitor or reducing resolution.
/// x/y are physical positions; width/height remain DPI-independent logical sizes.
pub fn fit_geometry(x: f32, y: f32, width: f32, height: f32, screens: &[Screen]) -> Rect {
    let screen = screen_at(screens, x, y);
    let b = screen.bounds;
    let margin = SCREEN_PADDING * screen.scale;
    let width = width
        .max(MIN_SIZE)
        .min(((b.width - 2.0 * margin) / screen.scale).max(MIN_SIZE));
    let height = height
        .max(MIN_SIZE)
        .min(((b.height - 2.0 * margin) / screen.scale).max(MIN_SIZE));
    Rect {
        x: x.clamp(b.x, (b.x + b.width - width * screen.scale).max(b.x)),
        y: y.clamp(b.y, (b.y + b.height - height * screen.scale).max(b.y)),
        width,
        height,
    }
}

/// Search the actual screens, not an unbounded board. On a full desktop, cascade
/// within the screen so a new note's header is always reachable.
pub fn find_free_position(
    existing: &[Rect],
    width: f32,
    height: f32,
    screens: &[Screen],
) -> (f32, f32) {
    for screen in screens {
        let b = screen.bounds;
        let gap = SCREEN_PADDING * screen.scale;
        let w = width * screen.scale;
        let h = height * screen.scale;
        let columns = ((b.width - gap) / (w + gap)).floor().max(1.0) as usize;
        let rows = ((b.height - gap) / (h + gap)).floor().max(1.0) as usize;
        for row in 0..rows {
            for col in 0..columns {
                let candidate = Rect {
                    x: b.x + gap + col as f32 * (w + gap),
                    y: b.y + gap + row as f32 * (h + gap),
                    width: w,
                    height: h,
                };
                if !existing.iter().any(|r| candidate.overlaps(r)) {
                    return (candidate.x, candidate.y);
                }
            }
        }
    }
    let screen = screens.first().copied().unwrap_or_default();
    let offset = SCREEN_PADDING + (existing.len() % 6) as f32 * 28.0;
    let fitted = fit_geometry(
        screen.bounds.x + offset * screen.scale,
        screen.bounds.y + offset * screen.scale,
        width,
        height,
        &[screen],
    );
    (fitted.x, fitted.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_space_is_used_before_stacking() {
        let screens = [Screen::default()];
        let mut existing = Vec::new();
        for _ in 0..8 {
            let (x, y) = find_free_position(&existing, DEFAULT_WIDTH, DEFAULT_HEIGHT, &screens);
            let rect = Rect {
                x,
                y,
                width: DEFAULT_WIDTH,
                height: DEFAULT_HEIGHT,
            };
            assert!(header_visible(&screens, x, y, DEFAULT_WIDTH));
            assert!(!existing.iter().any(|r| rect.overlaps(r)));
            existing.push(rect);
        }
    }

    #[test]
    fn full_desktop_never_creates_unreachable_notes() {
        let screen = Screen::default();
        let existing = [screen.bounds];
        let (x, y) = find_free_position(&existing, DEFAULT_WIDTH, DEFAULT_HEIGHT, &[screen]);
        assert!(header_visible(&[screen], x, y, DEFAULT_WIDTH));
    }

    #[test]
    fn negative_monitor_coordinates_and_dpi_are_supported() {
        let screen = Screen {
            bounds: Rect {
                x: -2560.0,
                y: -200.0,
                width: 2560.0,
                height: 1440.0,
            },
            scale: 2.0,
        };
        let rect = fit_geometry(-2200.0, -100.0, 300.0, 400.0, &[screen]);
        assert_eq!(
            rect,
            Rect {
                x: -2200.0,
                y: -100.0,
                width: 300.0,
                height: 400.0
            }
        );
        assert!(header_visible(&[screen], rect.x, rect.y, rect.width));
        assert!(!header_visible(&[screen], 3000.0, 2000.0, rect.width));
    }

    #[test]
    fn oversized_notes_fit_after_screen_changes() {
        let screen = Screen::default();
        let rect = fit_geometry(4000.0, 2000.0, 3000.0, 2000.0, &[screen]);
        assert!(rect.x + rect.width <= screen.bounds.width);
        assert!(rect.y + rect.height <= screen.bounds.height);
        assert!(rect.width >= MIN_SIZE && rect.height >= MIN_SIZE);
    }
}
