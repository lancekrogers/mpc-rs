use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig, SupportedBufferSize,
};
use mpc_core::project::Project;
use mpc_core::{Kit, Player};

use crate::engine::{Controller, Engine, MAX_BLOCK, Status, engine_pair};
use crate::tap::OutputTap;

#[derive(Debug, Clone, Default)]
pub struct OutputOptions {
    /// Requested buffer in frames; the device default is used if it is refused.
    pub buffer_frames: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputInfo {
    pub host: String,
    pub device: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub format: String,
    /// What was asked for: a frame count or "default".
    pub requested_buffer: String,
    /// What the stream reports, if it can.
    pub buffer_frames: Option<u32>,
    /// Set when the requested buffer was refused and the default was used.
    pub fallback: Option<String>,
}

#[derive(Debug)]
pub enum AudioError {
    NoDevice,
    Config(String),
    Build(String),
    Play(String),
    UnsupportedFormat(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AudioError::NoDevice => write!(f, "no default output device"),
            AudioError::Config(e) => write!(f, "output config: {e}"),
            AudioError::Build(e) => write!(f, "open output stream: {e}"),
            AudioError::Play(e) => write!(f, "start output stream: {e}"),
            AudioError::UnsupportedFormat(e) => write!(f, "unsupported sample format {e}"),
        }
    }
}

impl std::error::Error for AudioError {}

/// A running output stream; audio stops when it is dropped.
pub struct Output {
    stream: Option<cpal::Stream>,
    pub info: OutputInfo,
    config: StreamConfig,
    format: SampleFormat,
    status: Arc<Status>,
    home: Home,
    lost: Arc<AtomicBool>,
    paused: AtomicBool,
}

/// Where the engine waits while no stream plays it.
type Home = Arc<Mutex<Option<Engine>>>;

/// The engine while a stream has it: closing the stream sends it home.
struct Loan {
    engine: Option<Engine>,
    home: Home,
}

impl Drop for Loan {
    fn drop(&mut self) {
        let mut home = self.home.lock().unwrap_or_else(PoisonError::into_inner);
        *home = self.engine.take();
    }
}

fn gone(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated
    )
}

impl Output {
    /// Stops pulling sound from the engine, which stands still meanwhile.
    pub fn pause(&self) -> Result<(), String> {
        let Some(stream) = &self.stream else {
            return Ok(());
        };
        stream.pause().map_err(|e| e.to_string())?;
        self.paused.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Goes on after `pause`. A stream that runs is left alone: Android refuses to start it.
    pub fn resume(&self) -> Result<(), String> {
        if !self.paused.swap(false, Ordering::Relaxed) {
            return Ok(());
        }
        let Some(stream) = &self.stream else {
            return Ok(());
        };
        stream.play().map_err(|e| e.to_string())
    }

    /// The system closed the stream, as Android does when headphones come or go.
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Plays the same engine, from where it stopped, through the output that is the default
    /// now. After an error `lost` still holds, and this can be tried again.
    pub fn reopen(&mut self) -> Result<(), AudioError> {
        self.lost.store(true, Ordering::Relaxed);
        self.stream = None;
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(AudioError::NoDevice)?;
        let engine = self
            .home
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .ok_or_else(|| AudioError::Build("the last stream is still closing".into()))?;
        let loan = Loan {
            engine: Some(engine),
            home: self.home.clone(),
        };
        self.lost.store(false, Ordering::Relaxed);
        let opened = build(
            &device,
            &self.config,
            self.format,
            loan,
            self.status.clone(),
            self.lost.clone(),
        )
        .and_then(|s| match s.play() {
            Ok(()) => Ok(s),
            Err(e) => Err(AudioError::Play(e.to_string())),
        });
        match opened {
            Ok(stream) => {
                self.info.buffer_frames = stream.buffer_size().ok();
                if let Ok(d) = device.description() {
                    self.info.device = d.name().to_string();
                }
                self.stream = Some(stream);
                self.paused.store(false, Ordering::Relaxed);
                Ok(())
            }
            Err(e) => {
                self.lost.store(true, Ordering::Relaxed);
                Err(e)
            }
        }
    }
}

/// Opens the default output device and plays the project's kit and sequences through it.
pub fn start_output(
    kit: Kit,
    project: &Project,
    opts: &OutputOptions,
) -> Result<(Controller, Output), AudioError> {
    start_output_tapped(kit, project, opts, &mut |_| None)
}

/// `start_output` with a tap made for the stream's rate on each attempt to open it.
pub fn start_output_tapped(
    kit: Kit,
    project: &Project,
    opts: &OutputOptions,
    tap: &mut dyn FnMut(u32) -> Option<Box<dyn OutputTap>>,
) -> Result<(Controller, Output), AudioError> {
    start_output_prepared(kit, project, opts, &mut |rate, engine| {
        if let Some(t) = tap(rate) {
            engine.set_tap(t);
        }
    })
}

/// As `start_output_tapped`, with `prepare` given each engine before its stream starts, at
/// the stream's rate: a tap, the MIDI clock out.
pub fn start_output_prepared(
    kit: Kit,
    project: &Project,
    opts: &OutputOptions,
    prepare: &mut dyn FnMut(u32, &mut Engine),
) -> Result<(Controller, Output), AudioError> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or(AudioError::NoDevice)?;
    let device_name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "unknown".into());
    let supported = device
        .default_output_config()
        .map_err(|e| AudioError::Config(e.to_string()))?;
    let format = supported.sample_format();
    let base = supported.config();
    let mut info = OutputInfo {
        host: host.id().name().to_string(),
        device: device_name,
        sample_rate: base.sample_rate,
        channels: base.channels,
        format: format!("{format}"),
        requested_buffer: "default".into(),
        buffer_frames: None,
        fallback: None,
    };

    let mut attempts = vec![BufferSize::Default];
    if let Some(frames) = opts.buffer_frames {
        info.requested_buffer = frames.to_string();
        let in_range = match supported.buffer_size() {
            SupportedBufferSize::Range { min, max } => (*min..=*max).contains(&frames),
            SupportedBufferSize::Unknown => true,
        };
        if in_range {
            attempts.insert(0, BufferSize::Fixed(frames));
        } else {
            info.fallback = Some(format!("{frames} frames outside the device range"));
        }
    }

    let mut last_err = None;
    for buffer_size in attempts {
        let config = StreamConfig {
            buffer_size,
            ..base
        };
        let mut player = Player::new(kit.clone(), project, config.sample_rate);
        player.install_fx(project);
        let (controller, mut engine) = engine_pair(player);
        prepare(config.sample_rate, &mut engine);
        let status = controller.status().clone();
        let (home, lost) = (Home::default(), Arc::new(AtomicBool::new(false)));
        let loan = Loan {
            engine: Some(engine),
            home: home.clone(),
        };
        match build(&device, &config, format, loan, status.clone(), lost.clone()) {
            Ok(stream) => {
                stream.play().map_err(|e| AudioError::Play(e.to_string()))?;
                info.buffer_frames = stream.buffer_size().ok();
                let output = Output {
                    stream: Some(stream),
                    info,
                    config,
                    format,
                    status,
                    home,
                    lost,
                    paused: AtomicBool::new(false),
                };
                return Ok((controller, output));
            }
            Err(e) => {
                if matches!(buffer_size, BufferSize::Fixed(_)) {
                    info.fallback = Some(format!("fixed buffer refused: {e}"));
                }
                last_err = Some(e);
            }
        }
    }
    Err(last_err.unwrap_or(AudioError::NoDevice))
}

fn build(
    device: &cpal::Device,
    config: &StreamConfig,
    format: SampleFormat,
    loan: Loan,
    status: Arc<Status>,
    lost: Arc<AtomicBool>,
) -> Result<cpal::Stream, AudioError> {
    match format {
        SampleFormat::F32 => build_typed::<f32>(device, config, loan, status, lost),
        SampleFormat::I16 => build_typed::<i16>(device, config, loan, status, lost),
        SampleFormat::I32 => build_typed::<i32>(device, config, loan, status, lost),
        SampleFormat::U16 => build_typed::<u16>(device, config, loan, status, lost),
        SampleFormat::F64 => build_typed::<f64>(device, config, loan, status, lost),
        other => Err(AudioError::UnsupportedFormat(format!("{other}"))),
    }
}

fn build_typed<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut loan: Loan,
    status: Arc<Status>,
    lost: Arc<AtomicBool>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample + FromSample<f32> + 'static,
{
    let channels = config.channels as usize;
    let rate = config.sample_rate as f64;
    let mut scratch = vec![0.0f32; MAX_BLOCK * channels.max(1)];
    let on_error = move |err: cpal::Error| {
        status.note_stream_error();
        if gone(err.kind()) {
            lost.store(true, Ordering::Relaxed);
        }
    };
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
                let Some(engine) = loan.engine.as_mut() else {
                    return;
                };
                let ts = info.timestamp();
                let ahead = ts.playback.duration_since(ts.callback).as_secs_f64();
                let frames = if ahead > 0.0 {
                    (ahead * rate).round() as u32
                } else {
                    (data.len() / channels.max(1)) as u32
                };
                engine.set_latency(frames);
                write_converted(engine, &mut scratch, data, channels)
            },
            on_error,
            None,
        )
        .map_err(|e| AudioError::Build(e.to_string()))
}

/// Renders through the f32 engine in scratch-sized chunks and converts to the device format.
pub fn write_converted<T: FromSample<f32>>(
    engine: &mut Engine,
    scratch: &mut [f32],
    data: &mut [T],
    channels: usize,
) {
    let channels = channels.max(1);
    let chunk = (scratch.len() / channels) * channels;
    if chunk == 0 {
        return;
    }
    for out in data.chunks_mut(chunk) {
        let tmp = &mut scratch[..out.len()];
        engine.render_into(tmp, channels);
        for (o, &s) in out.iter_mut().zip(tmp.iter()) {
            *o = T::from_sample_(s);
        }
    }
    engine.end_callback(data.len() / channels);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_stream_sends_the_engine_home_with_its_project() {
        let project = Project::default();
        let (mut controller, engine) = engine_pair(Player::new(Kit::default(), &project, 48_000));
        let home = Home::default();
        let mut loan = Loan {
            engine: Some(engine),
            home: home.clone(),
        };
        let mut scratch = vec![0.0; MAX_BLOCK * 2];
        let mut out = vec![0.0f32; 512];
        write_converted(loan.engine.as_mut().unwrap(), &mut scratch, &mut out, 2);
        assert!(home.lock().unwrap().is_none(), "the stream has it");
        drop(loan);
        let mut back = home.lock().unwrap().take().expect("the engine is home");
        write_converted(&mut back, &mut scratch, &mut out, 2);
        assert_eq!(controller.status().frames(), 512, "it went on counting");
        assert!(controller.hit(0, 100));
        write_converted(&mut back, &mut scratch, &mut out, 2);
        assert_eq!(
            controller.status().frames(),
            768,
            "and still hears the panel"
        );
    }

    #[test]
    fn only_a_device_that_went_away_asks_for_a_new_stream() {
        assert!(gone(ErrorKind::DeviceNotAvailable) && gone(ErrorKind::StreamInvalidated));
        assert!(!gone(ErrorKind::Xrun) && !gone(ErrorKind::RealtimeDenied));
    }

    /// Silent: no pad is hit. `cargo test -p mpc-audio -- --ignored reopened`
    #[test]
    #[ignore = "opens the default output"]
    fn a_reopened_output_plays_the_same_engine_on() {
        let options = OutputOptions {
            buffer_frames: Some(256),
        };
        let (controller, mut out) =
            start_output(Kit::default(), &Project::default(), &options).unwrap();
        let plays_past = |frames: u64| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while controller.status().frames() <= frames {
                assert!(std::time::Instant::now() < until, "stuck at {frames}");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        plays_past(0);
        out.reopen().unwrap();
        assert!(!out.lost());
        plays_past(controller.status().frames());
        out.pause().unwrap();
        out.resume().unwrap();
        plays_past(controller.status().frames());
    }
}
