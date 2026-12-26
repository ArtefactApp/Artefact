//! The look of a scanned page, for the Scan screen's preview: the engine's own camera clean-up
//! (`page_enhance_camera`'s pixels) on a picture, without a document.

use pdfcraft_engine::camera_clean::{self, Look, Pixels};

use crate::RenderedImage;

/// `rgba` (`width` x `height`) as the scan look `mode` (original, colour, greyscale, bw) at
/// `level` (0 to 100) shows it; None when the mode or the size is not valid.
pub fn scan_look(rgba: &[u8], width: u32, height: u32, mode: &str, level: u8) -> Option<RenderedImage> {
    let look = Look::from_name(mode)?;
    let n = (width as usize).checked_mul(height as usize)?;
    if rgba.len() != n.checked_mul(4)? {
        return None;
    }
    let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let out = match camera_clean::apply(&rgb, width, height, look, level)? {
        Pixels::Rgb(v) => v.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        Pixels::Grey(v) => v.iter().flat_map(|&g| [g, g, g, 255]).collect(),
    };
    Some(RenderedImage { width, height, rgba: out })
}
