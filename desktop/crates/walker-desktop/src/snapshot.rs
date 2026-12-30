//! Window snapshots rendered by the app itself (software renderer → PNG), for visual checks and
//! documentation without driving the desktop.

use std::path::Path;

/// Render the window's current frame and save it as a PNG.
pub fn save(window: &slint::Window, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let buffer = window.take_snapshot()?;
    let file = std::fs::File::create(path)?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), buffer.width(), buffer.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(buffer.as_bytes())?;
    Ok(())
}
