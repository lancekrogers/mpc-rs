/// Port of term-mpc's metronome click: a 30 ms decaying sine synthesised in place, 1760 Hz on
/// the downbeat and 1320 Hz (at 0.7 of the gain) on the other beats.
pub struct Click {
    rate: f64,
    frames: f64,
    pos: i64,
    w: f64,
    gain: f64,
    start_at: i64,
    next_w: f64,
    next_gain: f64,
}

impl Click {
    pub fn new(rate: u32) -> Click {
        let rate = rate.max(1) as f64;
        Click {
            rate,
            frames: crate::params::js_round(0.03 * rate),
            pos: -1,
            w: 0.0,
            gain: 0.0,
            start_at: -1,
            next_w: 0.0,
            next_gain: 0.0,
        }
    }

    /// A click from `offset` frames into the next `render`.
    pub fn start(&mut self, offset: usize, accent: bool, gain: f64) {
        self.start_at = offset as i64;
        let hz = if accent { 1760.0 } else { 1320.0 };
        self.next_w = (2.0 * std::f64::consts::PI * hz) / self.rate;
        self.next_gain = gain * if accent { 1.0 } else { 0.7 };
    }

    /// Adds the click to `l` and `r`, scaled by `master`.
    pub fn render(&mut self, l: &mut [f32], r: &mut [f32], master: f64) {
        if self.pos < 0 && self.start_at < 0 {
            return;
        }
        let n = l.len().min(r.len());
        for i in 0..n {
            if i as i64 == self.start_at {
                self.pos = 0;
                self.w = self.next_w;
                self.gain = self.next_gain;
                self.start_at = -1;
            }
            if self.pos < 0 {
                continue;
            }
            let p = self.pos as f64;
            let env = (-6.0 * p / self.frames).exp();
            let v = self.gain * master * env * (self.w * p).sin();
            l[i] = (l[i] as f64 + v) as f32;
            r[i] = (r[i] as f64 + v) as f32;
            self.pos += 1;
            if self.pos as f64 >= self.frames {
                self.pos = -1;
            }
        }
        if self.start_at >= n as i64 {
            self.start_at -= n as i64;
        }
    }
}
