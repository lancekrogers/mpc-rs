//! The kernel's multitouch protocol B, turned into contact downs, moves and ups.

use std::time::Duration;

use super::fit::Point;

pub const EV_SYN: u16 = 0x00;
pub const EV_ABS: u16 = 0x03;
pub const SYN_REPORT: u16 = 0;
pub const SYN_DROPPED: u16 = 3;
pub const ABS_MT_SLOT: u16 = 0x2f;
pub const ABS_MT_POSITION_X: u16 = 0x35;
pub const ABS_MT_POSITION_Y: u16 = 0x36;
pub const ABS_MT_TRACKING_ID: u16 = 0x39;
pub const MAX_SLOTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    pub id: u64,
    pub phase: Phase,
    /// 0..1 along each device axis.
    pub pos: Point,
    /// Kernel timestamp of the frame (monotonic clock when the device accepted it).
    pub time: Duration,
}

#[derive(Debug, PartialEq)]
pub enum Fed {
    Nothing,
    Frame(Vec<Contact>),
    /// Events were lost: the caller reads the slot state from the device and calls `resync`.
    Resync,
}

#[derive(Debug, Clone, Copy)]
struct Slot {
    tracking: i32,
    x: i32,
    y: i32,
    moved: bool,
    reported: Option<(i32, u64)>,
}

impl Default for Slot {
    fn default() -> Self {
        Slot {
            tracking: -1,
            x: 0,
            y: 0,
            moved: false,
            reported: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Axis {
    pub min: i32,
    pub max: i32,
}

impl Axis {
    fn norm(self, v: i32) -> f64 {
        let span = f64::from(self.max) - f64::from(self.min);
        if span <= 0.0 {
            0.0
        } else {
            (f64::from(v) - f64::from(self.min)) / span
        }
    }
}

#[derive(Debug)]
pub struct Mt {
    slots: Vec<Slot>,
    current: Option<usize>,
    dropping: bool,
    next_id: u64,
    x: Axis,
    y: Axis,
}

impl Mt {
    pub fn new(slots: usize, x: Axis, y: Axis) -> Self {
        Mt {
            slots: vec![Slot::default(); slots.clamp(1, MAX_SLOTS)],
            current: Some(0),
            dropping: false,
            next_id: 1,
            x,
            y,
        }
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn feed(&mut self, kind: u16, code: u16, value: i32, time: Duration) -> Fed {
        if self.dropping {
            if kind == EV_SYN && code == SYN_REPORT {
                self.dropping = false;
                return Fed::Resync;
            }
            return Fed::Nothing;
        }
        match (kind, code) {
            (EV_SYN, SYN_DROPPED) => self.dropping = true,
            (EV_SYN, SYN_REPORT) => {
                let out = self.report(time);
                if !out.is_empty() {
                    return Fed::Frame(out);
                }
            }
            (EV_ABS, ABS_MT_SLOT) => {
                self.current = usize::try_from(value)
                    .ok()
                    .filter(|&s| s < self.slots.len());
            }
            (EV_ABS, ABS_MT_TRACKING_ID | ABS_MT_POSITION_X | ABS_MT_POSITION_Y) => {
                if let Some(slot) = self.current.and_then(|s| self.slots.get_mut(s)) {
                    match code {
                        ABS_MT_TRACKING_ID => slot.tracking = value,
                        ABS_MT_POSITION_X => {
                            slot.x = value;
                            slot.moved = true;
                        }
                        _ => {
                            slot.y = value;
                            slot.moved = true;
                        }
                    }
                }
            }
            _ => {}
        }
        Fed::Nothing
    }

    /// Takes the device's slot state. With `announce` false the touches already down are
    /// adopted without a down (so a finger resting at start-up never plays); their ups still come.
    pub fn resync(
        &mut self,
        tracking: &[i32],
        xs: &[i32],
        ys: &[i32],
        current: i32,
        time: Duration,
        announce: bool,
    ) -> Vec<Contact> {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            slot.tracking = tracking.get(i).copied().unwrap_or(-1);
            slot.x = xs.get(i).copied().unwrap_or(slot.x);
            slot.y = ys.get(i).copied().unwrap_or(slot.y);
            slot.moved = true;
        }
        self.current = usize::try_from(current)
            .ok()
            .filter(|&s| s < self.slots.len());
        self.dropping = false;
        if announce {
            return self.report(time);
        }
        for slot in &mut self.slots {
            slot.moved = false;
            slot.reported = (slot.tracking >= 0).then(|| {
                self.next_id += 1;
                (slot.tracking, self.next_id - 1)
            });
        }
        Vec::new()
    }

    fn report(&mut self, time: Duration) -> Vec<Contact> {
        let mut out = Vec::new();
        for slot in &mut self.slots {
            let pos = [self.x.norm(slot.x), self.y.norm(slot.y)];
            let contact = |id, phase| Contact {
                id,
                phase,
                pos,
                time,
            };
            match slot.reported {
                Some((t, id)) if t == slot.tracking && slot.moved => {
                    out.push(contact(id, Phase::Move));
                }
                Some((t, _)) if t == slot.tracking => {}
                Some((_, id)) => {
                    out.push(contact(id, Phase::Up));
                    slot.reported = None;
                }
                None => {}
            }
            if slot.reported.is_none() && slot.tracking >= 0 {
                let id = self.next_id;
                self.next_id += 1;
                slot.reported = Some((slot.tracking, id));
                out.push(contact(id, Phase::Down));
            }
            slot.moved = false;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AX: Axis = Axis { min: 0, max: 1000 };
    const T: Duration = Duration::from_millis(5);

    fn run(mt: &mut Mt, evs: &[(u16, u16, i32)]) -> Vec<Fed> {
        evs.iter()
            .map(|&(k, c, v)| mt.feed(k, c, v, T))
            .filter(|f| *f != Fed::Nothing)
            .collect()
    }

    fn frame(f: &Fed) -> Vec<(u64, Phase)> {
        match f {
            Fed::Frame(cs) => cs.iter().map(|c| (c.id, c.phase)).collect(),
            other => panic!("not a frame: {other:?}"),
        }
    }

    const SYN: (u16, u16, i32) = (EV_SYN, SYN_REPORT, 0);

    fn slot(s: i32) -> (u16, u16, i32) {
        (EV_ABS, ABS_MT_SLOT, s)
    }
    fn tid(t: i32) -> (u16, u16, i32) {
        (EV_ABS, ABS_MT_TRACKING_ID, t)
    }
    fn x(v: i32) -> (u16, u16, i32) {
        (EV_ABS, ABS_MT_POSITION_X, v)
    }
    fn y(v: i32) -> (u16, u16, i32) {
        (EV_ABS, ABS_MT_POSITION_Y, v)
    }

    #[test]
    fn four_fingers_down_move_and_lift() {
        let mut mt = Mt::new(10, AX, AX);
        let mut evs = Vec::new();
        for i in 0..4 {
            evs.extend([slot(i), tid(100 + i), x(100 * i), y(500)]);
        }
        evs.push(SYN);
        let out = run(&mut mt, &evs);
        assert_eq!(out.len(), 1);
        assert_eq!(
            frame(&out[0]),
            vec![
                (1, Phase::Down),
                (2, Phase::Down),
                (3, Phase::Down),
                (4, Phase::Down)
            ]
        );
        if let Fed::Frame(cs) = &out[0] {
            assert_eq!(cs[3].pos, [0.3, 0.5]);
            assert_eq!(cs[0].time, T);
        }
        let out = run(
            &mut mt,
            &[slot(2), x(310), SYN, tid(-1), slot(0), tid(-1), SYN],
        );
        assert_eq!(frame(&out[0]), vec![(3, Phase::Move)]);
        assert_eq!(frame(&out[1]), vec![(1, Phase::Up), (3, Phase::Up)]);
    }

    #[test]
    fn a_new_touch_keeps_the_last_coordinate_the_kernel_did_not_repeat() {
        let mut mt = Mt::new(2, AX, AX);
        run(&mut mt, &[tid(1), x(250), y(750), SYN, tid(-1), SYN]);
        let out = run(&mut mt, &[tid(2), x(400), SYN]);
        let Fed::Frame(cs) = &out[0] else { panic!() };
        assert_eq!(cs[0].pos, [0.4, 0.75]);
    }

    #[test]
    fn a_tracking_id_replaced_in_one_frame_is_an_up_then_a_down() {
        let mut mt = Mt::new(2, AX, AX);
        run(&mut mt, &[tid(5), x(1), y(1), SYN]);
        let out = run(&mut mt, &[tid(6), SYN]);
        assert_eq!(frame(&out[0]), vec![(1, Phase::Up), (2, Phase::Down)]);
    }

    #[test]
    fn slots_beyond_the_table_are_ignored() {
        let mut mt = Mt::new(2, AX, AX);
        let out = run(
            &mut mt,
            &[slot(7), tid(9), x(5), SYN, slot(-1), tid(3), SYN],
        );
        assert!(out.is_empty());
    }

    #[test]
    fn dropped_events_are_skipped_until_the_report_then_resynced() {
        let mut mt = Mt::new(4, AX, AX);
        run(
            &mut mt,
            &[slot(0), tid(10), x(1), y(1), slot(1), tid(11), SYN],
        );
        let out = run(
            &mut mt,
            &[(EV_SYN, SYN_DROPPED, 0), slot(0), tid(-1), x(999), SYN],
        );
        assert_eq!(out, vec![Fed::Resync]);
        let cs = mt.resync(
            &[-1, 11, 12, -1],
            &[0, 0, 600, 0],
            &[0, 0, 0, 0],
            2,
            T,
            true,
        );
        let got: Vec<_> = cs.iter().map(|c| (c.id, c.phase)).collect();
        assert_eq!(
            got,
            vec![(1, Phase::Up), (2, Phase::Move), (3, Phase::Down)]
        );
        assert_eq!(cs[2].pos, [0.6, 0.0]);
        let out = run(&mut mt, &[tid(-1), SYN]);
        assert_eq!(frame(&out[0]), vec![(3, Phase::Up)]);
    }

    #[test]
    fn touches_down_at_start_are_adopted_silently_and_still_lift() {
        let mut mt = Mt::new(2, AX, AX);
        assert!(
            mt.resync(&[4, -1], &[10, 0], &[10, 0], 0, T, false)
                .is_empty()
        );
        let out = run(&mut mt, &[tid(-1), SYN]);
        assert_eq!(frame(&out[0]), vec![(1, Phase::Up)]);
    }
}
