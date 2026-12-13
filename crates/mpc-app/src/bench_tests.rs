use super::*;
use mpc_audio::bench::clicks::NoSignal;

fn p(s: &str) -> Result<Bench, String> {
    let args: Vec<String> = s.split_whitespace().map(str::to_string).collect();
    parse(&args)
}

#[test]
fn device_and_loopback_are_refused_without_the_guard() {
    for cmd in [
        "device",
        "device --list",
        "device --device alsa:hw:CARD=1,DEV=0 --block 128",
        "loopback",
        "loopback --input default --json",
    ] {
        let err = p(cmd).unwrap_err();
        assert!(err.contains(GUARD), "{cmd}: {err}");
        assert!(err.contains("real audio device"), "{err}");
    }
    assert!(p("loopback").unwrap_err().contains("plays clicks"));
    let args: Vec<String> = ["device", "--seconds", "1"].map(String::from).to_vec();
    assert_eq!(run(&args), ExitCode::from(2));
}

#[test]
fn the_guard_lets_device_and_loopback_through() {
    assert_eq!(p(&format!("device {GUARD} --list")).unwrap(), Bench::List);
    match p(&format!(
        "device {GUARD} --device x --block 128 --rate 44100 --seconds 600"
    ))
    .unwrap()
    {
        Bench::Device {
            device,
            rate,
            block,
            seconds,
            ..
        } => {
            assert_eq!(device.as_deref(), Some("x"));
            assert_eq!((rate, block, seconds), (Some(44_100), 128, 600.0));
        }
        other => panic!("{other:?}"),
    }
    match p(&format!(
        "loopback --input 2 {GUARD} --level-db -30 --clicks 8"
    ))
    .unwrap()
    {
        Bench::Loopback {
            input,
            clicks,
            level_db,
            block,
            ..
        } => {
            assert_eq!(input.as_deref(), Some("2"));
            assert_eq!((clicks, level_db, block), (8, -30.0, None));
        }
        other => panic!("{other:?}"),
    }
    assert!(p(&format!("device {GUARD} --block 64,128")).is_err());
}

#[test]
fn engine_defaults_and_bad_flags() {
    assert_eq!(
        p("engine").unwrap(),
        Bench::Engine {
            rates: vec![48_000],
            blocks: vec![64, 128, 256, 512],
            seconds: 10.0,
            knob_fx: DEFAULT_KNOB_FX.into(),
            json: false,
        }
    );
    match p("engine --rate 44100,48000 --block 128 --seconds 2 --json --knob-fx Delay").unwrap() {
        Bench::Engine {
            rates,
            blocks,
            seconds,
            knob_fx,
            json,
        } => {
            assert_eq!((rates, blocks), (vec![44_100, 48_000], vec![128]));
            assert_eq!((seconds, knob_fx.as_str(), json), (2.0, "Delay", true));
        }
        other => panic!("{other:?}"),
    }
    assert!(p("engine --block 0").is_err());
    assert!(p("engine --seconds 0").is_err());
    assert!(p("engine --block x").unwrap_err().contains("not a number"));
    assert!(
        p("engine --device x")
            .unwrap_err()
            .contains("unknown argument")
    );
    assert!(p(&format!("engine {GUARD}")).is_err());
    assert!(p("nope").unwrap_err().contains("unknown bench"));
    assert_eq!(p("").unwrap(), Bench::Help);
    assert_eq!(p("device --help").unwrap(), Bench::Help);
}

#[test]
fn an_engine_run_prints_a_row_per_block_and_json() {
    let opts = |block| EngineOpts {
        rate: 48_000,
        block,
        seconds: 0.05,
        warmup_seconds: 0.05,
        knob_fx: DEFAULT_KNOB_FX.into(),
        channels: 2,
    };
    let reports: Vec<EngineReport> = [64, 512]
        .into_iter()
        .map(|b| engine::run(&opts(b), &mut NotCounted).unwrap())
        .collect();
    let table = engine_table(&reports, 0.05, DEFAULT_KNOB_FX);
    assert_eq!(table.lines().filter(|l| l.starts_with(" 48000")).count(), 2);
    assert!(table.contains("not counted"));
    let v = engine_json(&reports, 0.05, DEFAULT_KNOB_FX);
    let rows = v["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["block"], 64);
    assert!(rows[0]["allocations"].is_null());
    assert!(rows[1]["time"]["p99_9"]["us"].as_f64().unwrap() > 0.0);
    assert!(rows[1]["time"]["budget_us"].as_f64().unwrap() > 10_000.0);
}

#[test]
fn a_loopback_with_nothing_back_says_so_plainly() {
    let r = LoopReport {
        output: "Out".into(),
        input: "In".into(),
        rate: 48_000,
        out_buffer: Some(256),
        in_buffer: None,
        in_period: 256,
        channel: 0,
        result: Err(NoSignal::Silent { rms_db: -120.0 }),
        sent: 20,
        blind: 0,
        xruns: 0,
        other_errors: 0,
        dropped: 0,
    };
    let text = loopback_text(&r);
    assert!(text.contains("no signal came back"), "{text}");
    assert!(text.contains("cable"));
    assert_eq!(loopback_json(&r)["result"]["found"], false);
}
