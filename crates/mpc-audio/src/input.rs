use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, Sample, SampleFormat, SizedSample, StreamConfig};

/// Which input to use: the system default, a device name, or a position in the listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputSpec {
    Default,
    Name(String),
    Index(usize),
}

impl InputSpec {
    /// `default`, an index (`3` or `:3`), or a device name. Empty text is no choice.
    pub fn parse(text: &str) -> Option<InputSpec> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        if t == "default" {
            return Some(InputSpec::Default);
        }
        let digits = t.strip_prefix(':').unwrap_or(t);
        if !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && let Ok(i) = digits.parse()
        {
            return Some(InputSpec::Index(i));
        }
        Some(InputSpec::Name(t.to_string()))
    }

    /// A saved choice: the name wins over the index, which may belong to another device now.
    pub fn saved(name: Option<&str>, index: Option<usize>) -> Option<InputSpec> {
        match name.map(str::trim).filter(|n| !n.is_empty()) {
            Some(n) => Some(InputSpec::Name(n.to_string())),
            None => index.map(InputSpec::Index),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    NoDefault,
    NotListed(String),
    NoIndex {
        index: usize,
        listed: usize,
    },
    NoInputSelected,
    /// Live resample needs the output stream's tap.
    NoOutput,
    Busy,
    Host(String),
    Open(String, String),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaptureError::NoDefault => write!(f, "no default input device"),
            CaptureError::NotListed(n) => write!(f, "no input device named \"{n}\""),
            CaptureError::NoIndex { index, listed } => {
                write!(f, "no input {index} ({listed} listed: --input list)")
            }
            CaptureError::NoInputSelected => write!(f, "no input chosen (--input list)"),
            CaptureError::NoOutput => write!(f, "resample needs the audio output running"),
            CaptureError::Busy => write!(f, "a take is running"),
            CaptureError::Host(e) => write!(f, "input devices: {e}"),
            CaptureError::Open(n, e) => write!(f, "open input \"{n}\": {e}"),
        }
    }
}

impl std::error::Error for CaptureError {}

/// The device name `spec` picks from `devices` (listing order). Never another device: a
/// name not listed, a missing default or an index past the end is an error.
pub fn resolve(
    spec: &InputSpec,
    devices: &[String],
    default: Option<&str>,
) -> Result<String, CaptureError> {
    match spec {
        InputSpec::Name(n) => devices
            .iter()
            .find(|d| *d == n)
            .cloned()
            .ok_or_else(|| CaptureError::NotListed(n.clone())),
        InputSpec::Default => {
            let n = default.ok_or(CaptureError::NoDefault)?;
            devices
                .iter()
                .find(|d| *d == n)
                .cloned()
                .ok_or(CaptureError::NoDefault)
        }
        InputSpec::Index(i) => devices.get(*i).cloned().ok_or(CaptureError::NoIndex {
            index: *i,
            listed: devices.len(),
        }),
    }
}

/// Counters the input callback and its error callback update.
#[derive(Debug, Default)]
pub struct InputShared {
    callbacks: AtomicU64,
    frames: AtomicU64,
    dropped_frames: AtomicU64,
    xruns: AtomicU64,
    errors: AtomicU64,
    lost: AtomicBool,
}

impl InputShared {
    pub fn callbacks(&self) -> u64 {
        self.callbacks.load(Ordering::Relaxed)
    }
    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }
    /// Frames that did not fit in the ring (the drain fell behind).
    pub fn dropped_frames(&self) -> u64 {
        self.dropped_frames.load(Ordering::Relaxed)
    }
    pub fn xruns(&self) -> u64 {
        self.xruns.load(Ordering::Relaxed)
    }
    pub fn errors(&self) -> u64 {
        self.errors.load(Ordering::Relaxed)
    }
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// What the stream's error callback does with each error.
    pub fn note_error(&self, kind: ErrorKind) {
        match kind {
            ErrorKind::Xrun => {
                self.xruns.fetch_add(1, Ordering::Relaxed);
            }
            ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
                self.lost.store(true, Ordering::Relaxed)
            }
            ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied => {}
            _ => {
                self.errors.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

/// The input callback body: device frames in, stereo frames into the ring. Mono plays on
/// both sides; channels past the second are ignored. Whole frames are dropped and counted
/// when the ring is full. No allocation, locking or blocking.
pub struct InputFeed {
    tx: rtrb::Producer<f32>,
    channels: usize,
    pick: [usize; 2],
    shared: Arc<InputShared>,
}

impl InputFeed {
    pub fn new(tx: rtrb::Producer<f32>, channels: usize, shared: Arc<InputShared>) -> Self {
        let channels = channels.max(1);
        Self {
            tx,
            channels,
            pick: [0, if channels > 1 { 1 } else { 0 }],
            shared,
        }
    }

    /// Reads device channels `pick` (0-based, below `channels`) as left and right.
    pub fn with_channels(
        tx: rtrb::Producer<f32>,
        channels: usize,
        pick: [usize; 2],
        shared: Arc<InputShared>,
    ) -> Self {
        let channels = channels.max(1);
        Self {
            tx,
            channels,
            pick: pick.map(|c| c.min(channels - 1)),
            shared,
        }
    }

    pub fn shared(&self) -> &Arc<InputShared> {
        &self.shared
    }

    pub fn write<T>(&mut self, data: &[T])
    where
        T: Sample,
        f32: FromSample<T>,
    {
        let ch = self.channels;
        let [a, b] = self.pick;
        let frames = data.len() / ch;
        let n = frames.min(self.tx.slots() / 2);
        for frame in data.chunks_exact(ch).take(n) {
            let l: f32 = frame[a].to_sample();
            let r: f32 = frame[b].to_sample();
            let _ = self.tx.push(l);
            let _ = self.tx.push(r);
        }
        let s = &self.shared;
        s.callbacks.fetch_add(1, Ordering::Relaxed);
        s.frames.fetch_add(n as u64, Ordering::Relaxed);
        if n < frames {
            s.dropped_frames
                .fetch_add((frames - n) as u64, Ordering::Relaxed);
        }
    }

    /// The device went away.
    pub fn lose(&self) {
        self.shared.lost.store(true, Ordering::Relaxed);
    }
}

/// An open input: dropping `stream` closes the device.
pub struct OpenedInput {
    pub name: String,
    pub rate: u32,
    pub channels: u16,
    pub stream: Box<dyn Send>,
}

/// Where inputs come from: cpal, or a fake source in tests.
pub trait InputHost: Send {
    /// Input device names in listing order.
    fn devices(&self) -> Result<Vec<String>, CaptureError>;
    fn default_device(&self) -> Option<String>;
    /// Opens the device listed under exactly `name`, at its default rate and channels,
    /// feeding `make_feed(channels)` from its callback.
    fn open(
        &self,
        name: &str,
        make_feed: &mut dyn FnMut(usize) -> InputFeed,
    ) -> Result<OpenedInput, CaptureError>;
}

/// The default cpal host. Listing names does not open anything; `open` does.
#[derive(Debug, Default, Clone, Copy)]
pub struct CpalInputs;

fn device_name(d: &cpal::Device) -> String {
    d.description()
        .map(|x| x.name().to_string())
        .unwrap_or_else(|_| "unknown".into())
}

impl InputHost for CpalInputs {
    fn devices(&self) -> Result<Vec<String>, CaptureError> {
        let host = cpal::default_host();
        let devices = host
            .input_devices()
            .map_err(|e| CaptureError::Host(e.to_string()))?;
        Ok(devices.map(|d| device_name(&d)).collect())
    }

    fn default_device(&self) -> Option<String> {
        cpal::default_host()
            .default_input_device()
            .map(|d| device_name(&d))
    }

    fn open(
        &self,
        name: &str,
        make_feed: &mut dyn FnMut(usize) -> InputFeed,
    ) -> Result<OpenedInput, CaptureError> {
        let fail = |e: String| CaptureError::Open(name.to_string(), e);
        let host = cpal::default_host();
        let device = host
            .input_devices()
            .map_err(|e| CaptureError::Host(e.to_string()))?
            .find(|d| device_name(d) == name)
            .ok_or_else(|| CaptureError::NotListed(name.to_string()))?;
        let supported = device
            .default_input_config()
            .map_err(|e| fail(e.to_string()))?;
        let format = supported.sample_format();
        let config = supported.config();
        let feed = make_feed(config.channels as usize);
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, feed),
            SampleFormat::I16 => build::<i16>(&device, config, feed),
            SampleFormat::I32 => build::<i32>(&device, config, feed),
            SampleFormat::U16 => build::<u16>(&device, config, feed),
            SampleFormat::F64 => build::<f64>(&device, config, feed),
            other => Err(format!("unsupported sample format {other}")),
        }
        .map_err(fail)?;
        stream.play().map_err(|e| fail(e.to_string()))?;
        Ok(OpenedInput {
            name: name.to_string(),
            rate: config.sample_rate,
            channels: config.channels,
            stream: Box::new(stream),
        })
    }
}

fn build<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut feed: InputFeed,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let shared = feed.shared().clone();
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| feed.write(data),
            move |err: cpal::Error| shared.note_error(err.kind()),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_default_index_and_names() {
        assert_eq!(InputSpec::parse("default"), Some(InputSpec::Default));
        assert_eq!(InputSpec::parse("3"), Some(InputSpec::Index(3)));
        assert_eq!(InputSpec::parse(":3"), Some(InputSpec::Index(3)));
        assert_eq!(
            InputSpec::parse(" USB Mic 2 "),
            Some(InputSpec::Name("USB Mic 2".into()))
        );
        assert_eq!(InputSpec::parse(":"), Some(InputSpec::Name(":".into())));
        assert_eq!(InputSpec::parse("  "), None);
    }

    #[test]
    fn a_saved_name_wins_over_its_index_and_is_never_substituted() {
        let now = names(&["Line In", "USB Mic"]);
        let saved = InputSpec::saved(Some("Interface"), Some(1)).unwrap();
        assert_eq!(
            resolve(&saved, &now, Some("Line In")),
            Err(CaptureError::NotListed("Interface".into()))
        );
        let saved = InputSpec::saved(Some("USB Mic"), Some(0)).unwrap();
        assert_eq!(resolve(&saved, &now, None).unwrap(), "USB Mic");
        let saved = InputSpec::saved(Some(" "), Some(0)).unwrap();
        assert_eq!(resolve(&saved, &now, None).unwrap(), "Line In");
        assert_eq!(InputSpec::saved(None, None), None);
    }

    #[test]
    fn default_and_index_resolve_only_to_listed_devices() {
        let now = names(&["A", "B", "B"]);
        assert_eq!(resolve(&InputSpec::Default, &now, Some("B")).unwrap(), "B");
        assert_eq!(
            resolve(&InputSpec::Default, &now, Some("Gone")),
            Err(CaptureError::NoDefault)
        );
        assert_eq!(
            resolve(&InputSpec::Default, &now, None),
            Err(CaptureError::NoDefault)
        );
        assert_eq!(resolve(&InputSpec::Index(2), &now, None).unwrap(), "B");
        assert_eq!(
            resolve(&InputSpec::Index(3), &now, None),
            Err(CaptureError::NoIndex {
                index: 3,
                listed: 3
            })
        );
    }

    #[test]
    fn the_feed_makes_stereo_and_drops_whole_frames() {
        let (tx, mut rx) = rtrb::RingBuffer::new(8);
        let shared = Arc::new(InputShared::default());
        let mut mono = InputFeed::new(tx, 1, shared.clone());
        mono.write(&[0.5f32, -0.25, 0.125]);
        let got: Vec<f32> = std::iter::from_fn(|| rx.pop().ok()).collect();
        assert_eq!(got, vec![0.5, 0.5, -0.25, -0.25, 0.125, 0.125]);

        let (tx, mut rx) = rtrb::RingBuffer::new(5);
        let mut four = InputFeed::new(tx, 4, shared.clone());
        four.write(&[i16::MAX, 0, 9, 9, i16::MIN, 16_384, 9, 9, 1, 1, 9, 9]);
        let got: Vec<f32> = std::iter::from_fn(|| rx.pop().ok()).collect();
        assert_eq!(got.len(), 4, "two frames fit in five slots");
        assert_eq!(&got[2..], &[-1.0, 0.5]);
        assert_eq!(shared.dropped_frames(), 1);
        assert_eq!(shared.frames(), 5);

        shared.note_error(ErrorKind::Xrun);
        shared.note_error(ErrorKind::DeviceChanged);
        assert!(!shared.lost());
        shared.note_error(ErrorKind::BackendError);
        shared.note_error(ErrorKind::DeviceNotAvailable);
        assert_eq!(
            (shared.xruns(), shared.errors(), shared.lost()),
            (1, 1, true)
        );
    }
}
