//! AIFF and uncompressed AIFF-C: big-endian PCM (8-32 bit), little-endian 16-bit (`sowt`)
//! and 32/64-bit float. Other AIFF-C compression types are refused.

use std::io::{self, Read, Seek, SeekFrom};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    BigEndian,
    LittleEndian,
    Float32,
    Float64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Header {
    pub channels: u16,
    pub frames: u32,
    pub bits: u16,
    pub rate: f64,
    pub encoding: Encoding,
    /// Byte offset of the first frame and the bytes of sound data present.
    pub data_start: u64,
    pub data_len: u64,
}

impl Header {
    pub fn bytes_per_sample(&self) -> usize {
        match self.encoding {
            Encoding::Float32 => 4,
            Encoding::Float64 => 8,
            _ => (self.bits as usize).div_ceil(8),
        }
    }

    pub fn is_float(&self) -> bool {
        matches!(self.encoding, Encoding::Float32 | Encoding::Float64)
    }
}

fn err(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

/// The 80-bit IEEE extended float AIFF stores its rate in.
pub fn extended_to_f64(b: &[u8; 10]) -> f64 {
    let sign = if b[0] & 0x80 != 0 { -1.0 } else { 1.0 };
    let exp = (((b[0] & 0x7f) as i32) << 8) | b[1] as i32;
    let mant = u64::from_be_bytes([b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9]]);
    if exp == 0 && mant == 0 {
        return 0.0;
    }
    sign * mant as f64 * 2f64.powi(exp - 16383 - 63)
}

#[cfg(test)]
pub fn f64_to_extended(v: f64) -> [u8; 10] {
    let mut out = [0u8; 10];
    if v <= 0.0 || !v.is_finite() {
        return out;
    }
    let exp = v.log2().floor() as i32;
    let mant = (v / 2f64.powi(exp - 63)) as u64;
    let e = (exp + 16383) as u16;
    out[..2].copy_from_slice(&e.to_be_bytes());
    out[2..].copy_from_slice(&mant.to_be_bytes());
    out
}

fn read_u32<R: Read>(r: &mut R) -> io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_be_bytes(b))
}

/// Reads the FORM header and chunks up to the sound data; leaves `r` at the first frame.
pub fn read_header<R: Read + Seek>(r: &mut R) -> io::Result<Header> {
    let mut id = [0u8; 4];
    r.read_exact(&mut id)?;
    if &id != b"FORM" {
        return Err(err("not an AIFF file"));
    }
    let form_len = read_u32(r)? as u64;
    r.read_exact(&mut id)?;
    let aifc = match &id {
        b"AIFF" => false,
        b"AIFC" => true,
        _ => return Err(err("not an AIFF file")),
    };
    let file_end = 8 + form_len;
    let mut comm: Option<(u16, u32, u16, f64, Encoding)> = None;
    let mut ssnd: Option<(u64, u64)> = None;
    let mut at = 12u64;
    while at + 8 <= file_end {
        r.seek(SeekFrom::Start(at))?;
        if r.read_exact(&mut id).is_err() {
            break;
        }
        let len = read_u32(r)? as u64;
        let body = at + 8;
        match &id {
            b"COMM" => {
                let mut c = [0u8; 18];
                r.read_exact(&mut c)?;
                let channels = u16::from_be_bytes([c[0], c[1]]);
                let frames = u32::from_be_bytes([c[2], c[3], c[4], c[5]]);
                let bits = u16::from_be_bytes([c[6], c[7]]);
                let mut ext = [0u8; 10];
                ext.copy_from_slice(&c[8..18]);
                let rate = extended_to_f64(&ext);
                let mut encoding = Encoding::BigEndian;
                if aifc && len >= 22 {
                    let mut kind = [0u8; 4];
                    r.read_exact(&mut kind)?;
                    encoding = match &kind {
                        b"NONE" | b"twos" => Encoding::BigEndian,
                        b"sowt" => Encoding::LittleEndian,
                        b"fl32" | b"FL32" => Encoding::Float32,
                        b"fl64" | b"FL64" => Encoding::Float64,
                        other => {
                            return Err(err(format!(
                                "compressed AIFF-C ({}) is not supported",
                                String::from_utf8_lossy(other)
                            )));
                        }
                    };
                }
                comm = Some((channels, frames, bits, rate, encoding));
            }
            b"SSND" => {
                let offset = read_u32(r)? as u64;
                let _block = read_u32(r)?;
                let start = body + 8 + offset;
                let declared = len.saturating_sub(8 + offset);
                ssnd = Some((start, declared));
            }
            _ => {}
        }
        at = body + len + (len & 1);
    }
    let (channels, frames, bits, rate, encoding) = comm.ok_or_else(|| err("no COMM chunk"))?;
    let (data_start, declared) = ssnd.ok_or_else(|| err("no sound data"))?;
    if channels == 0 {
        return Err(err("no channels"));
    }
    let valid_bits = match encoding {
        Encoding::BigEndian => (1..=32).contains(&bits),
        Encoding::LittleEndian => bits == 16,
        Encoding::Float32 | Encoding::Float64 => true,
    };
    if !valid_bits {
        return Err(err(format!("{bits}-bit AIFF is not supported")));
    }
    if !(rate.is_finite() && rate >= 1.0) {
        return Err(err("no sample rate"));
    }
    let file_len = r.seek(SeekFrom::End(0))?;
    let data_len = declared.min(file_len.saturating_sub(data_start));
    r.seek(SeekFrom::Start(data_start))?;
    Ok(Header {
        channels,
        frames,
        bits,
        rate,
        encoding,
        data_start,
        data_len,
    })
}

/// One sample of `bytes` (its width from the header) as -1..1.
pub fn sample(h: &Header, bytes: &[u8]) -> f32 {
    match h.encoding {
        Encoding::Float32 => f32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        Encoding::Float64 => {
            let mut b = [0u8; 8];
            b.copy_from_slice(&bytes[..8]);
            f64::from_be_bytes(b) as f32
        }
        Encoding::LittleEndian => i16::from_le_bytes([bytes[0], bytes[1]]) as f32 / 32_768.0,
        Encoding::BigEndian => {
            let width = bytes.len();
            let mut v: i32 = 0;
            for &b in bytes {
                v = (v << 8) | b as i32;
            }
            let shift = 32 - 8 * width as u32;
            let v = (v << shift) >> shift;
            let container = 8 * width as u32;
            v as f32 / (1u64 << (container - 1)) as f32
        }
    }
}
