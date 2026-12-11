//! Parameter curves shared by the engine and the UI, matching term-mpc's model.

use std::f64::consts::{FRAC_PI_2, SQRT_2};

pub const VOLUME_MIN_DB: f64 = -74.0;
pub const VOLUME_MAX_DB: f64 = 6.0;

/// JavaScript `Math.round`: halves round up.
pub fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

/// Filter cutoff 0..127 to 20 Hz..20 kHz, exponential.
pub fn cutoff_hz(value: f64) -> f64 {
    20.0 * 1000f64.powf(clamp(value, 0.0, 127.0) / 127.0)
}

/// Envelope stage 0..127 to seconds: 0 is instant, 127 is 5 s.
pub fn env_seconds(value: f64) -> f64 {
    let v = clamp(value, 0.0, 127.0);
    if v <= 0.0 {
        0.0
    } else {
        0.001 * 5000f64.powf(v / 127.0)
    }
}

/// Resonance 0..127 to filter Q 0.707..12.
pub fn reso_q(value: f64) -> f64 {
    0.707 * (12.0 / 0.707f64).powf(clamp(value, 0.0, 127.0) / 127.0)
}

/// Offset 0..1 is a fraction of one beat.
pub fn offset_seconds(offset: f64, bpm: f64) -> f64 {
    (clamp(offset, 0.0, 1.0) * 60.0) / bpm.max(1.0)
}

/// Vel Sens 0 always plays full; 127 follows velocity squared: `1 - s(1 - v^2)`.
pub fn velocity_gain(velocity: f64, vel_sens: f64) -> f64 {
    let v = clamp(velocity, 1.0, 127.0) / 127.0;
    let s = clamp(vel_sens, 0.0, 127.0) / 127.0;
    1.0 - s * (1.0 - v * v)
}

pub fn db_to_gain(db: f64) -> f64 {
    if !db.is_finite() || db <= -200.0 {
        0.0
    } else {
        10f64.powf(db / 20.0)
    }
}

/// Clamps a pad or kit volume to -inf or -74..+6 dB.
pub fn clamp_volume_db(db: f64) -> f64 {
    if db == f64::NEG_INFINITY || db < VOLUME_MIN_DB {
        f64::NEG_INFINITY
    } else {
        clamp(db, VOLUME_MIN_DB, VOLUME_MAX_DB)
    }
}

/// Equal-power pan for -50..50, unity at centre: (left, right).
pub fn pan_gains(pan: f64) -> (f64, f64) {
    let a = ((pan + 50.0) / 100.0) * FRAC_PI_2;
    (a.cos() * SQRT_2, a.sin() * SQRT_2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_end_points() {
        assert!((cutoff_hz(0.0) - 20.0).abs() < 1e-9);
        assert!((cutoff_hz(127.0) - 20_000.0).abs() < 1e-6);
        assert_eq!(env_seconds(0.0), 0.0);
        assert!((env_seconds(127.0) - 5.0).abs() < 1e-9);
        assert!((reso_q(127.0) - 12.0).abs() < 1e-9);
        assert_eq!(velocity_gain(1.0, 0.0), 1.0);
        assert!((velocity_gain(64.0, 127.0) - (64.0f64 / 127.0).powi(2)).abs() < 1e-12);
        assert!((offset_seconds(0.5, 120.0) - 0.25).abs() < 1e-12);
        assert_eq!(db_to_gain(f64::NEG_INFINITY), 0.0);
        assert_eq!(clamp_volume_db(-80.0), f64::NEG_INFINITY);
        assert_eq!(clamp_volume_db(9.0), 6.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(0.49999999999999994), 0.0);
        let (l, r) = pan_gains(0.0);
        assert!((l - 1.0).abs() < 1e-12 && (r - 1.0).abs() < 1e-12);
    }
}
