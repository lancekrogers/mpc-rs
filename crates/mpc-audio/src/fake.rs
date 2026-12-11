//! An input host with no device, for tests: the test plays the device callback.

use std::sync::{Arc, Mutex, MutexGuard};

use cpal::{ErrorKind, FromSample, Sample};

use crate::input::{CaptureError, InputDevice, InputFeed, InputHost, OpenedInput};

#[derive(Default)]
struct State {
    devices: Vec<InputDevice>,
    default: Option<String>,
    rate: u32,
    channels: u16,
    feed: Option<InputFeed>,
    opened: Vec<String>,
    generation: u64,
    /// Ids that open but never call back.
    silent: Vec<String>,
}

/// Lists the given names; `open` succeeds for a listed name and hands the feed to the
/// `FakeControl`.
pub struct FakeInputs(Arc<Mutex<State>>);

/// The test's side: feeds synthetic frames as the callback would, or loses the device.
#[derive(Clone)]
pub struct FakeControl(Arc<Mutex<State>>);

struct FakeStream {
    state: Arc<Mutex<State>>,
    generation: u64,
}

impl Drop for FakeStream {
    fn drop(&mut self) {
        let mut s = lock(&self.state);
        if s.generation == self.generation {
            s.feed = None;
        }
    }
}

fn lock(m: &Mutex<State>) -> MutexGuard<'_, State> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl FakeInputs {
    pub fn new(
        devices: &[&str],
        default: Option<&str>,
        rate: u32,
        channels: u16,
    ) -> (FakeInputs, FakeControl) {
        let state = Arc::new(Mutex::new(State {
            devices: devices.iter().map(|d| InputDevice::named(d)).collect(),
            default: default.map(str::to_string),
            rate,
            channels,
            ..State::default()
        }));
        (FakeInputs(state.clone()), FakeControl(state))
    }
}

impl InputHost for FakeInputs {
    fn devices(&self) -> Result<Vec<InputDevice>, CaptureError> {
        Ok(lock(&self.0).devices.clone())
    }

    fn default_device(&self) -> Option<String> {
        lock(&self.0).default.clone()
    }

    fn open(
        &self,
        name: &str,
        make_feed: &mut dyn FnMut(usize) -> InputFeed,
    ) -> Result<OpenedInput, CaptureError> {
        let mut s = lock(&self.0);
        let Some(label) = s
            .devices
            .iter()
            .find(|d| d.id == name)
            .map(|d| d.label.clone())
        else {
            return Err(CaptureError::NotListed(name.to_string()));
        };
        if s.silent.iter().any(|d| d == name) {
            s.opened.push(name.to_string());
            let never_fed = make_feed(s.channels as usize);
            return Ok(OpenedInput {
                name: label,
                rate: s.rate,
                channels: s.channels,
                stream: Box::new(never_fed),
            });
        }
        s.feed = Some(make_feed(s.channels as usize));
        s.opened.push(name.to_string());
        s.generation += 1;
        Ok(OpenedInput {
            name: label,
            rate: s.rate,
            channels: s.channels,
            stream: Box::new(FakeStream {
                state: self.0.clone(),
                generation: s.generation,
            }),
        })
    }
}

impl FakeControl {
    pub fn set_devices(&self, devices: &[&str]) {
        lock(&self.0).devices = devices.iter().map(|d| InputDevice::named(d)).collect();
    }

    /// Devices with ids apart from their labels: `(id, label)`.
    pub fn set_listing(&self, devices: &[(&str, &str)]) {
        lock(&self.0).devices = devices
            .iter()
            .map(|(id, label)| InputDevice {
                id: id.to_string(),
                label: label.to_string(),
            })
            .collect();
    }

    /// The device `id` opens but its callback never runs.
    pub fn set_silent(&self, id: &str) {
        lock(&self.0).silent.push(id.to_string());
    }

    pub fn set_format(&self, rate: u32, channels: u16) {
        let mut s = lock(&self.0);
        s.rate = rate;
        s.channels = channels;
    }

    /// One device callback with interleaved `data`; false if nothing is open.
    pub fn feed<T>(&self, data: &[T]) -> bool
    where
        T: Sample,
        f32: FromSample<T>,
    {
        match lock(&self.0).feed.as_mut() {
            Some(f) => {
                f.write(data);
                true
            }
            None => false,
        }
    }

    /// The device disappears, as cpal's error callback reports it.
    pub fn lose(&self) {
        if let Some(f) = lock(&self.0).feed.as_ref() {
            f.lose();
        }
    }

    /// An error from the stream's error callback (an xrun, say).
    pub fn error(&self, kind: ErrorKind) {
        if let Some(f) = lock(&self.0).feed.as_ref() {
            f.shared().note_error(kind);
        }
    }

    pub fn is_open(&self) -> bool {
        lock(&self.0).feed.is_some()
    }

    /// Every id opened so far, in order.
    pub fn opened(&self) -> Vec<String> {
        lock(&self.0).opened.clone()
    }
}

/// The listing of a Linux laptop with one analog codec behind PipeWire, as cpal 0.18
/// gives it: ALSA hints, then hw/plughw for each card by number. For tests.
pub fn alsa_laptop_listing() -> Vec<(String, String)> {
    [
        (
            "null",
            "Discard all samples (playback) or generate zero samples (capture)",
        ),
        (
            "lavrate",
            "Rate Converter Plugin Using Libav/FFmpeg Library",
        ),
        (
            "samplerate",
            "Rate Converter Plugin Using Samplerate Library",
        ),
        ("speexrate", "Rate Converter Plugin Using Speex Resampler"),
        ("jack", "JACK Audio Connection Kit"),
        ("oss", "Open Sound System"),
        ("pipewire", "PipeWire Sound Server"),
        ("pulse", "PulseAudio Sound Server"),
        (
            "speex",
            "Plugin using Speex DSP (resample, agc, denoise, echo, dereverb)",
        ),
        ("upmix", "Plugin for channel upmix (4,6,8)"),
        (
            "vdownmix",
            "Plugin for channel downmix (stereo) with a simple spacialization",
        ),
        (
            "default",
            "Default ALSA Output (currently PipeWire Media Server)",
        ),
        (
            "usbstream:CARD=Generic",
            "HD-Audio Generic\nUSB Stream Output",
        ),
        (
            "sysdefault:CARD=Generic_1",
            "HD-Audio Generic, ALC245 Analog\nDefault Audio Device",
        ),
        (
            "front:CARD=Generic_1,DEV=0",
            "HD-Audio Generic, ALC245 Analog\nFront output / input",
        ),
        (
            "usbstream:CARD=Generic_1",
            "HD-Audio Generic\nUSB Stream Output",
        ),
        (
            "hw:CARD=1,DEV=0",
            "HD-Audio Generic, ALC245 Analog\nDirect hardware device without any conversions",
        ),
        (
            "plughw:CARD=1,DEV=0",
            "HD-Audio Generic, ALC245 Analog\nHardware device with all software conversions",
        ),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect()
}
