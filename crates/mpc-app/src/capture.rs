//! Sampling for the app: the input chosen at launch, the capture behind a mutex with its
//! drain thread, and finished takes stored on their pad.
#![allow(dead_code, reason = "the API the sample screens call; no screen yet")]

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use mpc_audio::WrittenTake;
use mpc_audio::{
    Capture, CaptureError, CaptureStatus, InputHost, InputSpec, OutputTap, PumpThread, Source,
    spawn_pump,
};
use mpc_core::Kit;
use mpc_core::export::resample_to_pad;
use mpc_core::limits::MAX_SAMPLE_SECONDS;
use mpc_core::project::Project;
use mpc_core::record::{Finished, MeterReading, RecConfig, RecState, StopReason, Take};
use mpc_core::record_source::InputChannels;
use mpc_core::take::TAKE_RATE;
use mpc_core::take::{pad_name, place_on_kit, store_take, take_wav};
use mpc_core::take_stream::{adopt, recover};

use crate::session::Session;

/// term-mpc's `record.source` value for its own output.
const RESAMPLE_SOURCE: &str = "resample";

/// The app setting that keeps the chosen input's id; its label goes in `record.source`.
pub const INPUT_ID_KEY: &str = "inputId";
/// REC GAIN in dB, kept with the project's app settings.
pub const REC_GAIN_KEY: &str = "recGainDb";

/// `--input list`: one line per input, `[index] label  id`, the default marked.
pub fn list_inputs(host: &dyn InputHost) -> Result<String, CaptureError> {
    let devices = host.devices()?;
    let default = host.default_device();
    if devices.is_empty() {
        return Ok("no input devices\n".into());
    }
    let mut out = String::new();
    for (i, d) in devices.iter().enumerate() {
        let mark = if Some(&d.id) == default.as_ref() {
            "  (default)"
        } else {
            ""
        };
        let id = if d.id == d.label {
            String::new()
        } else {
            format!("  id {}", d.id)
        };
        out.push_str(&format!("[{i}] {}{id}{mark}\n", d.label));
    }
    Ok(out)
}

/// The input to use: `--input`, else the saved `inputId` (falling back to its label), else the
/// project's `record.source`, else term-mpc's saved `inputName`. A saved `inputIndex` is not used: it counts term-mpc's own device listing.
pub fn chosen_input(flag: Option<&str>, project: &Project) -> (Option<InputSpec>, Source) {
    if let Some(spec) = flag.and_then(InputSpec::parse) {
        return (Some(spec), Source::Input);
    }
    let source = project
        .rest
        .get("record")
        .and_then(|r| r.get("source"))
        .and_then(|s| s.as_str())
        .unwrap_or_default();
    if source == RESAMPLE_SOURCE {
        return (None, Source::Resample);
    }
    let app = |k: &str| {
        project
            .app
            .as_ref()
            .and_then(|a| a.get(k))
            .and_then(|v| v.as_str())
    };
    let saved = Some(source).filter(|s| !s.is_empty()).or(app("inputName"));
    (InputSpec::saved_id(app(INPUT_ID_KEY), saved), Source::Input)
}

/// Sampling as the UI drives it. The drain thread starts with the first arm, start or
/// monitor, so an app that never samples runs no extra thread.
pub struct Sampling {
    capture: Arc<Mutex<Capture>>,
    pump: Option<PumpThread>,
}

impl Sampling {
    pub fn new(host: Box<dyn InputHost>, config: RecConfig) -> Self {
        Self {
            capture: Arc::new(Mutex::new(Capture::new(host, config))),
            pump: None,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Capture> {
        self.capture.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn running(&mut self) -> MutexGuard<'_, Capture> {
        if self.pump.is_none() {
            self.pump = Some(spawn_pump(self.capture.clone()));
        }
        self.lock()
    }

    /// For `start_output_tapped`: a fresh tap for the output stream's rate.
    pub fn tap_maker(&self) -> impl FnMut(u32) -> Option<Box<dyn OutputTap>> + use<> {
        let capture = self.capture.clone();
        move |rate| {
            let mut c = capture.lock().unwrap_or_else(|e| e.into_inner());
            Some(c.output_tap(rate))
        }
    }

    pub fn select(&mut self, spec: &InputSpec) -> Result<String, CaptureError> {
        self.lock().select(spec)
    }

    pub fn set_source(&mut self, source: Source) -> Result<(), CaptureError> {
        self.lock().set_source(source)
    }

    pub fn config(&self) -> RecConfig {
        self.lock().config()
    }

    pub fn set_config(&mut self, config: RecConfig) -> bool {
        self.lock().set_config(config)
    }

    pub fn set_target_pad(&mut self, pad: usize) {
        self.lock().set_target_pad(pad);
    }

    pub fn arm(&mut self) -> Result<(), CaptureError> {
        self.running().arm()
    }

    pub fn start(&mut self) -> Result<(), CaptureError> {
        self.running().start()
    }

    pub fn stop(&mut self) -> bool {
        self.lock().stop()
    }

    pub fn cancel(&mut self) {
        self.lock().cancel();
    }

    pub fn set_monitor(&mut self, on: bool) -> Result<(), CaptureError> {
        if on {
            self.running().set_monitor(true)
        } else {
            self.lock().set_monitor(false)
        }
    }

    pub fn state(&self) -> RecState {
        self.lock().state()
    }

    pub fn set_gain_db(&self, db: f64) {
        self.lock().set_gain_db(db);
    }

    /// The take so far in at most `points` peaks, and how many frames each covers.
    pub fn take_envelope(&self, points: usize) -> (Vec<f32>, usize) {
        let c = self.lock();
        let env = c.envelope();
        let per = env.len().div_ceil(points.max(1)).max(1);
        let peaks = env
            .chunks(per)
            .map(|c| c.iter().fold(0f32, |a, &b| a.max(b)))
            .collect();
        (peaks, per * mpc_core::record::ENVELOPE_STEP)
    }

    pub fn meter(&mut self) -> MeterReading {
        self.lock().meter()
    }

    pub fn status(&self) -> CaptureStatus {
        self.lock().status()
    }

    pub fn probe_line(&self) -> String {
        self.lock().probe_line()
    }

    /// Takes up to the length limit: written into `samples` as they record, or, with None (no
    /// project folder to write), kept in memory until memory runs out.
    pub fn set_take_dir(&mut self, samples: Option<&Path>) -> Result<(), CaptureError> {
        let mut c = self.lock();
        c.set_take_dir(samples, "rec")?;
        let mut config = c.config();
        config.max_seconds = MAX_SAMPLE_SECONDS;
        c.set_config(config);
        Ok(())
    }

    /// Recall's ring: on only while a sampling screen is open.
    pub fn set_listening(&mut self, on: bool) -> Result<(), CaptureError> {
        if on {
            self.running().set_listening(true)
        } else {
            self.lock().set_listening(false)
        }
    }

    pub fn listening(&self) -> bool {
        self.lock().listening()
    }

    /// The last 25 s of the source, if anything was heard.
    pub fn recall(&mut self) -> Option<Take> {
        self.lock().recall()
    }

    pub fn set_channels(&mut self, channels: InputChannels) -> Result<(), CaptureError> {
        self.lock().set_channels(channels)
    }

    pub fn devices(&self) -> Result<Vec<mpc_audio::InputDevice>, CaptureError> {
        self.lock().devices()
    }

    pub fn selected_device(&self) -> Option<mpc_audio::InputDevice> {
        self.lock().selected_device().cloned()
    }

    pub fn selected(&self) -> Option<String> {
        self.lock().selected().map(str::to_string)
    }

    pub fn channels(&self) -> InputChannels {
        self.lock().channels()
    }

    pub fn source(&self) -> Source {
        self.lock().source()
    }

    /// Stores every finished take on its pad; returns one message per result.
    pub fn collect(&mut self, session: &mut Session, kit: &mut Kit) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            let next = self.lock().take_written();
            let Some(w) = next else { break };
            out.push(adopt_written(session, kit, &w));
        }
        loop {
            let next = self.lock().take_finished();
            let Some((pad, f)) = next else { break };
            let name = pad_name(pad);
            out.push(match f {
                Finished::Take(t) => store(session, kit, pad, &t, "rec").unwrap_or_else(|e| e),
                Finished::Nothing {
                    reason: StopReason::DeviceLost,
                    ..
                } => format!("nothing recorded on pad {name}: the input was lost"),
                Finished::Nothing { armed: true, .. } => {
                    format!("nothing recorded on pad {name}: the input never crossed the threshold")
                }
                Finished::Nothing { .. } => {
                    format!("nothing recorded on pad {name}: no audio arrived before the stop")
                }
            });
        }
        out
    }
}

/// Puts `take` on `pad`: a WAV in the project's `samples/` and a library entry when the
/// session has a folder it may write; otherwise on the pad only, for this run.
pub fn store(
    session: &mut Session,
    kit: &mut Kit,
    pad: usize,
    take: &Take,
    prefix: &str,
) -> Result<String, String> {
    let name = pad_name(pad);
    let note = describe(take);
    let writable = session.writable_dir();
    match writable {
        Some(dir) => {
            let stored = store_take(&dir, &mut session.project, pad, take, prefix)
                .map_err(|e| format!("take not stored: {e}"))?;
            place_on_kit(kit, pad, stored.sample, &stored.id);
            session.dirty = true;
            Ok(format!(
                "recorded -> pad {name} · {note} · {} (saved with the project on SAVE)",
                stored.library_path
            ))
        }
        None => {
            let (_, sample) = take_wav(take);
            place_on_kit(kit, pad, sample, &format!("{prefix}-{name}"));
            Ok(format!(
                "recorded -> pad {name} · {note} · not written (no project folder it may write)"
            ))
        }
    }
}

/// A take written to disk while it recorded, put on its pad.
fn adopt_written(session: &mut Session, kit: &mut Kit, w: &WrittenTake) -> String {
    let name = pad_name(w.pad);
    let path = match &w.result {
        Ok(p) => p,
        Err(e) => return format!("take on pad {name} not written: {e}"),
    };
    match adopt(&mut session.project, w.pad, path) {
        Ok(stored) => {
            let seconds = w.frames as f64 / TAKE_RATE as f64;
            place_on_kit(kit, w.pad, stored.sample, &stored.id);
            session.dirty = true;
            format!(
                "recorded -> pad {name} · {seconds:.2}s · {}",
                stored.library_path
            )
        }
        Err(e) => format!("take on pad {name} not read back: {e}"),
    }
}

/// Takes a crash left half written in `samples/`, made into WAVs; one line per file.
pub fn recover_takes(samples: &Path) -> Vec<String> {
    match recover(samples) {
        Ok(found) => found
            .iter()
            .map(|r| {
                let file = r.path.file_name().unwrap_or_default().to_string_lossy();
                format!(
                    "recovered an unfinished take: samples/{file} ({:.1}s)",
                    r.frames as f64 / TAKE_RATE as f64
                )
            })
            .collect(),
        Err(e) => vec![format!("unfinished takes not recovered: {e}")],
    }
}

/// Resample: renders sequence `index` of the open project onto `pad`, written to the project's
/// `samples/`. The app hands the new sample to the running engine on its next frame.
pub fn resample(
    session: &mut Session,
    kit: &mut Kit,
    index: usize,
    pad: usize,
) -> Result<String, String> {
    let dir = session
        .writable_dir()
        .ok_or("RESAMPLE needs a project folder it may write")?;
    session.fx.store_in(&mut session.project);
    let r = resample_to_pad(kit.clone(), &mut session.project, &dir, index, pad)
        .map_err(|e| format!("RESAMPLE failed: {e}"))?;
    let seconds = r.sample.frames() as f64 / r.sample.rate as f64;
    place_on_kit(kit, pad, r.sample, &r.id);
    session.dirty = true;
    Ok(format!(
        "RESAMPLE: SEQ {} -> pad {} · {seconds:.2}s · {}",
        index + 1,
        pad_name(pad),
        r.library_path
    ))
}

/// Resample one pad: a hit of `src` with its effects and tail onto `dest` (see
/// `mpc_core::bounce`). `fx` are the engine's live effect commands the project does not keep,
/// such as latched Pad FX. Returns the take's length in seconds.
pub fn resample_pad(
    session: &mut Session,
    kit: &mut Kit,
    src: usize,
    dest: usize,
    fx: &[mpc_core::fx::FxCommand],
) -> Result<f64, String> {
    let dir = session
        .writable_dir()
        .ok_or("RESAMPLE needs a project folder it may write")?;
    session.fx.store_in(&mut session.project);
    let r = mpc_core::bounce::bounce_to_pad(kit.clone(), &mut session.project, &dir, src, dest, fx)
        .map_err(|e| format!("RESAMPLE failed: {e}"))?;
    let seconds = r.sample.frames() as f64 / r.sample.rate as f64;
    place_on_kit(kit, dest, r.sample, &r.id);
    kit.pads[dest] = mpc_core::PadParams {
        sample: kit.pads[dest].sample,
        ..Default::default()
    };
    session.dirty = true;
    Ok(seconds)
}

fn describe(take: &Take) -> String {
    let mut s = format!("{:.2}s", take.seconds());
    if take.dropped_frames > 0 {
        s.push_str(&format!(" · {} frames lost", take.dropped_frames));
    }
    if take.xruns > 0 {
        s.push_str(&format!(" · {} device glitches", take.xruns));
    }
    match take.reason {
        StopReason::DeviceLost => s.push_str(" · input lost"),
        StopReason::Memory => s.push_str(" · memory ran out, the take ends there"),
        StopReason::Manual | StopReason::Length => {}
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpc_audio::fake::FakeInputs;
    use mpc_core::project;
    use mpc_core::record::THRESHOLD_MIN_DB;
    use std::path::{Path, PathBuf};

    fn scratch(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-scratch")
            .join(format!("app-capture-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn tone_take(frames: usize) -> Take {
        let l: Vec<f32> = (0..frames)
            .map(|n| (0.5 * (std::f64::consts::TAU * 1000.0 * n as f64 / 48_000.0).sin()) as f32)
            .collect();
        Take {
            rate: 48_000,
            r: l.clone(),
            l,
            reason: StopReason::Manual,
            pre_roll: 0,
            dropped_frames: 0,
            xruns: 0,
            peak: 0.5,
        }
    }

    #[test]
    fn lists_inputs_with_the_default_marked() {
        let (host, _) = FakeInputs::new(&["Line In", "USB Mic"], Some("USB Mic"), 48_000, 2);
        assert_eq!(
            list_inputs(&host).unwrap(),
            "[0] Line In\n[1] USB Mic  (default)\n"
        );
        let (none, _) = FakeInputs::new(&[], None, 48_000, 2);
        assert_eq!(list_inputs(&none).unwrap(), "no input devices\n");
    }

    #[test]
    fn the_flag_wins_then_record_source_then_the_saved_name() {
        let mut p = Project::new("t");
        assert_eq!(chosen_input(None, &p), (None, Source::Input));
        let mut app = project::Map::new();
        app.insert("inputName".into(), "USB Mic".into());
        app.insert("inputIndex".into(), 3.into());
        p.app = Some(app);
        assert_eq!(
            chosen_input(None, &p),
            (Some(InputSpec::Name("USB Mic".into())), Source::Input)
        );
        p.rest.insert(
            "record".into(),
            serde_json::json!({ "source": "Interface" }),
        );
        assert_eq!(
            chosen_input(None, &p).0,
            Some(InputSpec::Name("Interface".into()))
        );
        assert_eq!(
            chosen_input(Some(":2"), &p),
            (Some(InputSpec::Index(2)), Source::Input)
        );
        p.rest
            .insert("record".into(), serde_json::json!({ "source": "resample" }));
        assert_eq!(chosen_input(None, &p), (None, Source::Resample));
    }

    #[test]
    fn a_take_is_stored_in_a_project_folder_and_kept_in_memory_without_one() {
        let dir = scratch("store");
        let (mut s, mut kit) = Session::open(&dir).unwrap();
        let msg = store(&mut s, &mut kit, 16, &tone_take(4_800), "rec").unwrap();
        assert!(
            msg.contains("pad B1") && msg.contains("./samples/rec-B1.wav"),
            "{msg}"
        );
        assert!(dir.join("samples/rec-B1.wav").is_file());
        assert_eq!(s.project.pads[16].sample.as_deref(), Some("rec-B1"));
        let idx = kit.pads[16].sample.unwrap();
        assert_eq!(kit.samples[idx].frames(), 4_410);
        s.save().unwrap();
        let (again, kit2) = Session::open(&dir).unwrap();
        assert!(kit2.missing.is_empty(), "{:?}", kit2.missing);
        assert_eq!(again.project.pads[16].sample.as_deref(), Some("rec-B1"));

        std::fs::write(dir.join(project::LOCK_FILE), r#"{"pid":7,"host":"h"}"#).unwrap();
        let (mut locked, mut kit) = Session::open(&dir).unwrap();
        let msg = store(&mut locked, &mut kit, 0, &tone_take(480), "rec").unwrap();
        assert!(msg.contains("not written"), "{msg}");
        assert!(!dir.join("samples/rec-A1.wav").exists());
        assert!(kit.pads[0].sample.is_some());
        std::fs::remove_dir_all(&dir).unwrap();

        let (mut b, mut kit) = Session::bundled().unwrap();
        assert!(
            store(&mut b, &mut kit, 1, &tone_take(480), "rec")
                .unwrap()
                .contains("not written")
        );
    }

    #[test]
    fn the_ui_api_records_a_fake_input_onto_a_pad() {
        let (host, ctl) = FakeInputs::new(&["USB Mic"], None, 48_000, 1);
        let mut sampling = Sampling::new(
            Box::new(host),
            RecConfig {
                threshold_db: THRESHOLD_MIN_DB,
                ..RecConfig::default()
            },
        );
        sampling.select(&InputSpec::Index(0)).unwrap();
        assert_eq!(sampling.state(), RecState::Idle);
        sampling.set_target_pad(2);
        sampling.start().unwrap();
        let x = tone_take(4_800).l;
        for block in x.chunks(480) {
            assert!(ctl.feed(block));
        }
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while sampling.status().recorded_frames < 4_800 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(sampling.meter().peak > 0.49);
        assert!(sampling.stop());
        let (mut s, mut kit) = Session::bundled().unwrap();
        let msgs = sampling.collect(&mut s, &mut kit);
        assert_eq!(msgs.len(), 1, "{msgs:?}");
        assert!(
            msgs[0].contains("pad A3") && msgs[0].contains("0.10s"),
            "{msgs:?}"
        );
        assert_eq!(kit.samples[kit.pads[2].sample.unwrap()].frames(), 4_410);
        assert!(
            sampling
                .probe_line()
                .starts_with("INPUT   USB Mic 48000 Hz 1ch")
        );
    }
}
