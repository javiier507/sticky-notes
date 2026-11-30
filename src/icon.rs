//! Application icon for native windows (taskbar, title bar, Alt+Tab).
//!
//! Slint is built without image decoders to keep the binary small, so an
//! `@image-url` PNG would never decode at runtime. The icon is embedded here and
//! decoded once with the lightweight `png` crate instead.

use std::io::Cursor;

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

// 128 px covers Slint's 64 px logical icon target up to 2x scaling. A 256 px
// icon would exceed X11's maximum request size, and winit silently drops it.
const ICON_PNG: &[u8] = include_bytes!("../assets/icons/png/sticky-notes-128.png");

thread_local! {
    static ICON: Image = decode(ICON_PNG).unwrap_or_default();
}

/// The shared window icon. Cloning a Slint image only bumps a reference count.
pub fn app_icon() -> Image {
    ICON.with(Image::clone)
}

fn decode(bytes: &[u8]) -> Option<Image> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    if frame.color_type != png::ColorType::Rgba {
        return None;
    }
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &pixels[..frame.buffer_size()],
        frame.width,
        frame.height,
    );
    Some(Image::from_rgba8(buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icon_decodes_as_rgba() {
        let icon = decode(ICON_PNG).expect("the embedded icon must be an RGBA PNG");
        let size = icon.size();
        assert_eq!((size.width, size.height), (128, 128));
    }
}
