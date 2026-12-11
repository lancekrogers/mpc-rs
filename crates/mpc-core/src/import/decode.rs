//! One decoder per format, each into stereo float at the file's own rate, refusing a file
//! longer than the limit as soon as its length is known.

use std::io::{BufReader, Read, Seek, SeekFrom};

use super::{Format, ImportError, SourceInfo, aiff};
use crate::wav::{Sample, read_wav};

/// Collects stereo frames, failing once more than `max` arrive.
struct Sink {
    l: Vec<f32>,
    r: Vec<f32>,
    max: usize,
    rate: u32,
}

impl Sink {
    fn new(rate: u32, max_seconds: f64, hint: Option<u64>) -> Result<Sink, ImportError> {
        let max = (max_seconds * rate as f64).floor() as usize;
        if let Some(n) = hint
            && n > max as u64
        {
            return Err(too_long(n, rate, max_seconds));
        }
        let cap = hint.map_or(0, |n| n as usize).min(max);
        Ok(Sink {
            l: Vec::with_capacity(cap),
            r: Vec::with_capacity(cap),
            max,
            rate,
        })
    }

    fn interleaved(
        &mut self,
        data: &[f32],
        channels: usize,
        max_seconds: f64,
    ) -> Result<(), ImportError> {
        let channels = channels.max(1);
        let frames = data.len() / channels;
        if self.l.len() + frames > self.max {
            return Err(too_long(
                (self.l.len() + frames) as u64,
                self.rate,
                max_seconds,
            ));
        }
        for f in data.chunks_exact(channels) {
            self.l.push(f[0]);
            self.r.push(if channels > 1 { f[1] } else { f[0] });
        }
        Ok(())
    }

    fn done(self) -> Result<Sample, ImportError> {
        if self.l.is_empty() {
            return Err(ImportError::Empty);
        }
        Ok(Sample {
            rate: self.rate,
            l: self.l,
            r: self.r,
        })
    }
}

fn too_long(frames: u64, rate: u32, max_seconds: f64) -> ImportError {
    ImportError::TooLong {
        seconds: frames as f64 / rate.max(1) as f64,
        max_seconds,
    }
}

fn decode_err(format: Format, e: impl std::fmt::Display) -> ImportError {
    ImportError::Decode(format, e.to_string())
}

pub fn wav<R: Read + Seek>(
    mut r: R,
    max_seconds: f64,
) -> Result<(SourceInfo, Sample), ImportError> {
    let (info, frames) = {
        let w = hound::WavReader::new(BufReader::new(&mut r))
            .map_err(|e| decode_err(Format::Wav, e))?;
        let spec = w.spec();
        let info = SourceInfo {
            format: Format::Wav,
            rate: spec.sample_rate,
            channels: spec.channels,
            bits: Some(spec.bits_per_sample),
            float: spec.sample_format == hound::SampleFormat::Float,
        };
        (info, w.duration() as u64)
    };
    Sink::new(info.rate.max(1), max_seconds, Some(frames))?;
    r.seek(SeekFrom::Start(0))?;
    let sample = read_wav(BufReader::new(r)).map_err(|e| decode_err(Format::Wav, e))?;
    if sample.l.is_empty() {
        return Err(ImportError::Empty);
    }
    Ok((info, sample))
}

pub fn aiff<R: Read + Seek>(
    mut r: R,
    max_seconds: f64,
) -> Result<(SourceInfo, Sample), ImportError> {
    let h = aiff::read_header(&mut r).map_err(|e| decode_err(Format::Aiff, e))?;
    let rate = h.rate.round() as u32;
    let info = SourceInfo {
        format: Format::Aiff,
        rate,
        channels: h.channels,
        bits: Some(if h.is_float() {
            h.bytes_per_sample() as u16 * 8
        } else {
            h.bits
        }),
        float: h.is_float(),
    };
    let width = h.bytes_per_sample();
    let frame_bytes = width * h.channels as usize;
    let frames = (h.data_len / frame_bytes as u64).min(h.frames as u64);
    let mut sink = Sink::new(rate, max_seconds, Some(frames))?;
    let mut reader = BufReader::new(r).take(frames * frame_bytes as u64);
    let mut chunk = vec![0u8; frame_bytes * 4096];
    let mut floats = Vec::with_capacity(h.channels as usize * 4096);
    let mut left = frames as usize;
    while left > 0 {
        let n = left.min(4096);
        let bytes = &mut chunk[..n * frame_bytes];
        reader.read_exact(bytes)?;
        floats.clear();
        floats.extend(bytes.chunks_exact(width).map(|b| aiff::sample(&h, b)));
        sink.interleaved(&floats, h.channels as usize, max_seconds)?;
        left -= n;
    }
    Ok((info, sink.done()?))
}

pub fn flac<R: Read>(r: R, max_seconds: f64) -> Result<(SourceInfo, Sample), ImportError> {
    let mut reader = claxon::FlacReader::new(r).map_err(|e| decode_err(Format::Flac, e))?;
    let si = reader.streaminfo();
    let info = SourceInfo {
        format: Format::Flac,
        rate: si.sample_rate,
        channels: si.channels as u16,
        bits: Some(si.bits_per_sample as u16),
        float: false,
    };
    let mut sink = Sink::new(si.sample_rate.max(1), max_seconds, si.samples)?;
    let scale = 1.0 / (1u64 << (si.bits_per_sample.clamp(1, 32) - 1)) as f32;
    let mut blocks = reader.blocks();
    let mut buffer = Vec::new();
    let mut frame = Vec::new();
    while let Some(block) = blocks
        .read_next_or_eof(buffer)
        .map_err(|e| decode_err(Format::Flac, e))?
    {
        let ch = block.channels();
        let right = if ch > 1 { 1 } else { 0 };
        frame.clear();
        for i in 0..block.duration() {
            frame.push(block.sample(0, i) as f32 * scale);
            frame.push(block.sample(right, i) as f32 * scale);
        }
        sink.interleaved(&frame, 2, max_seconds)?;
        buffer = block.into_buffer();
    }
    Ok((info, sink.done()?))
}

pub fn ogg<R: Read + Seek>(r: R, max_seconds: f64) -> Result<(SourceInfo, Sample), ImportError> {
    let mut reader = lewton::inside_ogg::OggStreamReader::new(r)
        .map_err(|e| decode_err(Format::OggVorbis, e))?;
    let rate = reader.ident_hdr.audio_sample_rate;
    let channels = reader.ident_hdr.audio_channels as usize;
    let info = SourceInfo {
        format: Format::OggVorbis,
        rate,
        channels: channels as u16,
        bits: None,
        float: true,
    };
    let mut sink = Sink::new(rate.max(1), max_seconds, None)?;
    while let Some(p) = reader
        .read_dec_packet_generic::<lewton::samples::InterleavedSamples<f32>>()
        .map_err(|e| decode_err(Format::OggVorbis, e))?
    {
        sink.interleaved(&p.samples, p.channel_count, max_seconds)?;
    }
    Ok((info, sink.done()?))
}

pub fn mp3<R: Read + Seek>(r: R, max_seconds: f64) -> Result<(SourceInfo, Sample), ImportError> {
    let mut reader = nanomp3::Reader::<_, f32>::new(BufReader::new(r))
        .map_err(|e| decode_err(Format::Mp3, e))?;
    let channels = reader.channels().ok_or(ImportError::Empty)?.num() as usize;
    let rate = reader.sample_rate();
    let info = SourceInfo {
        format: Format::Mp3,
        rate,
        channels: channels as u16,
        bits: None,
        float: true,
    };
    let mut sink = Sink::new(rate.max(1), max_seconds, reader.total_samples())?;
    let mut pcm = vec![0f32; 1152 * 2 * 8];
    loop {
        let n = reader
            .read(&mut pcm)
            .map_err(|e| decode_err(Format::Mp3, e))?;
        if n == 0 {
            break;
        }
        sink.interleaved(&pcm[..n], channels, max_seconds)?;
    }
    Ok((info, sink.done()?))
}
