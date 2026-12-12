//! Long takes to disk: the capture pump hands recorded frames to a lock-free ring, and a
//! writer thread converts and writes them (`mpc_core::take_stream::TakeFile`), so neither
//! the audio callback nor the pump ever waits for the disk.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use mpc_core::record::{StopReason, Take};
use mpc_core::take::{TAKE_RATE, pad_name, unique_path};
use mpc_core::take_stream::{TakeFile, part_path};

/// Seconds the ring holds at the highest input rate before frames are lost to a slow disk.
pub const STREAM_RING_SECONDS: usize = 4;
const MAX_RATE: usize = 192_000;
const POLL: Duration = Duration::from_millis(5);

/// A take the writer finished (or failed to).
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenTake {
    pub pad: usize,
    /// The finished WAV in the take folder, or why it could not be written.
    pub result: Result<PathBuf, String>,
    /// Frames in the file, at 44.1 kHz.
    pub frames: u64,
    pub reason: StopReason,
    pub pre_roll: usize,
    pub dropped_frames: u64,
    pub xruns: u64,
    pub peak: f32,
    /// Source frames lost because the disk fell behind (written as silence).
    pub disk_dropped: u64,
}

impl WrittenTake {
    pub fn seconds(&self) -> f64 {
        self.frames as f64 / TAKE_RATE as f64
    }
}

struct Meta {
    pad: usize,
    reason: StopReason,
    pre_roll: usize,
    dropped_frames: u64,
    xruns: u64,
    peak: f32,
    disk_dropped: u64,
}

enum Msg {
    Begin {
        dir: PathBuf,
        name: String,
        rate: u32,
    },
    /// The take ends after `frames` source frames from the ring, then `silence` frames the
    /// ring had no room for.
    End {
        frames: u64,
        silence: usize,
        meta: Meta,
    },
}

/// The pump's side: what it has pushed for the take being written.
pub(crate) struct Stream {
    dir: PathBuf,
    prefix: String,
    ctl: Option<mpsc::Sender<Msg>>,
    done: mpsc::Receiver<WrittenTake>,
    tx: rtrb::Producer<f32>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    active: bool,
    pad: usize,
    frames: u64,
    pending_silence: usize,
    take_dropped: u64,
    dropped: u64,
}

impl Stream {
    pub(crate) fn spawn(dir: &Path, prefix: &str) -> std::io::Result<Stream> {
        let (tx, rx) = rtrb::RingBuffer::new(MAX_RATE * STREAM_RING_SECONDS * 2);
        let (ctl, ctl_rx) = mpsc::channel();
        let (done_tx, done) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::Builder::new()
            .name("take-writer".into())
            .spawn(move || run(ctl_rx, rx, done_tx, flag))?;
        Ok(Stream {
            dir: dir.to_path_buf(),
            prefix: prefix.to_string(),
            ctl: Some(ctl),
            done,
            tx,
            stop,
            thread: Some(thread),
            active: false,
            pad: 0,
            frames: 0,
            pending_silence: 0,
            take_dropped: 0,
            dropped: 0,
        })
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// Source frames lost to a slow disk, over all takes.
    pub(crate) fn dropped(&self) -> u64 {
        self.dropped
    }

    pub(crate) fn writing(&self) -> bool {
        self.active
    }

    /// Samples handed over and not yet taken by the writer.
    pub(crate) fn backlog(&self) -> usize {
        self.tx.buffer().capacity() - self.tx.slots()
    }

    /// Recorded frames of the take for `pad` at `rate`; starts the file on the first call.
    pub(crate) fn push(&mut self, l: &[f32], r: &[f32], pad: usize, rate: u32) {
        if !self.active {
            self.active = true;
            self.pad = pad;
            self.frames = 0;
            self.take_dropped = 0;
            let name = format!("{}-{}", self.prefix, pad_name(pad));
            self.send(Msg::Begin {
                dir: self.dir.clone(),
                name,
                rate,
            });
        }
        let n = l.len().min(r.len());
        self.frames += n as u64;
        self.flush_silence();
        let room = if self.pending_silence > 0 {
            0
        } else {
            n.min(self.tx.slots() / 2)
        };
        for i in 0..room {
            let _ = self.tx.push(l[i]);
            let _ = self.tx.push(r[i]);
        }
        let lost = n - room;
        self.pending_silence += lost;
        self.take_dropped += lost as u64;
        self.dropped += lost as u64;
    }

    /// Silence owed for frames that did not fit, as room allows.
    pub(crate) fn flush_silence(&mut self) {
        let k = self.pending_silence.min(self.tx.slots() / 2);
        for _ in 0..k * 2 {
            let _ = self.tx.push(0.0);
        }
        self.pending_silence -= k;
    }

    /// The last of the take, then its end.
    pub(crate) fn end(&mut self, take: &Take, pad: usize) {
        if !take.l.is_empty() || !self.active {
            self.push(&take.l, &take.r, pad, take.rate);
        }
        let meta = Meta {
            pad: self.pad,
            reason: take.reason,
            pre_roll: take.pre_roll,
            dropped_frames: take.dropped_frames,
            xruns: take.xruns,
            peak: take.peak,
            disk_dropped: self.take_dropped,
        };
        let silence = std::mem::take(&mut self.pending_silence);
        self.send(Msg::End {
            frames: self.frames - silence as u64,
            silence,
            meta,
        });
        self.active = false;
    }

    pub(crate) fn finished(&mut self) -> Option<WrittenTake> {
        self.done.try_recv().ok()
    }

    fn send(&self, msg: Msg) {
        if let Some(c) = &self.ctl {
            let _ = c.send(msg);
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.ctl = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Open {
    file: Option<TakeFile>,
    error: Option<String>,
    dir: PathBuf,
    name: String,
    consumed: u64,
}

fn run(
    ctl: mpsc::Receiver<Msg>,
    mut rx: rtrb::Consumer<f32>,
    done: mpsc::Sender<WrittenTake>,
    stop: Arc<AtomicBool>,
) {
    let (mut l, mut r) = (Vec::new(), Vec::new());
    let mut open: Option<Open> = None;
    loop {
        match ctl.recv_timeout(POLL) {
            Ok(Msg::Begin { dir, name, rate }) => {
                let made = TakeFile::create(&part_path(&dir, &name), rate);
                open = Some(Open {
                    error: made.as_ref().err().map(|e| e.to_string()),
                    file: made.ok(),
                    dir,
                    name,
                    consumed: 0,
                });
            }
            Ok(Msg::End {
                frames,
                silence,
                meta,
            }) => {
                if let Some(mut o) = open.take() {
                    while o.consumed < frames {
                        let want = (frames - o.consumed) as usize;
                        if drain(&mut rx, &mut o, want, &mut l, &mut r) == 0 {
                            if stop.load(Ordering::Relaxed) {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(1));
                        }
                    }
                    if let Some(f) = &mut o.file
                        && let Err(e) = f.silence(silence)
                    {
                        o.error = Some(e.to_string());
                        if let Some(f) = o.file.take() {
                            f.abandon();
                        }
                    }
                    let _ = done.send(close(o, meta));
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Some(mut o) = open.take() {
                    drain(&mut rx, &mut o, usize::MAX, &mut l, &mut r);
                    if let Some(f) = o.file.take() {
                        let _ = f.finish(&unique_path(&o.dir, &o.name));
                    }
                }
                return;
            }
        }
        if let Some(o) = &mut open {
            drain(&mut rx, o, usize::MAX, &mut l, &mut r);
        }
    }
}

/// Moves up to `max` frames from the ring into the open file; returns how many.
fn drain(
    rx: &mut rtrb::Consumer<f32>,
    o: &mut Open,
    max: usize,
    l: &mut Vec<f32>,
    r: &mut Vec<f32>,
) -> usize {
    let n = (rx.slots() / 2).min(max);
    if n == 0 {
        return 0;
    }
    l.clear();
    r.clear();
    if let Ok(chunk) = rx.read_chunk(n * 2) {
        let (a, b) = chunk.as_slices();
        for pair in a.as_chunks::<2>().0.iter().chain(b.as_chunks::<2>().0) {
            l.push(pair[0]);
            r.push(pair[1]);
        }
        chunk.commit_all();
    }
    o.consumed += n as u64;
    if let Some(f) = &mut o.file
        && let Err(e) = f.push(l, r)
    {
        o.error = Some(e.to_string());
        if let Some(f) = o.file.take() {
            f.abandon();
        }
    }
    n
}

fn close(mut o: Open, meta: Meta) -> WrittenTake {
    let (result, frames) = match o.file.take() {
        Some(f) => {
            let dest = unique_path(&o.dir, &o.name);
            match f.finish(&dest) {
                Ok(frames) => (Ok(dest), frames),
                Err(e) => (Err(e.to_string()), 0),
            }
        }
        None => (
            Err(o.error.take().unwrap_or_else(|| "not written".into())),
            0,
        ),
    };
    WrittenTake {
        pad: meta.pad,
        result,
        frames,
        reason: meta.reason,
        pre_roll: meta.pre_roll,
        dropped_frames: meta.dropped_frames,
        xruns: meta.xruns,
        peak: meta.peak,
        disk_dropped: meta.disk_dropped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpc_core::resample::converted_len;
    use mpc_core::wav::read_wav;

    #[test]
    fn frames_that_overflow_the_ring_become_silence_and_the_length_stays_true() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-scratch/overflow");
        let _ = std::fs::remove_dir_all(&dir);
        let mut st = Stream::spawn(&dir, "rec").unwrap();
        let n = MAX_RATE * (STREAM_RING_SECONDS + 1);
        let l = vec![0.5f32; n];
        st.push(&l, &l, 3, MAX_RATE as u32);
        assert!(st.dropped() >= MAX_RATE as u64, "{}", st.dropped());
        let take = Take {
            rate: MAX_RATE as u32,
            l: vec![0.5; 10],
            r: vec![0.5; 10],
            reason: StopReason::Manual,
            pre_roll: 0,
            dropped_frames: 0,
            xruns: 0,
            peak: 0.5,
        };
        st.end(&take, 3);
        let w = loop {
            if let Some(w) = st.finished() {
                break w;
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        assert_eq!(w.disk_dropped, st.dropped());
        let s = read_wav(std::fs::File::open(w.result.unwrap()).unwrap()).unwrap();
        assert_eq!(
            s.frames(),
            converted_len(n + 10, MAX_RATE as u32, TAKE_RATE)
        );
        let kept = converted_len(n - w.disk_dropped as usize, MAX_RATE as u32, TAKE_RATE);
        assert!(s.l[100..kept - 100].iter().all(|&v| (v - 0.5).abs() < 1e-6));
        assert!(s.l[kept + 100..s.frames() - 100].iter().all(|&v| v == 0.0));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
