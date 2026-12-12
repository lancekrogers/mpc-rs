//! SAMPLE SELECT previews the highlighted sample, as the device does (B3 turns it off and on,
//! as does Settings). The clip is made on its own thread (a file is decoded there, never
//! imported) and handed to the engine's preview voice, which no sequence records and no export
//! or resample contains. Moving the highlight, loading, leaving the page or turning preview off
//! stops it; a decode that finishes after the highlight moved on is dropped.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use mpc_audio::{Command, PreviewClip};
use mpc_core::Sample;

use super::EngineModel;
use super::screen::ScreenId;

/// The longest preview, in seconds of the start of the sample.
pub const MAX_SECONDS: f64 = 30.0;

/// Where a highlighted entry's audio comes from.
pub enum Source {
    Kit(Arc<Sample>),
    File(PathBuf),
}

type Made = (u64, Result<PreviewClip, String>);

#[derive(Debug, Default)]
pub struct PreviewUi {
    /// Set in Settings or with B3; None is on, the device's default.
    pub setting: Option<bool>,
    /// The entry previewed (or being made), by its place in `samples/`.
    key: Option<String>,
    /// Counts requests; a clip made for an older one is dropped.
    generation: u64,
    channel: Option<(Sender<Made>, Receiver<Made>)>,
    /// The engine plays a clip of ours.
    sent: bool,
}

pub fn on(m: &EngineModel) -> bool {
    m.ui.preview.setting.unwrap_or(true)
}

pub fn setting_text(m: &EngineModel) -> String {
    if on(m) { "ON" } else { "OFF" }.into()
}

/// Settings or B3: up turns it on, down off; `round` flips it.
pub fn step(m: &mut EngineModel, dir: i32, round: bool) {
    let next = if round { !on(m) } else { dir > 0 };
    m.ui.preview.setting = Some(next);
    follow(m);
    m.say(if next {
        "preview on: the highlighted sample plays"
    } else {
        "preview off"
    });
}

/// Brings the preview in step with the page: called after every action and every tick.
pub fn follow(m: &mut EngineModel) {
    collect(m);
    let want = if on(m) && m.screen == ScreenId::Browser {
        super::browser::preview_source(m)
    } else {
        None
    };
    let key = want.as_ref().map(|(k, _)| k.clone());
    if key == m.ui.preview.key {
        return;
    }
    stop(m);
    m.ui.preview.key = key;
    if let Some((_, source)) = want {
        start(m, source);
    }
}

/// The highlighted row tapped again: heard again from its start.
pub fn again(m: &mut EngineModel) {
    if m.screen == ScreenId::Browser {
        stop(m);
        m.ui.preview.key = None;
        follow(m);
    }
}

/// Silences the preview but keeps the entry, so it does not start again (after a load).
pub fn hush(m: &mut EngineModel) {
    stop(m);
    m.ui.preview.key = super::browser::preview_source(m).map(|(k, _)| k);
}

/// Silences the preview and forgets what it was for.
pub fn stop(m: &mut EngineModel) {
    m.ui.preview.generation += 1;
    m.ui.preview.key = None;
    if std::mem::take(&mut m.ui.preview.sent) {
        m.send([Command::Preview(None)]);
    }
}

fn start(m: &mut EngineModel, source: Source) {
    if m.controller().is_none() {
        return;
    }
    let generation = m.ui.preview.generation;
    let tx = m.ui.preview.channel.get_or_insert_with(channel).0.clone();
    let rate = m.rate;
    let spawned = std::thread::Builder::new()
        .name("preview".into())
        .spawn(move || {
            let _ = tx.send((generation, make(source, rate)));
        });
    if let Err(e) = spawned {
        m.say(format!("no preview: {e}"));
    }
}

fn make(source: Source, rate: u32) -> Result<PreviewClip, String> {
    let sample = match source {
        Source::Kit(s) => s,
        Source::File(path) => {
            let opts = mpc_core::import::ImportOptions {
                guide_formats_only: false,
                ..Default::default()
            };
            let (_, s) = mpc_core::import::decode_file(&path, &opts).map_err(|e| e.to_string())?;
            Arc::new(s)
        }
    };
    let max = (MAX_SECONDS * f64::from(rate)) as usize;
    Ok(PreviewClip::new(
        &sample.l,
        &sample.r,
        sample.rate,
        rate,
        max,
    ))
}

/// Clips made since the last look: the current one goes to the engine.
fn collect(m: &mut EngineModel) {
    let Some((_, rx)) = &m.ui.preview.channel else {
        return;
    };
    let made: Vec<Made> = rx.try_iter().collect();
    for (generation, clip) in made {
        if generation != m.ui.preview.generation || m.ui.preview.key.is_none() {
            continue;
        }
        match clip {
            Ok(clip) => {
                m.ui.preview.sent = true;
                m.send([Command::Preview(Some(Box::new(clip)))]);
            }
            Err(e) => m.say(format!("no preview: {e}")),
        }
    }
}

/// A clip is on its way or playing.
#[cfg(test)]
pub fn pending(m: &EngineModel) -> bool {
    m.ui.preview.key.is_some()
}
