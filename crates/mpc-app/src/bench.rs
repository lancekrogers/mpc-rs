//! `mpc-rs bench`: the engine bench, which runs anywhere, and the device and loopback benches,
//! which open real devices and refuse to run without `--i-am-at-the-machine`.

use std::process::ExitCode;

use mpc_audio::bench::clicks::Detection;
use mpc_audio::bench::device::{self, DeviceOpts, DeviceReport};
use mpc_audio::bench::engine::{self, EngineOpts, EngineReport, NotCounted};
use mpc_audio::bench::load::{DEFAULT_KNOB_FX, LATCHED_PAD_FX};
use mpc_audio::bench::loopback::{self, LoopOpts, LoopReport};
use mpc_audio::bench::stats::Summary;
use serde_json::{Value, json};

pub const GUARD: &str = "--i-am-at-the-machine";

pub const USAGE: &str =
    "usage: mpc-rs bench engine [--rate 48000] [--block 64,128,256,512] [--seconds 10]
                           [--knob-fx NAME] [--json]
       mpc-rs bench device --i-am-at-the-machine [--list] [--device ID] [--rate HZ]
                           [--block FRAMES] [--seconds 60] [--knob-fx NAME] [--json]
       mpc-rs bench loopback --i-am-at-the-machine [--output ID] [--input NAME|ID|default|N]
                           [--rate HZ] [--block FRAMES] [--clicks 20] [--level-db -20] [--json]

  engine    renders a dense session (16 pads, a busy sequence, 16-32 voices, Knob FX, four
            Pad FX, Flex Beat, the compressor, resample feed, MIDI clock) through the audio
            callback with no device, and times every callback. Runs anywhere.
  device    opens an output device and runs the same session through it for real, written to
            the device as silence: the engine renders at full level, then each buffer is
            overwritten with zeros before the device gets it. Reports the buffer the device
            gave, callback jitter, late callbacks and xruns. --list lists the outputs.
  loopback  MAKES SOUND: plays a short click train at a low level through an output and
            records an input joined to it by a cable, then reports the round trip.
  device and loopback open real devices, so they run only with --i-am-at-the-machine.";

#[derive(Debug, Clone, PartialEq)]
pub enum Bench {
    Help,
    Engine {
        rates: Vec<u32>,
        blocks: Vec<usize>,
        seconds: f64,
        knob_fx: String,
        json: bool,
    },
    List,
    Device {
        device: Option<String>,
        rate: Option<u32>,
        block: u32,
        seconds: f64,
        knob_fx: String,
        json: bool,
    },
    Loopback {
        output: Option<String>,
        input: Option<String>,
        rate: Option<u32>,
        block: Option<u32>,
        clicks: usize,
        level_db: f64,
        json: bool,
    },
}

fn list<T: std::str::FromStr>(flag: &str, v: &str) -> Result<Vec<T>, String> {
    v.split(',')
        .map(|x| {
            x.trim()
                .parse()
                .map_err(|_| format!("{flag}: not a number: {x}"))
        })
        .collect()
}

fn one<T: std::str::FromStr>(flag: &str, v: &str) -> Result<T, String> {
    v.trim()
        .parse()
        .map_err(|_| format!("{flag}: not a number: {v}"))
}

/// Parses the words after `bench`. Device and loopback without the guard flag are refused
/// here, before anything could touch a device.
pub fn parse(args: &[String]) -> Result<Bench, String> {
    let Some(kind) = args.first().map(String::as_str) else {
        return Ok(Bench::Help);
    };
    if matches!(kind, "-h" | "--help" | "help") || args.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(Bench::Help);
    }
    let mut guard = false;
    let mut json = false;
    let mut list_only = false;
    let mut rates: Option<Vec<u32>> = None;
    let mut blocks: Option<Vec<usize>> = None;
    let mut seconds: Option<f64> = None;
    let mut knob_fx = DEFAULT_KNOB_FX.to_string();
    let (mut device, mut output, mut input) = (None, None, None);
    let mut clicks = 20usize;
    let mut level_db = -20.0f64;
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            GUARD => guard = true,
            "--json" => json = true,
            "--list" if kind == "device" => list_only = true,
            "--rate" => rates = Some(list("--rate", &value()?)?),
            "--block" => blocks = Some(list("--block", &value()?)?),
            "--seconds" => seconds = Some(one("--seconds", &value()?)?),
            "--knob-fx" if kind != "loopback" => knob_fx = value()?,
            "--device" if kind == "device" => device = Some(value()?),
            "--output" if kind == "loopback" => output = Some(value()?),
            "--input" if kind == "loopback" => input = Some(value()?),
            "--clicks" if kind == "loopback" => clicks = one("--clicks", &value()?)?,
            "--level-db" if kind == "loopback" => level_db = one("--level-db", &value()?)?,
            other => return Err(format!("bench {kind}: unknown argument: {other}")),
        }
    }
    if let Some(s) = seconds
        && !(s > 0.0 && s.is_finite())
    {
        return Err("--seconds must be above 0".into());
    }
    if blocks.as_ref().is_some_and(|b| b.contains(&0)) {
        return Err("--block must be above 0".into());
    }
    let single = |v: Option<Vec<u32>>, flag: &str| -> Result<Option<u32>, String> {
        match v.as_deref() {
            None => Ok(None),
            Some([x]) => Ok(Some(*x)),
            Some(_) => Err(format!("bench {kind} takes one {flag}")),
        }
    };
    match kind {
        "engine" => {
            if guard {
                return Err(format!("bench engine opens no device; drop {GUARD}"));
            }
            Ok(Bench::Engine {
                rates: rates.unwrap_or_else(|| vec![48_000]),
                blocks: blocks.unwrap_or_else(|| vec![64, 128, 256, 512]),
                seconds: seconds.unwrap_or(10.0),
                knob_fx,
                json,
            })
        }
        "device" | "loopback" if !guard => Err(format!(
            "bench {kind} opens a real audio device{}; it runs only when you are at the \
             machine and pass {GUARD}",
            if kind == "loopback" {
                " and plays clicks through it"
            } else {
                ""
            }
        )),
        "device" if list_only => Ok(Bench::List),
        "device" => Ok(Bench::Device {
            device,
            rate: single(rates, "--rate")?,
            block: single(
                blocks.map(|b| b.into_iter().map(|x| x as u32).collect()),
                "--block",
            )?
            .unwrap_or(256),
            seconds: seconds.unwrap_or(60.0),
            knob_fx,
            json,
        }),
        "loopback" => Ok(Bench::Loopback {
            output,
            input,
            rate: single(rates, "--rate")?,
            block: single(
                blocks.map(|b| b.into_iter().map(|x| x as u32).collect()),
                "--block",
            )?,
            clicks,
            level_db,
            json,
        }),
        other => Err(format!(
            "unknown bench: {other} (engine, device or loopback)"
        )),
    }
}

fn stat(s: &Summary, us: f64) -> String {
    format!("{us:>8.1} {:>6.1}%", s.pct(us))
}

fn summary_json(s: &Summary) -> Value {
    let pair = |us: f64| json!({ "us": us, "pct": s.pct(us) });
    json!({
        "callbacks": s.count,
        "budget_us": s.budget_us,
        "mean": pair(s.mean_us),
        "p50": pair(s.p50_us),
        "p99": pair(s.p99_us),
        "p99_9": pair(s.p999_us),
        "max": pair(s.max_us),
        "over_half_budget": s.over_half,
        "over_budget": s.over_budget,
    })
}

pub fn engine_table(reports: &[EngineReport], seconds: f64, knob_fx: &str) -> String {
    let mut out = format!(
        "engine bench, no device: {seconds} s per row after 1 s untimed, Knob FX {knob_fx} on every \
         pad, Pad FX {LATCHED_PAD_FX:?} latched,\nFlex Beat looping, compressor in, resample feed \
         and MIDI clock on. Times are per device callback (each cell: microseconds, % of the \
         callback's budget).\n\n"
    );
    out.push_str(&format!(
        "{:>6} {:>5} {:>9} {:>16} {:>16} {:>16} {:>16} {:>16} {:>6} {:>6} {:>9} {:>7}\n",
        "rate",
        "block",
        "budget",
        "mean",
        "p50",
        "p99",
        "p99.9",
        "max",
        ">50%",
        ">100%",
        "voices",
        "allocs"
    ));
    for r in reports {
        let s = &r.summary;
        out.push_str(&format!(
            "{:>6} {:>5} {:>9.1} {} {} {} {} {} {:>6} {:>6} {:>4}-{:<4} {:>7}\n",
            r.rate,
            r.block,
            s.budget_us,
            stat(s, s.mean_us),
            stat(s, s.p50_us),
            stat(s, s.p99_us),
            stat(s, s.p999_us),
            stat(s, s.max_us),
            s.over_half,
            s.over_budget,
            r.voices_min,
            r.voices_max,
            r.allocations.map_or("-".to_string(), |a| a.to_string()),
        ));
    }
    out.push_str(
        "\nallocs: - means not counted here; `just bench alloc` counts them in a test build.\n\
         The engine renders 256 frames at a time, so below 256 most callbacks only copy and \
         one in 256/block renders a whole block: p99 and max show that one.\n",
    );
    out
}

pub fn engine_json(reports: &[EngineReport], seconds: f64, knob_fx: &str) -> Value {
    json!({
        "bench": "engine",
        "seconds": seconds,
        "knob_fx": knob_fx,
        "pad_fx_latched": LATCHED_PAD_FX,
        "rows": reports.iter().map(|r| json!({
            "rate": r.rate,
            "block": r.block,
            "time": summary_json(&r.summary),
            "allocations": r.allocations,
            "voices": { "min": r.voices_min, "mean": r.voices_mean, "max": r.voices_max },
            "peak": r.peak,
            "warp_misses": r.warp_misses,
            "dropped_commands": r.dropped_commands,
        })).collect::<Vec<_>>(),
    })
}

pub fn device_text(r: &DeviceReport) -> String {
    let s = &r.summary;
    let i = &r.interval;
    format!(
        "device: {}\n  {} Hz, {} channels, {}; asked {} frames, stream reports {}; callbacks of {} to {} frames\n  \
         callbacks: {} (budget {:.1} us)\n  time in callback  mean {} p50 {} p99 {} p99.9 {} max {}\n  \
         over 50%: {}  over 100%: {}\n  spacing  nominal {:.1} us, mean {:.1}, jitter (sd) {:.1}, p99 {:.1}, max {:.1}; late (>1.5 periods): {}\n  \
         xruns: {}  other stream errors: {}  device lost: {}  unlogged callbacks: {}\n  voices mean {:.1}, max {}\n",
        r.device,
        r.rate,
        r.channels,
        r.format,
        r.requested_block,
        r.stream_buffer
            .map_or("nothing".into(), |b| format!("{b} frames")),
        r.frames_min,
        r.frames_max,
        r.callbacks,
        s.budget_us,
        stat(s, s.mean_us),
        stat(s, s.p50_us),
        stat(s, s.p99_us),
        stat(s, s.p999_us),
        stat(s, s.max_us),
        s.over_half,
        s.over_budget,
        i.nominal_us,
        i.mean_us,
        i.jitter_us,
        i.p99_us,
        i.max_us,
        i.late,
        r.xruns,
        r.other_errors,
        r.lost,
        r.unlogged,
        r.voices_mean,
        r.voices_max,
    )
}

pub fn device_json(r: &DeviceReport) -> Value {
    let i = &r.interval;
    json!({
        "bench": "device",
        "device": r.device,
        "rate": r.rate,
        "channels": r.channels,
        "format": r.format,
        "requested_block": r.requested_block,
        "stream_buffer": r.stream_buffer,
        "callback_frames": { "min": r.frames_min, "max": r.frames_max },
        "time": summary_json(&r.summary),
        "spacing_us": {
            "nominal": i.nominal_us, "mean": i.mean_us, "jitter_sd": i.jitter_us,
            "p99": i.p99_us, "max": i.max_us, "late": i.late,
        },
        "xruns": r.xruns,
        "other_errors": r.other_errors,
        "lost": r.lost,
        "unlogged": r.unlogged,
        "voices": { "mean": r.voices_mean, "max": r.voices_max },
    })
}

fn ms(frames: f64, rate: u32) -> f64 {
    frames * 1000.0 / rate.max(1) as f64
}

pub fn loopback_text(r: &LoopReport) -> String {
    let head = format!(
        "loopback: out {} -> in {} at {} Hz; buffers out {} / in {} (input callbacks of {} frames)\n",
        r.output,
        r.input,
        r.rate,
        r.out_buffer.map_or("?".into(), |b| b.to_string()),
        r.in_buffer.map_or("?".into(), |b| b.to_string()),
        r.in_period,
    );
    let tail = format!(
        "  clicks stamped {} (before the input started: {}); xruns {}; other errors {}; input samples dropped {}\n",
        r.sent, r.blind, r.xruns, r.other_errors, r.dropped
    );
    match &r.result {
        Ok(d) => format!("{head}{}{tail}", detection_text(d, r)),
        Err(e) => format!("{head}  {e}\n{tail}"),
    }
}

fn detection_text(d: &Detection, r: &LoopReport) -> String {
    let app = d.median as f64 + r.in_period as f64;
    format!(
        "  output callback -> input capture: {} frames = {:.2} ms (spread {} to {}, sd {:.1} frames)\n  \
         round trip as the app hears it (adds one input buffer): {:.0} frames = {:.2} ms\n  \
         clicks found {} of {}, outliers {}, missed {}; input channel {}; returned level {:.1} dB, input RMS {:.0} dBFS\n",
        d.median,
        ms(d.median as f64, r.rate),
        d.min,
        d.max,
        d.stdev,
        app,
        ms(app, r.rate),
        d.delays.len(),
        d.expected,
        d.outliers,
        d.missed,
        r.channel + 1,
        d.gain_db,
        d.rms_db,
    )
}

pub fn loopback_json(r: &LoopReport) -> Value {
    let result = match &r.result {
        Ok(d) => json!({
            "found": true,
            "frames": d.median,
            "ms": ms(d.median as f64, r.rate),
            "app_round_trip_frames": d.median + r.in_period as i64,
            "app_round_trip_ms": ms((d.median + r.in_period as i64) as f64, r.rate),
            "min": d.min, "max": d.max, "sd_frames": d.stdev,
            "clicks_found": d.delays.len(), "expected": d.expected,
            "outliers": d.outliers, "missed": d.missed,
            "gain_db": d.gain_db, "rms_db": d.rms_db, "channel": r.channel + 1,
        }),
        Err(e) => json!({ "found": false, "why": e.to_string() }),
    };
    json!({
        "bench": "loopback",
        "output": r.output, "input": r.input, "rate": r.rate,
        "out_buffer": r.out_buffer, "in_buffer": r.in_buffer, "in_period": r.in_period,
        "result": result,
        "stamped": r.sent, "blind": r.blind, "xruns": r.xruns,
        "other_errors": r.other_errors, "dropped": r.dropped,
    })
}

fn print_json(v: &Value) {
    println!(
        "{}",
        serde_json::to_string_pretty(v).unwrap_or_else(|e| e.to_string())
    );
}

fn note(s: &str) {
    eprintln!("{s}");
}

/// Runs a parsed bench; the exit status.
pub fn exec(bench: Bench) -> u8 {
    match bench {
        Bench::Help => {
            println!("{USAGE}");
            0
        }
        Bench::Engine {
            rates,
            blocks,
            seconds,
            knob_fx,
            json,
        } => {
            let mut reports = Vec::new();
            for &rate in &rates {
                for &block in &blocks {
                    if !json {
                        eprintln!("rendering {rate} Hz, {block}-frame callbacks...");
                    }
                    let opts = EngineOpts {
                        rate,
                        block,
                        seconds,
                        warmup_seconds: 1.0,
                        knob_fx: knob_fx.clone(),
                        channels: 2,
                    };
                    match engine::run(&opts, &mut NotCounted) {
                        Ok(r) => reports.push(r),
                        Err(e) => {
                            eprintln!("bench engine: {e}");
                            return 1;
                        }
                    }
                }
            }
            if json {
                print_json(&engine_json(&reports, seconds, &knob_fx));
            } else {
                print!("{}", engine_table(&reports, seconds, &knob_fx));
            }
            0
        }
        Bench::List => match mpc_audio::bench::list_outputs() {
            Ok(list) => {
                for d in list {
                    println!(
                        "{} {}\n    id: {}\n    default {} Hz, {} ch, buffer {}",
                        if d.default { "*" } else { " " },
                        d.label,
                        d.id,
                        d.rate.map_or("?".into(), |r| r.to_string()),
                        d.channels.map_or("?".into(), |c| c.to_string()),
                        d.buffer_range
                            .map_or("range unknown".into(), |(a, b)| format!(
                                "{a} to {b} frames"
                            )),
                    );
                }
                0
            }
            Err(e) => {
                eprintln!("bench device --list: {e}");
                1
            }
        },
        Bench::Device {
            device,
            rate,
            block,
            seconds,
            knob_fx,
            json,
        } => {
            note(&format!(
                "bench device: opening {} for {seconds} s; it plays silence",
                device.as_deref().unwrap_or("the default output")
            ));
            let opts = DeviceOpts {
                device,
                rate,
                block,
                seconds,
                knob_fx,
            };
            match device::run(&opts, &mut |s| note(s)) {
                Ok(r) => {
                    if json {
                        print_json(&device_json(&r));
                    } else {
                        print!("{}", device_text(&r));
                    }
                    0
                }
                Err(e) => {
                    eprintln!("bench device: {e}");
                    1
                }
            }
        }
        Bench::Loopback {
            output,
            input,
            rate,
            block,
            clicks,
            level_db,
            json,
        } => {
            note("bench loopback: plays clicks through the output and records the input");
            let opts = LoopOpts {
                output,
                input,
                rate,
                block,
                clicks,
                level_db,
            };
            match loopback::run(&opts, &mut |s| note(s)) {
                Ok(r) => {
                    if json {
                        print_json(&loopback_json(&r));
                    } else {
                        print!("{}", loopback_text(&r));
                    }
                    u8::from(r.result.is_err())
                }
                Err(e) => {
                    eprintln!("bench loopback: {e}");
                    1
                }
            }
        }
    }
}

/// `mpc-rs bench ...`: refusals and usage errors exit 2 without touching a device.
pub fn run(args: &[String]) -> ExitCode {
    match parse(args) {
        Ok(b) => ExitCode::from(exec(b)),
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
#[path = "bench_tests.rs"]
mod tests;
