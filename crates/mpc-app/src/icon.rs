//! The window icon and the app id the desktop matches it by.

use std::sync::Arc;

/// The Wayland app id and X11 class; the desktop entry is named after it.
pub const APP_ID: &str = "mpc-rs";

const PNG: &[u8] = include_bytes!("../../../assets/icons/mpc-rs-256.png");

/// The 256 px icon as RGBA, or None if it cannot be decoded.
pub fn data() -> Option<Arc<egui::IconData>> {
    let mut d = png::Decoder::new(std::io::Cursor::new(PNG));
    d.set_transformations(png::Transformations::EXPAND);
    let mut reader = d.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    (info.color_type == png::ColorType::Rgba).then(|| {
        buf.truncate(info.buffer_size());
        Arc::new(egui::IconData {
            rgba: buf,
            width: info.width,
            height: info.height,
        })
    })
}

/// The window options every window of the app shares.
pub fn viewport(title: &str) -> egui::ViewportBuilder {
    let v = egui::ViewportBuilder::default()
        .with_title(title)
        .with_app_id(APP_ID);
    match data() {
        Some(icon) => v.with_icon(icon),
        None => v,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_icon_decodes_to_square_rgba() {
        let icon = super::data().expect("the committed icon decodes");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        assert!(
            icon.rgba.chunks(4).any(|p| p[3] == 0),
            "transparent corners"
        );
    }
}
