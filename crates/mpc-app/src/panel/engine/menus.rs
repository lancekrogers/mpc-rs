//! Small pages: the Fader menu (SHIFT+PAD 9: the encoder picks a target, B3 turns the fader
//! on or off), MIDI Config (SHIFT+PAD 8) and SAMPLE SELECT (the project's samples onto the
//! selected pad).

use std::path::PathBuf;
use std::sync::Arc;

use mpc_core::sample_edit::{PadPatch, assign_sample};
use mpc_core::wav::read_wav;

use super::EngineModel;
use super::params::P;
use super::screen::{Button, Screen};

use crate::panel::model::DialLook;

pub const FADER_TARGETS: [P; 7] = [
    P::Volume,
    P::Pan,
    P::Semi,
    P::AmpAttack,
    P::AmpDecay,
    P::Cutoff,
    P::KitVolume,
];

#[derive(Debug)]
pub struct MenuUi {
    pub knob_sel: usize,
    pub repeat_window: usize,
    pub fader_target: usize,
    pub fader_on: bool,
    /// SAMPLE SELECT's highlight.
    pub at: usize,
}

impl Default for MenuUi {
    fn default() -> Self {
        Self {
            knob_sel: 0,
            repeat_window: 1,
            fader_target: 0,
            fader_on: true,
            at: 0,
        }
    }
}

fn target(m: &EngineModel) -> P {
    FADER_TARGETS[m.ui.menus.fader_target.min(FADER_TARGETS.len() - 1)]
}

fn fader_off(m: &mut EngineModel) -> bool {
    if !m.ui.menus.fader_on {
        m.say("the fader is off: SHIFT+PAD 9, B3 turns it on");
        return true;
    }
    false
}

/// The fader moved by detents: the target of the selected pad.
pub fn fader_step(m: &mut EngineModel, steps: i32) {
    if fader_off(m) {
        return;
    }
    let p = target(m);
    for _ in 0..steps.unsigned_abs() {
        p.step(m, steps.signum());
    }
    let k = p.knob(m);
    m.say(format!("FADER {} {}", k.label, k.display));
}

/// The fader dragged to `v` (0..1).
pub fn fader_set(m: &mut EngineModel, v: f64) {
    if fader_off(m) {
        return;
    }
    let p = target(m);
    if !p.set(m, v) {
        let now = p.knob(m).meter as f64;
        let steps = ((v - now) * 20.0).round() as i32;
        for _ in 0..steps.unsigned_abs() {
            p.step(m, steps.signum());
        }
    }
}

pub fn fader_look(m: &EngineModel) -> DialLook {
    let k = target(m).knob(m);
    DialLook {
        label: k.label,
        display: if m.ui.menus.fader_on {
            k.display
        } else {
            "OFF".into()
        },
        value: super::takeover::fader_position(m, k.meter),
        active: m.ui.menus.fader_on,
        led: m.ui.menus.fader_on.then(|| super::takeover::fader_light(m)),
    }
}

pub struct FaderScreen;
pub static FADER: FaderScreen = FaderScreen;

impl Screen for FaderScreen {
    fn list(&self) -> bool {
        true
    }

    fn title(&self, m: &EngineModel) -> String {
        format!("FADER  {}", if m.ui.menus.fader_on { "ON" } else { "OFF" })
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        (b == 2).then(|| {
            Button::new(
                if m.ui.menus.fader_on { "ON" } else { "OFF" },
                m.ui.menus.fader_on,
            )
        })
    }

    fn press(&self, m: &mut EngineModel, _b: usize, _shift: bool) {
        m.ui.menus.fader_on = !m.ui.menus.fader_on;
        let on = m.ui.menus.fader_on;
        m.say(if on { "fader on" } else { "fader off" });
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("target")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let n = FADER_TARGETS.len() as i32;
        m.ui.menus.fader_target = (m.ui.menus.fader_target as i32 + dir).clamp(0, n - 1) as usize;
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        let label = target(m).label(m.pad(m.sel));
        m.close_menu();
        m.say(format!("the fader moves {label}"));
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        self.turn_encoder(m, super::screen::list_step(dir), false);
        true
    }
}

/// A sample SAMPLE SELECT can put on a pad: one the kit holds, or a file in `samples/`.
#[derive(Debug, Clone)]
enum Entry {
    Loaded(usize),
    File(PathBuf),
}

/// SAMPLE SELECT's rows as shown, and the one on the selected pad.
pub(super) fn browser_rows(m: &EngineModel) -> (Vec<String>, Option<usize>) {
    let current = m.kit.pads[m.sel].sample;
    let list = entries(m);
    let on = list
        .iter()
        .position(|e| matches!(e, Entry::Loaded(s) if Some(*s) == current));
    (list.iter().map(|e| entry_name(m, e)).collect(), on)
}

fn entries(m: &EngineModel) -> Vec<Entry> {
    let mut out: Vec<Entry> = (0..m.kit.samples.len()).map(Entry::Loaded).collect();
    let Some(dir) = &m.session.dir else {
        return out;
    };
    let known: Vec<&str> = m.session.project.library.iter().map(|e| e.path()).collect();
    if let Ok(read) = std::fs::read_dir(dir.join("samples")) {
        let mut files: Vec<PathBuf> = read
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| mpc_core::import::is_audio_file(p))
            .filter(|p| {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                !known.contains(&format!("./samples/{name}").as_str())
            })
            .collect();
        files.sort();
        out.extend(files.into_iter().map(Entry::File));
    }
    out
}

fn entry_name(m: &EngineModel, e: &Entry) -> String {
    match e {
        Entry::Loaded(i) => m.kit.sample_names[*i].clone(),
        Entry::File(p) => format!(
            "samples/{}",
            p.file_name().unwrap_or_default().to_string_lossy()
        ),
    }
}

fn load(m: &mut EngineModel, e: &Entry) {
    let pad = m.sel;
    m.undo_point();
    match e {
        Entry::Loaded(i) => {
            let id = m.kit.sample_names[*i].clone();
            m.session.project.pads[pad].sample = Some(id.clone());
            m.kit.pads[pad].sample = Some(*i);
            m.session.dirty = true;
            m.flush();
            m.say(format!("{id} on pad {}", m.pad_label(pad)));
        }
        Entry::File(path) if !is_wav(path) => import(m, pad, path),
        Entry::File(path) => {
            let sample = match std::fs::File::open(path)
                .map_err(|e| e.to_string())
                .and_then(|f| read_wav(std::io::BufReader::new(f)).map_err(|e| e.to_string()))
            {
                Ok(s) => s,
                Err(err) => {
                    m.say(format!("not loaded: {err}"));
                    return;
                }
            };
            let file = path.file_name().unwrap_or_default().to_string_lossy();
            let patch = PadPatch {
                defaults: true,
                ..PadPatch::default()
            };
            let id = assign_sample(
                &mut m.session.project,
                pad,
                &format!("./samples/{file}"),
                &patch,
            );
            m.kit.samples.push(Arc::new(sample));
            m.kit.sample_names.push(id.clone());
            let mut params = m.session.project.pads[pad].params.clone();
            params.sample = Some(m.kit.samples.len() - 1);
            m.kit.pads[pad] = params;
            m.session.dirty = true;
            m.flush();
            m.say(format!("{id} loaded on pad {}", m.pad_label(pad)));
        }
    }
}

fn is_wav(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("wav"))
}

/// AIFF, FLAC, Ogg Vorbis or MP3: decoded, stored beside it as a WAV, put on the pad.
fn import(m: &mut EngineModel, pad: usize, path: &std::path::Path) {
    let Some(dir) = m.session.writable_dir() else {
        m.say(super::sample::no_folder(m, "import"));
        return;
    };
    let opts = mpc_core::import::ImportOptions::default();
    match mpc_core::import::import_file(&dir, &mut m.session.project, pad, path, &opts) {
        Ok(done) => {
            let idx = mpc_core::take::place_on_kit(&mut m.kit, pad, done.sample, &done.id);
            let mut params = m.session.project.pads[pad].params.clone();
            params.sample = Some(idx);
            m.kit.pads[pad] = params;
            m.session.dirty = true;
            m.flush();
            m.say(format!(
                "{} imported on pad {} as {}",
                done.source.format.name(),
                m.pad_label(pad),
                done.library_path
            ));
        }
        Err(e) => m.say(format!("not imported: {e}")),
    }
}

pub struct BrowserScreen;
pub static BROWSER: BrowserScreen = BrowserScreen;

impl Screen for BrowserScreen {
    fn list(&self) -> bool {
        true
    }

    fn title(&self, m: &EngineModel) -> String {
        format!("SAMPLE SELECT  pad {}", m.pad_label(m.sel))
    }

    fn button(&self, _m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        (b == 0).then(|| Button::new("BACK", false))
    }

    fn press(&self, m: &mut EngineModel, _b: usize, _shift: bool) {
        m.close_menu();
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("sample")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let n = entries(m).len().max(1) as i32;
        m.ui.menus.at = (m.ui.menus.at as i32 + dir).clamp(0, n - 1) as usize;
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        let list = entries(m);
        if let Some(e) = list.get(m.ui.menus.at) {
            load(m, e);
        }
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        self.turn_encoder(m, super::screen::list_step(dir), false);
        true
    }

    fn enter(&self, m: &mut EngineModel) {
        let current = m.kit.pads[m.sel].sample;
        m.ui.menus.at = current.unwrap_or(0);
    }
}
