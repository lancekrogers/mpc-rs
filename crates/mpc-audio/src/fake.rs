//! An input host with no device, for tests: the test plays the device callback.

use std::sync::{Arc, Mutex, MutexGuard};

use cpal::{ErrorKind, FromSample, Sample};

use crate::input::{CaptureError, InputFeed, InputHost, OpenedInput};

#[derive(Default)]
struct State {
    devices: Vec<String>,
    default: Option<String>,
    rate: u32,
    channels: u16,
    feed: Option<InputFeed>,
    opened: Vec<String>,
    generation: u64,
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
            devices: devices.iter().map(|d| d.to_string()).collect(),
            default: default.map(str::to_string),
            rate,
            channels,
            ..State::default()
        }));
        (FakeInputs(state.clone()), FakeControl(state))
    }
}

impl InputHost for FakeInputs {
    fn devices(&self) -> Result<Vec<String>, CaptureError> {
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
        if !s.devices.iter().any(|d| d == name) {
            return Err(CaptureError::NotListed(name.to_string()));
        }
        s.feed = Some(make_feed(s.channels as usize));
        s.opened.push(name.to_string());
        s.generation += 1;
        Ok(OpenedInput {
            name: name.to_string(),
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
        lock(&self.0).devices = devices.iter().map(|d| d.to_string()).collect();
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

    /// Every name opened so far, in order.
    pub fn opened(&self) -> Vec<String> {
        lock(&self.0).opened.clone()
    }
}
