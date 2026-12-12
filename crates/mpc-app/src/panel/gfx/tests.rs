use std::path::Path;

use egui::{Color32, Pos2, Rect, vec2};
use mpc_core::wav::Sample;

use super::common::{self, PARAM_ROWS, TAB_ROWS};
use super::data::*;
use super::demo::demo;
use super::grid::{cell_at, grid_layout};
use super::lists::{list_layout, name_layout, scroll_top, thumb, visible_rows};
use super::meters::{
    FLOOR_DB, compressor_curve, compressor_layout, format_time, meter_pos, record_layout, to_db,
};
use super::seq::{grid_lines, lanes_shown, seq_layout, step_layout, tick_x};
use super::theme::{Metrics, THEME};
use super::wave::{frames, peaks, sample_layout, view_range, x_at};
use super::{Screen, lcd_rect};
use crate::panel::Panel;
use crate::panel::layout::Layout;
use crate::panel::model::{PanelAction, PanelModel, PanelView};
use crate::panel::render::{Canvas, render};

fn sample(l: Vec<f32>, r: Vec<f32>) -> Sample {
    Sample { rate: 44_100, l, r }
}

#[test]
fn peaks_of_a_square_wave_hold_its_extremes_per_column() {
    let wave: Vec<f32> = (0..800)
        .map(|i| if (i / 50) % 2 == 0 { 0.5 } else { -0.5 })
        .collect();
    let s = sample(wave.clone(), wave);
    let p = peaks(&s, 0, 800, 8, None);
    assert_eq!(p.min.len(), 8);
    assert!(p.max.iter().all(|v| (*v - 0.5).abs() < 1e-6), "{:?}", p.max);
    assert!(p.min.iter().all(|v| (*v + 0.5).abs() < 1e-6), "{:?}", p.min);
    let p = peaks(&s, 0, 50, 4, None);
    assert!(
        p.min.iter().all(|v| (*v - 0.5).abs() < 1e-6),
        "the first half-cycle is all +0.5"
    );
}

#[test]
fn peaks_keep_the_channels_apart_and_sum_them_when_asked() {
    let s = sample(vec![0.9, -0.1, 0.2, 0.0], vec![-0.8, 0.3, 0.0, 0.0]);
    let l = peaks(&s, 0, 4, 1, Some(mpc_core::sample_edit::Channel::Left));
    let r = peaks(&s, 0, 4, 1, Some(mpc_core::sample_edit::Channel::Right));
    let both = peaks(&s, 0, 4, 1, None);
    assert_eq!((l.min[0], l.max[0]), (-0.1, 0.9));
    assert_eq!((r.min[0], r.max[0]), (-0.8, 0.3));
    assert_eq!((both.min[0], both.max[0]), (-0.8, 0.9));
}

#[test]
fn peaks_follow_the_zoomed_range() {
    let ramp: Vec<f32> = (0..1000).map(|i| i as f32 / 1000.0).collect();
    let s = sample(ramp.clone(), ramp);
    let p = peaks(&s, 500, 600, 10, None);
    assert!(
        (p.min[0] - 0.5).abs() < 1e-6 && (p.max[9] - 0.599).abs() < 1e-6,
        "{p:?}"
    );
    assert!(p.min.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn an_empty_sample_or_range_gives_flat_columns() {
    let empty = sample(Vec::new(), Vec::new());
    let p = peaks(&empty, 0, 100, 5, None);
    assert_eq!(p.min, vec![0.0; 5]);
    assert_eq!(p.max, vec![0.0; 5]);
    let s = sample(vec![1.0; 10], vec![1.0; 10]);
    assert_eq!(peaks(&s, 5, 5, 3, None).max, vec![0.0; 3]);
    assert!(peaks(&s, 0, 10, 0, None).max.is_empty());
}

#[test]
fn a_range_past_the_end_reads_silence_there() {
    let s = sample(vec![1.0; 100], vec![1.0; 100]);
    let p = peaks(&s, 50, 250, 4, None);
    assert_eq!(p.max, vec![1.0, 0.0, 0.0, 0.0]);
    assert_eq!(peaks(&s, 200, 300, 2, None).max, vec![0.0, 0.0]);
}

#[test]
fn zoom_zero_shows_everything_and_full_zoom_the_smallest_span() {
    assert_eq!(view_range(10_000, 0.5, 0.0), (0, 10_000));
    let (a, b) = view_range(10_000, 0.5, 100.0);
    assert_eq!(b - a, THEME.sizes.min_span);
    assert!(a <= 5000 && 5000 <= b);
    let (a, b) = view_range(10_000, 0.0, 100.0);
    assert_eq!(
        (a, b),
        (0, THEME.sizes.min_span),
        "stays inside at the start"
    );
    let (a, b) = view_range(10_000, 1.0, 60.0);
    assert_eq!(b, 10_000, "stays inside at the end");
    assert!(a > 0);
    assert_eq!(view_range(0, 0.5, 50.0), (0, 0));
    let mid = view_range(10_000, 0.5, 50.0);
    assert!(mid.1 - mid.0 < 10_000 && mid.1 - mid.0 > THEME.sizes.min_span);
}

#[test]
fn each_point_keeps_its_own_zoom() {
    let wave = super::demo::demo_sample(0.5, 1);
    let n = frames(Some(&wave));
    let mut s = SampleScreen {
        wave: Some(wave),
        start: 0.1,
        end: 0.9,
        loop_at: Some(0.5),
        zoom: [0.0, 100.0, 50.0],
        ..SampleScreen::default()
    };
    assert_eq!(s.view(), (0, n));
    s.focus = Focus::End;
    let (a, b) = s.view();
    assert_eq!(b - a, THEME.sizes.min_span);
    assert!(a as f64 <= 0.9 * n as f64 && 0.9 * n as f64 <= b as f64);
    s.focus = Focus::Loop;
    let (a, b) = s.view();
    assert!(b - a > THEME.sizes.min_span && b - a < n);
    s.slices = vec![0.1, 0.3, 0.6];
    s.slice = Some(1);
    s.focus = Focus::SliceEnd;
    assert_eq!(s.focus_at(), 0.6);
    assert_eq!(s.focus.zoom_index(), 1);
    s.slice = Some(2);
    assert_eq!(s.focus_at(), 0.9, "the last slice ends at End");
}

#[test]
fn markers_land_in_proportion_and_vanish_outside_the_view() {
    assert_eq!(x_at(0.5, 1000, (0, 1000), 200.0), Some(100.0));
    assert_eq!(x_at(0.25, 1000, (200, 300), 100.0), Some(50.0));
    assert_eq!(x_at(0.1, 1000, (200, 300), 100.0), None);
    assert_eq!(x_at(0.5, 0, (0, 0), 100.0), None);
}

#[test]
fn list_scrolling_keeps_the_selection_in_view() {
    assert_eq!(scroll_top(3, 5, 10, 0), 0, "everything fits");
    assert_eq!(scroll_top(0, 20, 6, 4), 0, "up past the top");
    assert_eq!(scroll_top(9, 20, 6, 0), 4, "down past the bottom");
    assert_eq!(scroll_top(5, 20, 6, 2), 2, "inside the window it stays");
    assert_eq!(scroll_top(19, 20, 6, 18), 14, "never past the end");
    assert_eq!(
        scroll_top(50, 20, 6, 0),
        14,
        "a selection out of range clamps"
    );
    assert_eq!(scroll_top(5, 20, 0, 0), 0);
    assert_eq!(thumb(10, 10, 0), (0.0, 1.0));
    assert_eq!(thumb(20, 5, 15), (0.75, 0.25));
    assert_eq!(thumb(20, 5, 99), (0.75, 0.25));
    assert_eq!(visible_rows(100.0, 20.0), 5);
    assert_eq!(visible_rows(99.0, 20.0), 4);
}

#[test]
fn sequence_grid_and_note_maths() {
    let g = grid_lines(2, 4);
    assert_eq!(g.len(), 8);
    assert_eq!(g[0], (0.0, true));
    assert_eq!(g[4], (0.5, true));
    assert!(!g[1].1);
    assert_eq!(tick_x(384, 1536, 100.0), Some(25.0));
    assert_eq!(tick_x(1536, 1536, 100.0), None);
    assert_eq!(tick_x(0, 0, 100.0), None);
    assert_eq!(lanes_shown(3, 5), 3);
    assert_eq!(lanes_shown(9, 5), 4);
    assert_eq!(lanes_shown(9, 0), 0);
}

#[test]
fn meter_and_compressor_maths() {
    assert_eq!(to_db(0.0), FLOOR_DB);
    assert!((to_db(1.0)).abs() < 1e-6);
    assert!((to_db(0.5) + 6.0206).abs() < 1e-3);
    assert_eq!(meter_pos(0.0), 1.0);
    assert_eq!(meter_pos(FLOOR_DB), 0.0);
    assert_eq!(meter_pos(-200.0), 0.0);
    assert!((meter_pos(FLOOR_DB / 2.0) - 0.5).abs() < 1e-6);
    assert_eq!(compressor_curve(0.3, 1.0), 0.3);
    assert!(compressor_curve(1.0, 1.0) < 0.5);
    assert_eq!(compressor_curve(1.0, 0.0), 1.0);
    assert_eq!(format_time(3.24), "00:03.2");
    assert_eq!(format_time(75.0), "01:15.0");
}

#[test]
fn battery_colour_follows_the_charge_bands() {
    use super::icons::battery_color;
    assert_eq!(battery_color(1.0), THEME.green);
    assert_eq!(battery_color(0.30), THEME.green);
    assert_eq!(battery_color(0.29), THEME.amber);
    assert_eq!(battery_color(0.15), THEME.amber);
    assert_eq!(battery_color(0.14), THEME.red);
    assert_eq!(battery_color(0.0), THEME.red);
}

#[test]
fn pads_lie_as_on_the_panel() {
    assert_eq!(cell_at(0), (3, 0));
    assert_eq!(cell_at(3), (3, 3));
    assert_eq!(cell_at(12), (0, 0));
    assert_eq!(cell_at(15), (0, 3));
}

const SIZES: [(&str, [f32; 2], f32); 5] = [
    ("400x860", [400.0, 860.0], 1.0),
    ("1280x800", [1280.0, 800.0], 1.0),
    ("2560x1600@2x", [1280.0, 800.0], 2.0),
    ("800x1280", [800.0, 1280.0], 1.0),
    ("1920x1200", [1920.0, 1200.0], 1.0),
];

fn metrics(size: [f32; 2], ppp: f32) -> Metrics {
    let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(size[0], size[1])));
    Metrics::new(lcd_rect(layout.display, layout.unit), ppp, &THEME)
}

fn inside(outer: Rect, r: Rect, what: &str) {
    if r == Rect::NOTHING {
        return;
    }
    let o = outer.expand(0.01);
    assert!(
        r.is_positive() && o.contains(r.min) && o.contains(r.max),
        "{what}: {r:?} outside {outer:?}"
    );
}

#[test]
fn every_layout_stays_inside_the_display_and_text_stays_legible() {
    for (name, size, ppp) in SIZES {
        let m = metrics(size, ppp);
        let d = m.rect;
        assert!(m.font >= THEME.sizes.min_font, "{name}");
        let budget = TAB_ROWS + 1.0 + PARAM_ROWS + 1.0;
        assert!(
            d.height() >= m.row * budget,
            "{name}: {d:?} too short for the sample page"
        );
        let w = sample_layout(&m);
        for (what, r) in [
            ("tabs", w.tabs),
            ("name", w.name),
            ("wave", w.wave),
            ("lane0", w.lanes[0]),
            ("lane1", w.lanes[1]),
            ("level", w.level),
            ("pan", w.pan),
            ("params", w.params),
        ] {
            inside(d, r, &format!("{name} sample {what}"));
        }
        assert!(w.lanes[0].height() >= m.row, "{name}: lanes {:?}", w.lanes);
        for (footer, params) in [(false, false), (true, false), (false, true), (true, true)] {
            let l = list_layout(&m, footer, params);
            inside(d, l.rows, &format!("{name} list rows"));
            inside(d, l.scrollbar, &format!("{name} list scrollbar"));
            assert!(l.visible >= 3, "{name}: {} list rows", l.visible);
            assert!(l.rows.top() + l.visible as f32 * l.row_h <= l.rows.bottom() + 0.01);
            for r in [l.footer, l.params].into_iter().flatten() {
                inside(d, r, &format!("{name} list footer/params"));
                assert!(
                    r.top() >= l.rows.bottom() - 0.01,
                    "{name}: footer overlaps rows"
                );
            }
        }
        let s = seq_layout(&m);
        for (what, r) in [
            ("header", s.header),
            ("name", s.name),
            ("sig", s.sig),
            ("pos", s.position),
            ("params", s.params),
        ] {
            inside(d, r, &format!("{name} seq {what}"));
        }
        assert!(
            s.position.bottom() <= s.params.top() + 0.01,
            "{name}: position over params"
        );
        if let Some(l) = s.lanes {
            inside(d, l, &format!("{name} seq lanes"));
        }
        let st = step_layout(&m);
        inside(d, st.rows, &format!("{name} step rows"));
        assert!(st.visible >= 2, "{name}: {} step rows", st.visible);
        let n = name_layout(&m);
        inside(d, n.field, &format!("{name} name field"));
        assert!(
            n.field.bottom() <= n.target.top() + 0.01,
            "{name}: field over target"
        );
        for stereo in [false, true] {
            let r = record_layout(&m, stereo);
            for mr in r.meters {
                inside(d, mr, &format!("{name} record meter"));
            }
            inside(d, r.centre, &format!("{name} record centre"));
        }
        let g = grid_layout(&m, true);
        for c in g.cells {
            inside(d, c, &format!("{name} grid cell"));
            assert!(
                c.height() >= m.font,
                "{name}: grid cell {c:?} lower than a line of text"
            );
        }
        let c = compressor_layout(&m);
        inside(d, c.curve, &format!("{name} compressor curve"));
        for r in c.meters {
            inside(d, r, &format!("{name} compressor meter"));
        }
        let f = common::frame(&m, 1.0, PARAM_ROWS);
        assert!(f.body.height() > 0.0, "{name}");
    }
}

struct Shown(Screen);

impl PanelModel for Shown {
    fn view(&self) -> PanelView {
        PanelView {
            gfx: Some(self.0.clone()),
            ..PanelView::default()
        }
    }

    fn act(&mut self, _action: PanelAction) {}
}

fn shot(screen: &Screen, size: [f32; 2], ppp: f32) -> Canvas {
    render(&mut Panel::new(Shown(screen.clone())), size, ppp, &[]).0
}

fn near(a: [u8; 3], b: Color32, tol: i32) -> bool {
    (0..3).all(|i| (i32::from(a[i]) - i32::from(b.to_array()[i])).abs() <= tol)
}

/// Pixels of colour `c` inside `r` (in points).
fn count(canvas: &Canvas, r: Rect, ppp: f32, c: Color32) -> usize {
    let x0 = (r.left() * ppp).max(0.0) as usize;
    let y0 = (r.top() * ppp).max(0.0) as usize;
    let x1 = ((r.right() * ppp) as usize).min(canvas.width);
    let y1 = ((r.bottom() * ppp) as usize).min(canvas.height);
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .filter(|&(x, y)| near(canvas.rgb(x, y), c, 12))
        .count()
}

fn find(name: &str) -> Screen {
    demo().into_iter().find(|(n, _)| *n == name).unwrap().1
}

#[test]
fn each_kind_of_screen_paints_what_it_shows() {
    let (size, ppp) = ([400.0, 860.0], 1.0);
    let m = metrics(size, ppp);
    let t = THEME;
    let checks: Vec<(&str, Rect, Color32, usize)> = vec![
        ("sample-trim", sample_layout(&m).lanes[0], t.wave, 200),
        ("sample-trim", sample_layout(&m).tabs, t.text, 100),
        (
            "sample-muted",
            sample_layout(&m).lanes[1],
            t.wave_muted,
            100,
        ),
        ("sample-chop", sample_layout(&m).wave, t.select, 100),
        (
            "record-recording",
            record_layout(&m, true).meters[0],
            t.green,
            50,
        ),
        (
            "record-recording",
            record_layout(&m, true).meters[1],
            t.red,
            4,
        ),
        ("sequence", seq_layout(&m).position, t.text, 50),
        ("step-edit", step_layout(&m).rows, t.select, 200),
        ("song", list_layout(&m, false, false).rows, t.select, 200),
        (
            "browser-files",
            list_layout(&m, true, false).scrollbar,
            t.text,
            10,
        ),
        ("name-entry", name_layout(&m).field, t.text, 150),
        ("padfx", grid_layout(&m, true).cells[3], t.accent, 10),
        ("mutes", grid_layout(&m, true).cells[1], t.red, 10),
        ("flexbeat", grid_layout(&m, true).cells[4], t.magenta, 3),
        ("compressor", compressor_layout(&m).curve, t.green, 20),
        ("compressor", compressor_layout(&m).meters[2], t.red, 5),
        (
            "popup-16level",
            m.rect.shrink(m.rect.height() * 0.3),
            t.text,
            50,
        ),
    ];
    let mut cache: Vec<(&str, Canvas)> = Vec::new();
    for (name, r, colour, at_least) in checks {
        if !cache.iter().any(|(n, _)| *n == name) {
            cache.push((name, shot(&find(name), size, ppp)));
        }
        let canvas = &cache.iter().find(|(n, _)| *n == name).unwrap().1;
        let got = count(canvas, r, ppp, colour);
        assert!(
            got >= at_least,
            "{name}: {got} pixels of {colour:?} in {r:?}"
        );
    }
}

#[test]
fn without_a_screen_the_text_display_still_draws() {
    let m = metrics([400.0, 860.0], 1.0);
    let canvas = shot(
        &Screen::Sample(SampleScreen::default()),
        [400.0, 860.0],
        1.0,
    );
    let wave = count(&canvas, sample_layout(&m).lanes[0], 1.0, THEME.wave);
    assert!(wave < 10, "no sample, no waveform: {wave}");
    let mut panel = Panel::new(crate::panel::DemoModel::with_drum_names());
    let (c, _) = render(&mut panel, [400.0, 860.0], 1.0, &[]);
    let r = m.rect;
    let lit = count(&c, r, 1.0, Color32::from_rgb(222, 226, 230));
    assert!(
        lit > 50,
        "the character grid draws when screen is None: {lit}"
    );
}

/// The display's pixels out of a whole-panel canvas: width, height, RGB.
fn crop(canvas: &Canvas, r: Rect, ppp: f32) -> (usize, usize, Vec<u8>) {
    let x0 = (r.left() * ppp).floor() as usize;
    let y0 = (r.top() * ppp).floor() as usize;
    let x1 = ((r.right() * ppp).ceil() as usize).min(canvas.width);
    let y1 = ((r.bottom() * ppp).ceil() as usize).min(canvas.height);
    let data = (y0..y1)
        .flat_map(|y| (x0..x1).flat_map(move |x| canvas.rgb(x, y)))
        .collect();
    (x1 - x0, y1 - y0, data)
}

fn write_png(path: &Path, w: usize, h: usize, data: &[u8]) {
    let file = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(data).unwrap();
}

/// Images stacked top to bottom with a grey gap, for reviewing several at once.
fn write_sheet(path: &Path, images: &[(usize, usize, Vec<u8>)]) {
    let gap = 6;
    let w = images.iter().map(|i| i.0).max().unwrap_or(0);
    let h: usize = images.iter().map(|i| i.1 + gap).sum();
    let mut out = vec![90u8; w * h * 3];
    let mut top = 0;
    for (iw, ih, data) in images {
        for y in 0..*ih {
            let row = &data[y * iw * 3..(y + 1) * iw * 3];
            let at = ((top + y) * w) * 3;
            out[at..at + iw * 3].copy_from_slice(row);
        }
        top += ih + gap;
    }
    write_png(path, w, h, &out);
}

/// `MPC_GFX_PNG_DIR=<dir>` writes every demo screen, cropped to the display, at each size.
#[test]
fn write_screen_pngs_for_review() {
    let Ok(dir) = std::env::var("MPC_GFX_PNG_DIR") else {
        return;
    };
    let only = std::env::var("MPC_GFX_PNG_ONLY").ok();
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    for (size_name, size, ppp) in SIZES {
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(size[0], size[1])));
        let per_sheet = if layout.display.width() * ppp < 500.0 {
            8
        } else {
            4
        };
        let (mut sheet, mut sheets) = (Vec::new(), 0);
        for (name, screen) in demo() {
            if only
                .as_deref()
                .is_some_and(|o| !name.contains(o) && !size_name.contains(o))
            {
                continue;
            }
            let canvas = shot(&screen, size, ppp);
            let img = crop(&canvas, layout.display, ppp);
            write_png(
                &dir.join(format!("{name}-{size_name}.png")),
                img.0,
                img.1,
                &img.2,
            );
            sheet.push(img);
            if sheet.len() == per_sheet {
                write_sheet(&dir.join(format!("sheet-{size_name}-{sheets}.png")), &sheet);
                sheet.clear();
                sheets += 1;
            }
        }
        if !sheet.is_empty() {
            write_sheet(&dir.join(format!("sheet-{size_name}-{sheets}.png")), &sheet);
        }
    }
}

#[test]
fn editor_peaks_are_kept_per_sample_range_and_width() {
    use std::sync::Arc;
    let a = Arc::new(Sample {
        rate: 44_100,
        l: vec![0.5; 1000],
        r: vec![-0.5; 1000],
    });
    let b = Arc::new(Sample {
        rate: 44_100,
        l: vec![0.25; 1000],
        r: vec![0.0; 1000],
    });
    let get = |s: &Arc<Sample>, w| {
        let mut out = None;
        super::wave::cached_peaks(s, (0, 1000), w, mpc_core::sample_edit::Channel::Left, |p| {
            out = Some(p.clone())
        });
        out.unwrap()
    };
    assert_eq!(get(&a, 10).max, vec![0.5; 10]);
    assert_eq!(get(&a, 10).max, vec![0.5; 10]);
    assert_eq!(
        get(&b, 10).max,
        vec![0.25; 10],
        "a new sample is not served the old peaks"
    );
    assert_eq!(get(&a, 5).max.len(), 5);
}
