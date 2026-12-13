//! The cpal side of the device and loopback benches: finding devices by id, choosing a
//! config, and building typed streams around a callback body. Nothing here runs unless a
//! bench that opens a device is asked for.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{
    BufferSize, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, StreamConfig,
    SupportedBufferSize,
};

use crate::input::{device_id, device_name};

/// An output device as listed: `id` picks it again.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputDevice {
    pub id: String,
    pub label: String,
    pub default: bool,
    pub rate: Option<u32>,
    pub channels: Option<u16>,
    /// Buffer sizes the device says it accepts, in frames.
    pub buffer_range: Option<(u32, u32)>,
}

/// Lists the output devices of the default host. On ALSA, reading each device's default
/// config opens its PCM briefly; nothing is played and no stream is built.
pub fn list_outputs() -> Result<Vec<OutputDevice>, String> {
    let host = cpal::default_host();
    let default = host.default_output_device().map(|d| device_id(&d));
    let devices = host.output_devices().map_err(|e| e.to_string())?;
    Ok(devices
        .map(|d| {
            let id = device_id(&d);
            let cfg = d.default_output_config().ok();
            OutputDevice {
                default: default.as_deref() == Some(id.as_str()),
                label: device_name(&d),
                rate: cfg.as_ref().map(|c| c.sample_rate()),
                channels: cfg.as_ref().map(|c| c.channels()),
                buffer_range: cfg.and_then(|c| match c.buffer_size() {
                    SupportedBufferSize::Range { min, max } => Some((*min, *max)),
                    SupportedBufferSize::Unknown => None,
                }),
                id,
            }
        })
        .collect())
}

/// The output named by `id` (an id from the listing, else a label), or the default.
pub(crate) fn output_device(id: Option<&str>) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    let Some(want) = id else {
        return host
            .default_output_device()
            .ok_or_else(|| "no default output device".to_string());
    };
    let devices: Vec<cpal::Device> = host.output_devices().map_err(|e| e.to_string())?.collect();
    devices
        .iter()
        .find(|d| device_id(d) == want)
        .or_else(|| devices.iter().find(|d| device_name(d) == want))
        .cloned()
        .ok_or_else(|| format!("no output device \"{want}\" (bench device --list)"))
}

/// A config at `rate` (the device default when None) with the default config's channels
/// where possible, and a fixed buffer of `block` frames.
pub(crate) fn config(
    device: &cpal::Device,
    rate: Option<u32>,
    block: Option<u32>,
    input: bool,
) -> Result<(StreamConfig, SampleFormat), String> {
    let base = if input {
        device.default_input_config()
    } else {
        device.default_output_config()
    }
    .map_err(|e| e.to_string())?;
    let chosen = match rate {
        None => base,
        Some(r) if r == base.sample_rate() => base,
        Some(r) => {
            let ranges: Vec<_> = if input {
                device
                    .supported_input_configs()
                    .map_err(|e| e.to_string())?
                    .collect()
            } else {
                device
                    .supported_output_configs()
                    .map_err(|e| e.to_string())?
                    .collect()
            };
            let pick = |same: bool| {
                ranges.iter().find(|c| {
                    (!same
                        || (c.channels() == base.channels()
                            && c.sample_format() == base.sample_format()))
                        && (c.min_sample_rate()..=c.max_sample_rate()).contains(&r)
                })
            };
            pick(true)
                .or_else(|| pick(false))
                .ok_or_else(|| format!("the device does not offer {r} Hz"))?
                .with_sample_rate(r)
        }
    };
    let format = chosen.sample_format();
    let buffer_size = match block {
        None => BufferSize::Default,
        Some(b) => {
            if let SupportedBufferSize::Range { min, max } = chosen.buffer_size()
                && !(*min..=*max).contains(&b)
            {
                return Err(format!(
                    "a {b}-frame buffer is outside the device's range {min} to {max}"
                ));
            }
            BufferSize::Fixed(b)
        }
    };
    Ok((
        StreamConfig {
            buffer_size,
            ..chosen.config()
        },
        format,
    ))
}

/// Stream error counts by kind, from the error callback.
#[derive(Debug, Default)]
pub struct StreamErrors {
    xruns: AtomicU64,
    other: AtomicU64,
    lost: AtomicU64,
}

impl StreamErrors {
    pub fn note(&self, kind: ErrorKind) {
        let n = match kind {
            ErrorKind::Xrun => &self.xruns,
            ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => &self.lost,
            _ => &self.other,
        };
        n.fetch_add(1, Ordering::Relaxed);
    }
    pub fn xruns(&self) -> u64 {
        self.xruns.load(Ordering::Relaxed)
    }
    pub fn other(&self) -> u64 {
        self.other.load(Ordering::Relaxed)
    }
    pub fn lost(&self) -> u64 {
        self.lost.load(Ordering::Relaxed)
    }
}

/// Nanoseconds since the bench started; the same clock for every stream.
#[derive(Debug, Clone, Copy)]
pub struct Clock(Instant);

impl Clock {
    pub fn new() -> Clock {
        Clock(Instant::now())
    }
    pub fn ns(&self) -> u64 {
        self.0.elapsed().as_nanos() as u64
    }
}

impl Default for Clock {
    fn default() -> Self {
        Clock::new()
    }
}

/// An output callback body, generic over the device's sample type.
pub(crate) trait OutBody: Send + 'static {
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T]);
}

/// An input callback body.
pub(crate) trait InBody: Send + 'static {
    fn take<T: SizedSample>(&mut self, data: &[T])
    where
        f32: FromSample<T>;
}

macro_rules! by_format {
    ($format:expr, $build:ident, $($arg:expr),*) => {
        match $format {
            SampleFormat::F32 => $build::<f32, _>($($arg),*),
            SampleFormat::I16 => $build::<i16, _>($($arg),*),
            SampleFormat::I32 => $build::<i32, _>($($arg),*),
            SampleFormat::U16 => $build::<u16, _>($($arg),*),
            SampleFormat::F64 => $build::<f64, _>($($arg),*),
            other => Err(format!("unsupported sample format {other}")),
        }
    };
}

fn out_typed<T, B>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut body: B,
    errors: Arc<StreamErrors>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32> + 'static,
    B: OutBody,
{
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| body.fill(data),
            move |e: cpal::Error| errors.note(e.kind()),
            None,
        )
        .map_err(|e| e.to_string())
}

fn in_typed<T, B>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut body: B,
    errors: Arc<StreamErrors>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + 'static,
    f32: FromSample<T>,
    B: InBody,
{
    device
        .build_input_stream(
            *config,
            move |data: &[T], _: &cpal::InputCallbackInfo| body.take(data),
            move |e: cpal::Error| errors.note(e.kind()),
            None,
        )
        .map_err(|e| e.to_string())
}

pub(crate) fn build_output<B: OutBody>(
    device: &cpal::Device,
    config: &StreamConfig,
    format: SampleFormat,
    body: B,
    errors: Arc<StreamErrors>,
) -> Result<cpal::Stream, String> {
    by_format!(format, out_typed, device, config, body, errors)
}

pub(crate) fn build_input<B: InBody>(
    device: &cpal::Device,
    config: &StreamConfig,
    format: SampleFormat,
    body: B,
    errors: Arc<StreamErrors>,
) -> Result<cpal::Stream, String> {
    by_format!(format, in_typed, device, config, body, errors)
}

/// Device silence for any sample type (u16 silence is not zero).
pub(crate) fn silence<T: Sample>(data: &mut [T]) {
    data.fill(T::EQUILIBRIUM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_counted_by_kind() {
        let e = StreamErrors::default();
        e.note(ErrorKind::Xrun);
        e.note(ErrorKind::Xrun);
        e.note(ErrorKind::BackendError);
        e.note(ErrorKind::DeviceNotAvailable);
        assert_eq!((e.xruns(), e.other(), e.lost()), (2, 1, 1));
        let mut u = [1u16; 4];
        silence(&mut u);
        assert_eq!(u, [32_768; 4]);
    }
}
