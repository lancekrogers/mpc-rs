use super::*;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mpc-core-export-{tag}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn names_follow_term_mpc() {
    assert_eq!(file_base("My Song/1", "song"), "My Song-1");
    assert_eq!(file_base("  a\u{e9}\u{1f941}b  ", "song"), "a-b");
    assert_eq!(file_base("...", "song"), "song");
    assert_eq!(file_base("..x", "song"), "x");
    assert_eq!(file_base("", "sample"), "sample");
    assert_eq!(file_base(&"z".repeat(80), "song").len(), 64);
}

#[test]
fn a_file_is_never_replaced() {
    let dir = scratch("names");
    fs::write(dir.join("again.wav"), "x").unwrap();
    assert_eq!(export_path(&dir, "again", "song"), dir.join("again-2.wav"));
    let a = write_new(&dir, "again", "song", b"one").unwrap();
    let b = write_new(&dir, "again", "song", b"two").unwrap();
    assert_eq!(
        (a.clone(), b.clone()),
        (dir.join("again-2.wav"), dir.join("again-3.wav"))
    );
    assert_eq!(fs::read(dir.join("again.wav")).unwrap(), b"x");
    assert_eq!(fs::read(a).unwrap(), b"one");
    assert_eq!(fs::read(b).unwrap(), b"two");
    let left: Vec<_> = fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).collect();
    assert_eq!(left.len(), 3, "no temp file left behind");
    for f in ["again.wav", "again-2.wav", "again-3.wav"] {
        fs::remove_file(dir.join(f)).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
fn wav24_rounds_and_clamps_as_term_mpc() {
    let bytes = encode_wav24(44_100, &[0.5, -1.5, f32::NAN], &[-0.5, 2.0, 1.0]);
    assert_eq!(bytes.len(), 44 + 18);
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 36 + 18);
    assert_eq!(u16::from_le_bytes([bytes[34], bytes[35]]), 24);
    let s = |i: usize| i32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], 0]) << 8 >> 8;
    assert_eq!(s(44), 4_194_304);
    assert_eq!(s(47), -4_194_303);
    assert_eq!(s(50), -8_388_607);
    assert_eq!(s(53), 8_388_607);
    assert_eq!(s(56), 0);
    assert_eq!(s(59), 8_388_607);
    let read = crate::wav::read_wav(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(read.rate, 44_100);
    assert_eq!(read.frames(), 3);
}

#[test]
fn a_song_length_is_rounded_once() {
    let mut p = Project::new("t");
    p.bpm = 133.0;
    p.time_sig = [3, 4];
    p.sequences[0].bars = 1;
    p.song = vec![0, 0, 0];
    let one = sequence_frames_exact(&p, 0, 44_100);
    assert!(one.fract() > 0.0);
    let song = render_length(&p, Source::Song { from: 0 }, 44_100);
    assert_eq!(song, (3.0 * one - 1e-6).ceil() as usize);
    assert_ne!(song, 3 * render_length(&p, Source::Sequence(0), 44_100));
    assert_eq!(
        render_length(&p, Source::Song { from: 2 }, 44_100),
        render_length(&p, Source::Sequence(0), 44_100)
    );
    assert_eq!(render_length(&p, Source::Song { from: 9 }, 44_100), 0);
}
