use egui::{Key, Pos2, Rect, Vec2, pos2, vec2};
use mpc_core::PADS;
use mpc_core::expression::AUDIBLE_FLOOR;

pub const KEY_VELOCITY: u8 = 100;

/// Keyboard rows match the pad rows: bottom row z x c v is pads 1-4.
pub const KEY_ROWS: [[Key; 4]; 4] = [
    [Key::Z, Key::X, Key::C, Key::V],
    [Key::A, Key::S, Key::D, Key::F],
    [Key::Q, Key::W, Key::E, Key::R],
    [Key::Num1, Key::Num2, Key::Num3, Key::Num4],
];

pub const KEY_LABELS: [&str; PADS] = [
    "Z", "X", "C", "V", "A", "S", "D", "F", "Q", "W", "E", "R", "1", "2", "3", "4",
];

pub fn key_pad(key: Key) -> Option<usize> {
    KEY_ROWS
        .iter()
        .enumerate()
        .find_map(|(row, keys)| keys.iter().position(|k| *k == key).map(|col| row * 4 + col))
}

/// Pad index (0 = pad 1) of a grid cell counted from the top-left.
pub fn pad_for_cell(row_from_top: usize, col: usize) -> usize {
    (3 - row_from_top) * 4 + col
}

/// A centred square 4x4 grid inside `area`; index 0 is pad 1, bottom-left.
pub fn pad_rects(area: Rect, gap: f32) -> [Rect; PADS] {
    let side = area.width().min(area.height()).max(0.0);
    let origin = area.center() - Vec2::splat(side / 2.0);
    let cell = ((side - gap * 3.0) / 4.0).max(0.0);
    let mut rects = [Rect::NOTHING; PADS];
    for row in 0..4 {
        for col in 0..4 {
            let min = origin + vec2(col as f32 * (cell + gap), row as f32 * (cell + gap));
            rects[pad_for_cell(row, col)] = Rect::from_min_size(min, Vec2::splat(cell));
        }
    }
    rects
}

pub fn pad_at(rects: &[Rect; PADS], pos: Pos2) -> Option<usize> {
    rects.iter().position(|r| r.contains(pos))
}

/// Top edge 127, bottom edge 1.
pub fn velocity_at(rect: Rect, pos: Pos2) -> u8 {
    if rect.height() <= 0.0 {
        return KEY_VELOCITY;
    }
    let up = ((rect.bottom() - pos.y) / rect.height()).clamp(0.0, 1.0);
    let floor = f32::from(AUDIBLE_FLOOR);
    (floor + up * (127.0 - floor)).round() as u8
}

pub fn split_probe(area: Rect, probe_height: f32) -> (Rect, Rect) {
    let h = probe_height.min(area.height() * 0.5);
    let probe = Rect::from_min_max(area.min, pos2(area.max.x, area.min.y + h));
    let pads = Rect::from_min_max(pos2(area.min.x, area.min.y + h), area.max);
    (probe, pads)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> [Rect; PADS] {
        pad_rects(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0)), 0.0)
    }

    #[test]
    fn pad_one_is_bottom_left_and_sixteen_top_right() {
        let r = grid();
        assert_eq!(pad_at(&r, pos2(10.0, 390.0)), Some(0));
        assert_eq!(pad_at(&r, pos2(390.0, 390.0)), Some(3));
        assert_eq!(pad_at(&r, pos2(10.0, 10.0)), Some(12));
        assert_eq!(pad_at(&r, pos2(390.0, 10.0)), Some(15));
        assert_eq!(pad_at(&r, pos2(150.0, 250.0)), Some(5));
        assert_eq!(pad_at(&r, pos2(-5.0, 10.0)), None);
    }

    #[test]
    fn keys_follow_the_pad_rows() {
        assert_eq!(key_pad(Key::Z), Some(0));
        assert_eq!(key_pad(Key::V), Some(3));
        assert_eq!(key_pad(Key::A), Some(4));
        assert_eq!(key_pad(Key::R), Some(11));
        assert_eq!(key_pad(Key::Num1), Some(12));
        assert_eq!(key_pad(Key::Num4), Some(15));
        assert_eq!(key_pad(Key::P), None);
        for (i, label) in KEY_LABELS.iter().enumerate() {
            let key = Key::from_name(label).unwrap();
            assert_eq!(key_pad(key), Some(i), "{label}");
        }
    }

    #[test]
    fn velocity_rises_toward_the_top_of_the_pad() {
        let r = Rect::from_min_size(pos2(0.0, 100.0), vec2(50.0, 100.0));
        assert_eq!(velocity_at(r, pos2(10.0, 100.0)), 127);
        assert_eq!(velocity_at(r, pos2(10.0, 150.0)), 84);
        assert_eq!(velocity_at(r, pos2(10.0, 200.0)), AUDIBLE_FLOOR);
        assert_eq!(velocity_at(r, pos2(10.0, 250.0)), AUDIBLE_FLOOR);
    }

    #[test]
    fn the_grid_is_square_and_centred() {
        let r = pad_rects(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 400.0)), 8.0);
        assert!((r[12].min.x - 200.0).abs() < 1e-3);
        assert!((r[3].max.x - 600.0).abs() < 1e-3);
        assert!((r[0].width() - r[0].height()).abs() < 1e-3);
    }
}
