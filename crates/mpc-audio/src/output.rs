use std::fmt;
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, FromSample, SampleFormat, SizedSample, StreamConfig, SupportedBufferSize};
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
    stream: cpal::Stream,
    pub info: OutputInfo,
}

impl Output {
    /// Stops pulling sound from the engine, which stands still meanwhile.
    pub fn pause(&self) -> Result<(), String> {
        self.stream.pause().map_err(|e| e.to_string())
    }

    pub fn resume(&self) -> Result<(), String> {
        self.stream.play().map_err(|e| e.to_string())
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
        match build(&device, &config, format, engine, status) {
            Ok(stream) => {
                stream.play().map_err(|e| AudioError::Play(e.to_string()))?;
                info.buffer_frames = stream.buffer_size().ok();
                return Ok((controller, Output { stream, info }));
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
    engine: Engine,
    status: Arc<Status>,
) -> Result<cpal::Stream, AudioError> {
    match format {
        SampleFormat::F32 => build_typed::<f32>(device, config, engine, status),
        SampleFormat::I16 => build_typed::<i16>(device, config, engine, status),
        SampleFormat::I32 => build_typed::<i32>(device, config, engine, status),
        SampleFormat::U16 => build_typed::<u16>(device, config, engine, status),
        SampleFormat::F64 => build_typed::<f64>(device, config, engine, status),
        other => Err(AudioError::UnsupportedFormat(format!("{other}"))),
    }
}

fn build_typed<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut engine: Engine,
    status: Arc<Status>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample + FromSample<f32> + 'static,
{
    let channels = config.channels as usize;
    let rate = config.sample_rate as f64;
    let mut scratch = vec![0.0f32; MAX_BLOCK * channels.max(1)];
    let on_error = move |_err: cpal::Error| status.note_stream_error();
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
                let ts = info.timestamp();
                let ahead = ts.playback.duration_since(ts.callback).as_secs_f64();
                let frames = if ahead > 0.0 {
                    (ahead * rate).round() as u32
                } else {
                    (data.len() / channels.max(1)) as u32
                };
                engine.set_latency(frames);
                write_converted(&mut engine, &mut scratch, data, channels)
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
