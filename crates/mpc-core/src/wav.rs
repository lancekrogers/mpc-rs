use std::fmt;
use std::io::Read;

#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub rate: u32,
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl Sample {
    pub fn mono(rate: u32, data: Vec<f32>) -> Self {
        Self {
            rate,
            r: data.clone(),
            l: data,
        }
    }

    pub fn frames(&self) -> usize {
        self.l.len()
    }
}

#[derive(Debug)]
pub enum WavError {
    Decode(hound::Error),
    NoChannels,
    Unsupported(String),
}

impl fmt::Display for WavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WavError::Decode(e) => write!(f, "wav decode: {e}"),
            WavError::NoChannels => write!(f, "wav has no channels"),
            WavError::Unsupported(what) => write!(f, "unsupported wav: {what}"),
        }
    }
}

impl std::error::Error for WavError {}

impl From<hound::Error> for WavError {
    fn from(e: hound::Error) -> Self {
        WavError::Decode(e)
    }
}

/// Decodes 8/16/24/32-bit integer or 32-bit float PCM. Channels past the second are ignored.
pub fn read_wav<R: Read>(reader: R) -> Result<Sample, WavError> {
    let mut wav = hound::WavReader::new(reader)?;
    let spec = wav.spec();
    let channels = spec.channels as usize;
    if channels == 0 {
        return Err(WavError::NoChannels);
    }
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => {
            if spec.bits_per_sample != 32 {
                return Err(WavError::Unsupported(format!(
                    "{}-bit float",
                    spec.bits_per_sample
                )));
            }
            wav.samples::<f32>().collect::<Result<_, _>>()?
        }
        hound::SampleFormat::Int => {
            let bits = spec.bits_per_sample;
            if bits == 0 || bits > 32 {
                return Err(WavError::Unsupported(format!("{bits}-bit int")));
            }
            let scale = 1.0 / (1u64 << (bits - 1)) as f32;
            wav.samples::<i32>()
                .map(|s| s.map(|v| v as f32 * scale))
                .collect::<Result<_, _>>()?
        }
    };
    let frames = interleaved.len() / channels;
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for frame in interleaved.chunks_exact(channels) {
        l.push(frame[0]);
        r.push(if channels > 1 { frame[1] } else { frame[0] });
    }
    Ok(Sample {
        rate: spec.sample_rate,
        l,
        r,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn encode(
        spec: hound::WavSpec,
        write: impl FnOnce(&mut hound::WavWriter<&mut Cursor<Vec<u8>>>),
    ) -> Vec<u8> {
        let mut cur = Cursor::new(Vec::new());
        {
            let mut w = hound::WavWriter::new(&mut cur, spec).unwrap();
            write(&mut w);
            w.finalize().unwrap();
        }
        cur.into_inner()
    }

    #[test]
    fn reads_16_bit_mono_into_both_channels() {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let bytes = encode(spec, |w| {
            for v in [0i16, 16_384, -32_768] {
                w.write_sample(v).unwrap();
            }
        });
        let s = read_wav(Cursor::new(bytes)).unwrap();
        assert_eq!(s.rate, 44_100);
        assert_eq!(s.l, vec![0.0, 0.5, -1.0]);
        assert_eq!(s.r, s.l);
    }

    #[test]
    fn reads_stereo_float_and_24_bit() {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let bytes = encode(spec, |w| {
            for v in [0.25f32, -0.75, 1.0, 0.0] {
                w.write_sample(v).unwrap();
            }
        });
        let s = read_wav(Cursor::new(bytes)).unwrap();
        assert_eq!(s.l, vec![0.25, 1.0]);
        assert_eq!(s.r, vec![-0.75, 0.0]);

        let spec24 = hound::WavSpec {
            channels: 1,
            sample_rate: 44_100,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        };
        let bytes = encode(spec24, |w| w.write_sample(-(1i32 << 22)).unwrap());
        assert_eq!(read_wav(Cursor::new(bytes)).unwrap().l, vec![-0.5]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(read_wav(Cursor::new(b"not a wav file".to_vec())).is_err());
    }
}
