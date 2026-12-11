use std::f64::consts::TAU;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use super::aiff::f64_to_extended;
use super::*;
use crate::resample::{convert, converted_len};

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-scratch/import")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/import")
        .join(name)
}

fn tone(rate: u32, hz: f64, amp: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| (amp * (TAU * hz * n as f64 / rate as f64).sin()) as f32)
        .collect()
}

/// Frequency from rising zero crossings over the middle half.
fn hz(x: &[f32], rate: u32) -> f64 {
    let x = &x[x.len() / 4..x.len() * 3 / 4];
    let at: Vec<f64> = x
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| i as f64 + (w[0] / (w[0] - w[1])) as f64)
        .collect();
    (at.len() - 1) as f64 * rate as f64 / (at[at.len() - 1] - at[0])
}

/// Peak amplitude of a sine from its RMS, over the middle half.
fn amp(x: &[f32]) -> f64 {
    let m = &x[x.len() / 4..x.len() * 3 / 4];
    (m.iter().map(|&v| (v as f64).powi(2)).sum::<f64>() / m.len() as f64 * 2.0).sqrt()
}

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

fn wav_bytes(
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

fn int_wav(rate: u32, channels: u16, bits: u16, frames: &[f32]) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: bits,
        sample_format: hound::SampleFormat::Int,
    };
    wav_bytes(spec, |w| {
        let full = (1i64 << (bits - 1)) - 1;
        for &v in frames {
            let q = (v as f64 * full as f64).round() as i32;
            if bits == 8 {
                w.write_sample(q as i8).unwrap();
            } else {
                w.write_sample(q).unwrap();
            }
        }
    })
}

fn aiff_bytes(kind: Option<&[u8; 4]>, channels: u16, bits: u16, rate: f64, data: &[u8]) -> Vec<u8> {
    let width = if kind == Some(b"fl32") {
        4
    } else {
        (bits as usize).div_ceil(8)
    };
    let frames = (data.len() / (width * channels as usize)) as u32;
    let mut comm = Vec::new();
    comm.extend_from_slice(&channels.to_be_bytes());
    comm.extend_from_slice(&frames.to_be_bytes());
    comm.extend_from_slice(&bits.to_be_bytes());
    comm.extend_from_slice(&f64_to_extended(rate));
    if let Some(k) = kind {
        comm.extend_from_slice(k);
        comm.extend_from_slice(&[0, 0]);
    }
    let mut body = Vec::new();
    body.extend_from_slice(if kind.is_some() { b"AIFC" } else { b"AIFF" });
    body.extend_from_slice(b"COMM");
    body.extend_from_slice(&(comm.len() as u32).to_be_bytes());
    body.extend_from_slice(&comm);
    body.extend_from_slice(b"SSND");
    body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
    body.extend_from_slice(&[0; 8]);
    body.extend_from_slice(data);
    if data.len() % 2 == 1 {
        body.push(0);
    }
    let mut out = b"FORM".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

fn decode_bytes(bytes: Vec<u8>, opts: &ImportOptions) -> Result<(SourceInfo, Sample), ImportError> {
    decode(Cursor::new(bytes), opts)
}

const ANY: ImportOptions = ImportOptions {
    max_seconds: MAX_SAMPLE_SECONDS,
    guide_formats_only: false,
};

#[test]
fn formats_are_told_apart_by_their_bytes_not_their_names() {
    let wav = int_wav(44_100, 1, 16, &[0.0; 4]);
    assert_eq!(sniff(&wav), Some(Format::Wav));
    assert_eq!(
        sniff(&aiff_bytes(None, 1, 16, 44_100.0, &[0; 4])),
        Some(Format::Aiff)
    );
    let read = |n: &str| fs::read(fixture(n)).unwrap();
    assert_eq!(sniff(&read("tone-96k-24.flac")), Some(Format::Flac));
    assert_eq!(sniff(&read("tone-48k.ogg")), Some(Format::OggVorbis));
    assert_eq!(sniff(&read("tone-44k.mp3")), Some(Format::Mp3));
    assert_eq!(sniff(b"hello, this is plain text and nothing else"), None);
    assert!(matches!(
        decode_bytes(b"not audio at all".to_vec(), &ANY),
        Err(ImportError::UnknownFormat)
    ));
    assert!(is_audio_file(Path::new("a/B.AIFF")) && !is_audio_file(Path::new("x.txt")));
}

#[test]
fn wav_bit_depths_and_rates_decode_and_the_guide_limits_apply() {
    let x = [0.5f32, -0.25, 0.0, 1.0];
    for bits in [8u16, 16, 24, 32] {
        let (info, s) = decode_bytes(int_wav(48_000, 1, bits, &x), &ANY).unwrap();
        assert_eq!(
            (info.bits, info.rate, info.channels),
            (Some(bits), 48_000, 1)
        );
        let tol = 1.0 / (1u64 << (bits - 1)) as f32;
        for (a, b) in s.l.iter().zip(&x) {
            assert!((a - b).abs() <= tol, "{bits}-bit {a} vs {b}");
        }
        assert_eq!(s.l, s.r);
        let guide = decode_bytes(int_wav(48_000, 1, bits, &x), &ImportOptions::default());
        assert_eq!(guide.is_ok(), bits == 16 || bits == 24, "{bits}-bit");
    }
    for rate in [22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 192_000] {
        let r = decode_bytes(int_wav(rate, 2, 16, &x), &ImportOptions::default());
        assert_eq!(r.is_ok(), IMPORT_RATES.contains(&rate), "{rate} Hz");
    }
    let float = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let bytes = wav_bytes(float, |w| {
        for v in [0.25f32, -0.75] {
            w.write_sample(v).unwrap();
        }
    });
    let (info, s) = decode_bytes(bytes.clone(), &ANY).unwrap();
    assert!(info.float && term_mpc_plays_directly(&info));
    assert_eq!((s.l[0], s.r[0]), (0.25, -0.75));
    assert!(matches!(
        decode_bytes(bytes, &ImportOptions::default()),
        Err(ImportError::OutsideGuide(_))
    ));
}

#[test]
fn aiff_and_aiff_c_decode_exactly() {
    let pcm16: Vec<u8> = [16_384i16, -32_768, 0, 8_192]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    let (info, s) = decode_bytes(
        aiff_bytes(None, 2, 16, 44_100.0, &pcm16),
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(
        (info.format, info.rate, info.bits),
        (Format::Aiff, 44_100, Some(16))
    );
    assert_eq!(
        (s.l.clone(), s.r.clone()),
        (vec![0.5, 0.0], vec![-1.0, 0.25])
    );

    let sowt: Vec<u8> = [16_384i16, -16_384]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let (_, s) = decode_bytes(aiff_bytes(Some(b"sowt"), 1, 16, 48_000.0, &sowt), &ANY).unwrap();
    assert_eq!(s.l, vec![0.5, -0.5]);

    let pcm24: Vec<u8> = [-(1i32 << 22), (1 << 23) - 1]
        .iter()
        .flat_map(|v| v.to_be_bytes()[1..].to_vec())
        .collect();
    let (info, s) = decode_bytes(
        aiff_bytes(None, 1, 24, 96_000.0, &pcm24),
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!((info.rate, info.bits), (96_000, Some(24)));
    assert_eq!(s.l[0], -0.5);
    assert!((s.l[1] - 1.0).abs() < 1e-6);

    let fl: Vec<u8> = [0.125f32, -0.5]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    let (info, s) = decode_bytes(aiff_bytes(Some(b"fl32"), 1, 32, 44_100.0, &fl), &ANY).unwrap();
    assert!(info.float);
    assert_eq!(s.l, vec![0.125, -0.5]);

    let err = decode_bytes(aiff_bytes(Some(b"ulaw"), 1, 16, 44_100.0, &[0; 4]), &ANY).unwrap_err();
    assert!(
        err.to_string().contains("compressed AIFF-C (ulaw)"),
        "{err}"
    );
    assert_eq!(
        super::aiff::extended_to_f64(&f64_to_extended(44_100.0)),
        44_100.0
    );
}

#[test]
fn flac_ogg_and_mp3_fixtures_decode_to_their_tones() {
    let cases = [
        ("tone-96k-24.flac", Format::Flac, 96_000, 0.05, 0.0, 1e-4),
        ("tone-48k.ogg", Format::OggVorbis, 48_000, 0.5, 1024.0, 0.02),
        ("tone-44k.mp3", Format::Mp3, 44_100, 0.5, 1152.0, 0.03),
    ];
    for (name, format, rate, secs, slack, level_tol) in cases {
        let (info, s) = decode_file(&fixture(name), &ImportOptions::default()).unwrap();
        assert_eq!(
            (info.format, info.rate, info.channels),
            (format, rate, 2),
            "{name}"
        );
        let want = secs * rate as f64;
        assert!(
            (s.frames() as f64 - want).abs() <= slack,
            "{name}: {} frames",
            s.frames()
        );
        assert!(
            (hz(&s.l, rate) - 1000.0).abs() < 0.5,
            "{name} left {}",
            hz(&s.l, rate)
        );
        assert!(
            (hz(&s.r, rate) - 2000.0).abs() < 1.0,
            "{name} right {}",
            hz(&s.r, rate)
        );
        assert!(
            (amp(&s.l) - 0.5).abs() < level_tol,
            "{name} left level {}",
            amp(&s.l)
        );
        assert!(
            (amp(&s.r) - 0.25).abs() < level_tol,
            "{name} right level {}",
            amp(&s.r)
        );
    }
}

#[test]
fn the_length_limit_refuses_long_files_before_or_while_decoding() {
    let short = ImportOptions {
        max_seconds: 0.02,
        guide_formats_only: false,
    };
    let wav = int_wav(44_100, 1, 16, &tone(44_100, 440.0, 0.5, 4_410));
    match decode_bytes(wav, &short) {
        Err(ImportError::TooLong { seconds, .. }) => assert!((seconds - 0.1).abs() < 1e-9),
        other => panic!("{other:?}"),
    }
    for name in ["tone-96k-24.flac", "tone-48k.ogg", "tone-44k.mp3"] {
        let r = decode_file(&fixture(name), &short);
        assert!(
            matches!(r, Err(ImportError::TooLong { .. })),
            "{name}: {r:?}"
        );
    }
    assert_eq!(ImportOptions::default().max_seconds, 1200.0);
}

#[test]
fn band_limited_conversion_keeps_the_passband_and_removes_what_would_fold_back() {
    let n = 48_000;
    for (from, f) in [
        (96_000, 1_000.0),
        (96_000, 10_000.0),
        (96_000, 19_000.0),
        (48_000, 19_000.0),
        (32_000, 12_000.0),
    ] {
        let x = tone(from, f, 0.5, n);
        let (l, _) = convert_sinc(&x, &x, from, 44_100);
        assert_eq!(l.len(), converted_len(n, from, 44_100));
        let ideal = tone(44_100, f, 0.5, l.len());
        let m = l.len() / 4..l.len() * 3 / 4;
        let err = l[m.clone()]
            .iter()
            .zip(&ideal[m])
            .fold(0.0f32, |e, (a, b)| e.max((a - b).abs()));
        let err_db = db(err as f64);
        assert!(
            err_db < -95.0,
            "{from} Hz, {f} Hz tone: max error {err_db:.1} dBFS"
        );
    }
    // Measured: error -100.6 to -118.3 dBFS up to 19 kHz; aliases -98.1 to -111.5 dB, where
    // the Hermite stream gives -0.5 to -3.1 dB.
    // Above the new Nyquist: the Hermite stream folds these back; this conversion must not.
    for (from, f) in [(96_000, 30_000.0), (96_000, 23_000.0), (48_000, 23_500.0)] {
        let x = tone(from, f, 0.5, n);
        let (sinc, _) = convert_sinc(&x, &x, from, 44_100);
        let (herm, _) = convert(&x, &x, from, 44_100);
        let sinc_db = db(amp(&sinc) / 0.5);
        let herm_db = db(amp(&herm) / 0.5);
        assert!(
            sinc_db < -95.0,
            "{from} Hz, {f} Hz: alias at {sinc_db:.1} dB"
        );
        assert!(
            herm_db > -10.0,
            "{from} Hz, {f} Hz: Hermite alias {herm_db:.1} dB"
        );
    }
}

#[test]
fn streaming_conversion_matches_whole_buffer_in_any_chunking() {
    let x = tone(96_000, 3_000.0, 0.7, 200_000);
    let (want, _) = convert_sinc(&x, &x, 96_000, 44_100);
    let mut rs = SincResampler::new(96_000, 44_100);
    let mut got = Vec::new();
    for chunk in x.chunks(331) {
        for &v in chunk {
            rs.push(v, v, |a, _| got.push(a));
        }
    }
    rs.finish(|a, _| got.push(a));
    assert_eq!(got, want);
}

#[test]
fn a_44k_wav_is_copied_as_is_and_others_are_stored_as_24_bit_44k() {
    let dir = scratch("store");
    let src = dir.join("src");
    fs::create_dir_all(&src).unwrap();
    let mut project = Project::new("p");

    let x = tone(44_100, 440.0, 0.5, 4_410);
    let direct = int_wav(44_100, 1, 16, &x);
    fs::write(src.join("kick.wav"), &direct).unwrap();
    let a = import_file(
        &dir,
        &mut project,
        0,
        &src.join("kick.wav"),
        &ImportOptions::default(),
    )
    .unwrap();
    assert!(a.copied);
    assert_eq!(a.library_path, "./samples/kick.wav");
    assert_eq!(fs::read(&a.path).unwrap(), direct);
    assert_eq!(project.pads[0].sample.as_deref(), Some(a.id.as_str()));
    assert_eq!(project.library_path(&a.id), Some("./samples/kick.wav"));

    let b = import_file(
        &dir,
        &mut project,
        1,
        &src.join("kick.wav"),
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(b.library_path, "./samples/kick-2.wav");

    let c = import_file(
        &dir,
        &mut project,
        2,
        &fixture("tone-96k-24.flac"),
        &ImportOptions::default(),
    )
    .unwrap();
    assert!(!c.copied);
    assert_eq!(c.library_path, "./samples/tone-96k-24.wav");
    let spec = hound::WavReader::open(&c.path).unwrap().spec();
    assert_eq!(
        (spec.sample_rate, spec.bits_per_sample, spec.channels),
        (44_100, 24, 2)
    );
    assert_eq!(c.sample.frames(), converted_len(4_800, 96_000, 44_100));
    assert!((hz(&c.sample.l, 44_100) - 1000.0).abs() < 0.5);
    assert!((amp(&c.sample.l) - 0.5).abs() < 1e-3);

    let none = import_file(
        &dir,
        &mut project,
        3,
        &src.join("missing.mp3"),
        &ImportOptions::default(),
    );
    assert!(matches!(none, Err(ImportError::Io(_))));
    assert_eq!(project.pads[3].sample, None);
}
