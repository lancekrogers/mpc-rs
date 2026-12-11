use super::*;

/// A parameter the control drives; with `steps` it snaps to that many positions.
struct Param {
    v: f64,
    steps: u32,
}

impl Param {
    fn new(v: f64) -> Param {
        Param { v, steps: 0 }
    }

    fn stepped(v: f64, steps: u32) -> Param {
        Param { v, steps }
    }

    fn apply(&mut self, v: f64) -> f64 {
        self.v = if self.steps > 1 {
            let n = f64::from(self.steps - 1);
            (v * n).round() / n
        } else {
            v
        };
        self.v
    }
}

fn step(t: &mut Takeover, mode: TakeoverMode, to: f64, p: &mut Param) -> bool {
    let param = p.v;
    t.move_to(mode, to, param, |v| p.apply(v))
}

/// Moves the control from `from` to `to` in `n` even steps; the parameter after each.
fn sweep(
    t: &mut Takeover,
    mode: TakeoverMode,
    from: f64,
    to: f64,
    n: u32,
    p: &mut Param,
) -> Vec<f64> {
    (0..=n)
        .map(|i| {
            step(t, mode, from + (to - from) * f64::from(i) / f64::from(n), p);
            p.v
        })
        .collect()
}

/// A control left at `pos` whose parameter then changed to `param` some other way.
fn left_at(pos: f64, param: f64) -> (Takeover, Param) {
    let mut t = Takeover::holding();
    let mut p = Param::new(pos);
    step(&mut t, TakeoverMode::Instant, pos, &mut p);
    p.v = param;
    (t, p)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn the_guide_defaults_are_scaled_for_knobs_and_pickup_for_the_fader() {
    let m = TakeoverModes::default();
    assert_eq!(m.for_control(Control::K1, false), TakeoverMode::Scaled);
    assert_eq!(m.for_control(Control::K3, true), TakeoverMode::Scaled);
    assert_eq!(m.for_control(Control::Fader, false), TakeoverMode::Pickup);
    let m = TakeoverModes {
        params: TakeoverMode::Instant,
        knob_fx: TakeoverMode::Pickup,
        fader: TakeoverMode::Scaled,
    };
    assert_eq!(m.for_control(Control::K2, false), TakeoverMode::Instant);
    assert_eq!(m.for_control(Control::K2, true), TakeoverMode::Pickup);
    assert_eq!(m.for_control(Control::Fader, true), TakeoverMode::Scaled);
}

#[test]
fn names_and_ids_round_trip() {
    for m in TakeoverMode::ALL {
        assert_eq!(TakeoverMode::from_name(m.name()), Some(m));
    }
    assert_eq!(TakeoverMode::from_name("Scaled"), None);
    for c in Control::ALL {
        assert_eq!(Control::from_id(c.id()), Some(c));
    }
    assert_eq!(Control::from_id("k4"), None);
}

#[test]
fn modes_persist_under_the_takeover_key_and_bad_values_fall_back() {
    let mut p = Project::new("t");
    assert_eq!(TakeoverModes::from_project(&p), TakeoverModes::default());
    let set = TakeoverModes {
        params: TakeoverMode::Pickup,
        knob_fx: TakeoverMode::Instant,
        fader: TakeoverMode::Scaled,
    };
    set.store(&mut p);
    let json = p.to_json();
    assert!(
        json.contains(r#""takeover":{"fader":"scaled","params":"pickup","knobFx":"instant"}"#),
        "{json}"
    );
    let at = |k: &str| json.find(&format!("\"{k}\":")).unwrap();
    assert!(at("countIn") < at("takeover") && at("takeover") < at("library"));
    let back = Project::from_json(&json).unwrap();
    assert_eq!(TakeoverModes::from_project(&back), set);

    let odd = json.replace(r#""params":"pickup""#, r#""params":"Pickup""#);
    let odd = odd.replace(r#""fader":"scaled""#, r#""fader":7"#);
    let read = TakeoverModes::from_project(&Project::from_json(&odd).unwrap());
    assert_eq!(read.params, TakeoverMode::Scaled);
    assert_eq!(read.fader, TakeoverMode::Pickup);
    assert_eq!(read.knob_fx, TakeoverMode::Instant);
    let not_obj = json.replace(
        r#"{"fader":"scaled","params":"pickup","knobFx":"instant"}"#,
        "\"x\"",
    );
    let read = TakeoverModes::from_project(&Project::from_json(&not_obj).unwrap());
    assert_eq!(read, TakeoverModes::default());
}

#[test]
fn a_drawn_control_holds_its_parameter_until_first_moved() {
    for mode in TakeoverMode::ALL {
        let mut t = Takeover::holding();
        let mut p = Param::new(0.8);
        assert!(!t.lost(p.v));
        assert_eq!(t.arrow(mode, p.v), None);
        assert!(step(&mut t, mode, 0.3, &mut p), "{mode:?}");
        assert!(close(p.v, 0.3));
    }
}

#[test]
fn instant_jumps_whatever_the_parameter() {
    let (mut t, mut p) = left_at(0.2, 0.9);
    assert!(step(&mut t, TakeoverMode::Instant, 0.25, &mut p));
    assert!(close(p.v, 0.25));
    assert_eq!(t.arrow(TakeoverMode::Instant, 0.9), None);
    let mut t = Takeover::unknown();
    let mut p = Param::new(0.9);
    assert!(step(&mut t, TakeoverMode::Instant, 0.1, &mut p));
    assert!(close(p.v, 0.1));
}

#[test]
fn pickup_waits_then_takes_over_when_crossing_from_below() {
    let (mut t, mut p) = left_at(0.2, 0.6);
    assert_eq!(t.arrow(TakeoverMode::Pickup, p.v), Some(Arrow::Up));
    let seen = sweep(&mut t, TakeoverMode::Pickup, 0.2, 0.55, 7, &mut p);
    assert!(seen.iter().all(|v| close(*v, 0.6)), "{seen:?}");
    assert_eq!(t.arrow(TakeoverMode::Pickup, p.v), Some(Arrow::Up));
    assert!(
        step(&mut t, TakeoverMode::Pickup, 0.7, &mut p),
        "crossed 0.6"
    );
    assert!(close(p.v, 0.7));
    assert_eq!(t.arrow(TakeoverMode::Pickup, p.v), None);
    assert!(
        step(&mut t, TakeoverMode::Pickup, 0.1, &mut p),
        "now it follows"
    );
    assert!(close(p.v, 0.1));
}

#[test]
fn pickup_takes_over_when_crossing_from_above() {
    let (mut t, mut p) = left_at(0.9, 0.3);
    assert_eq!(t.arrow(TakeoverMode::Pickup, p.v), Some(Arrow::Down));
    assert!(
        !step(&mut t, TakeoverMode::Pickup, 0.95, &mut p),
        "wrong way"
    );
    assert!(!step(&mut t, TakeoverMode::Pickup, 0.5, &mut p));
    assert!(close(p.v, 0.3));
    assert!(
        step(&mut t, TakeoverMode::Pickup, 0.15, &mut p),
        "jumped past"
    );
    assert!(close(p.v, 0.15));
}

#[test]
fn pickup_reaches_the_endpoints() {
    let (mut t, mut p) = left_at(0.5, 1.0);
    assert!(!step(&mut t, TakeoverMode::Pickup, 0.9, &mut p));
    assert!(
        step(&mut t, TakeoverMode::Pickup, 1.2, &mut p),
        "clamped to 1"
    );
    assert!(close(p.v, 1.0));
    let (mut t, mut p) = left_at(0.5, 0.0);
    assert!(step(&mut t, TakeoverMode::Pickup, 0.0, &mut p));
    assert!(close(p.v, 0.0));
}

#[test]
fn scaled_moves_with_the_control_and_meets_it_at_the_top() {
    let (mut t, mut p) = left_at(0.2, 0.6);
    assert_eq!(t.arrow(TakeoverMode::Scaled, p.v), Some(Arrow::Up));
    let seen = sweep(&mut t, TakeoverMode::Scaled, 0.2, 1.0, 16, &mut p);
    assert!(seen.windows(2).all(|w| w[1] >= w[0]), "{seen:?}");
    assert!(seen[1] > 0.6 && seen[1] < 0.65, "{seen:?}");
    assert!(close(*seen.last().unwrap(), 1.0));
    assert!(!t.lost(p.v));
    assert_eq!(t.arrow(TakeoverMode::Scaled, p.v), None);
    assert!(step(&mut t, TakeoverMode::Scaled, 0.4, &mut p));
    assert!(close(p.v, 0.4), "synced: it follows one to one");
}

#[test]
fn scaled_turned_down_meets_it_at_the_bottom() {
    let (mut t, mut p) = left_at(0.8, 0.4);
    assert_eq!(t.arrow(TakeoverMode::Scaled, p.v), Some(Arrow::Down));
    let seen = sweep(&mut t, TakeoverMode::Scaled, 0.8, 0.0, 16, &mut p);
    assert!(seen.windows(2).all(|w| w[1] <= w[0]), "{seen:?}");
    assert!(close(seen[8], 0.2), "half the travel left, half the value");
    assert!(close(*seen.last().unwrap(), 0.0));
    assert!(!t.lost(p.v));
}

#[test]
fn scaled_turned_away_still_moves_the_same_way() {
    let (mut t, mut p) = left_at(0.5, 0.2);
    assert!(step(&mut t, TakeoverMode::Scaled, 0.75, &mut p));
    assert!(close(p.v, 0.2 + 0.25 * 0.8 / 0.5), "{}", p.v);
    assert!(t.lost(p.v));
}

#[test]
fn scaled_carries_a_stepped_parameter_past_its_snaps() {
    let mut t = Takeover::holding();
    let mut p = Param::stepped(0.0, 5);
    step(&mut t, TakeoverMode::Instant, 0.0, &mut p);
    p.v = 0.5;
    let seen = sweep(&mut t, TakeoverMode::Scaled, 0.0, 1.0, 40, &mut p);
    assert!(seen.windows(2).all(|w| w[1] >= w[0]), "{seen:?}");
    assert!(seen.contains(&0.75), "{seen:?}");
    assert!(close(*seen.last().unwrap(), 1.0));
}

#[test]
fn a_parameter_changed_mid_gesture_is_lost_and_retaken() {
    let mut t = Takeover::holding();
    let mut p = Param::new(0.0);
    sweep(&mut t, TakeoverMode::Pickup, 0.0, 0.4, 4, &mut p);
    assert!(close(p.v, 0.4));
    p.v = 0.9;
    t.retarget();
    assert!(t.lost(p.v));
    assert!(!step(&mut t, TakeoverMode::Pickup, 0.5, &mut p));
    assert!(close(p.v, 0.9));
    assert!(step(&mut t, TakeoverMode::Pickup, 0.92, &mut p));

    let mut t = Takeover::holding();
    let mut p = Param::new(0.5);
    step(&mut t, TakeoverMode::Pickup, 0.5, &mut p);
    p.v = 0.1;
    assert!(t.lost(p.v), "changed under it without a retarget");
    assert_eq!(t.arrow(TakeoverMode::Pickup, p.v), Some(Arrow::Down));
}

#[test]
fn a_new_parameter_at_the_controls_position_is_held_at_once() {
    let (mut t, mut p) = left_at(0.5, 0.51);
    t.retarget();
    assert!(!t.lost(p.v));
    assert!(step(&mut t, TakeoverMode::Pickup, 0.6, &mut p));
    assert!(close(p.v, 0.6));
}

#[test]
fn an_unknown_control_first_learns_where_it_is() {
    for mode in [TakeoverMode::Pickup, TakeoverMode::Scaled] {
        let mut t = Takeover::unknown();
        let mut p = Param::new(0.5);
        assert_eq!(t.arrow(mode, p.v), None, "no position yet");
        assert!(!step(&mut t, mode, 0.1, &mut p), "{mode:?}");
        assert_eq!(t.position(), Some(0.1));
        assert_eq!(t.arrow(mode, p.v), Some(Arrow::Up));
        let mut t = Takeover::unknown();
        assert!(step(&mut t, mode, 0.51, &mut p), "already there");
        assert!(close(p.v, 0.51));
    }
    let mut t = Takeover::unknown();
    let mut p = Param::new(0.5);
    step(&mut t, TakeoverMode::Scaled, 0.1, &mut p);
    assert!(step(&mut t, TakeoverMode::Scaled, 0.2, &mut p));
    assert!(p.v > 0.5, "{}", p.v);
}

#[test]
fn seven_bit_jumps_still_cross() {
    let (mut t, mut p) = left_at(0.0, 0.5);
    assert!(!step(&mut t, TakeoverMode::Pickup, 40.0 / 127.0, &mut p));
    assert!(step(&mut t, TakeoverMode::Pickup, 90.0 / 127.0, &mut p));
    assert!(close(p.v, 90.0 / 127.0));
}

#[test]
fn the_fader_led_follows_the_value_and_centres_for_pan_and_tune() {
    assert_eq!(fader_led(0.0, false), 0.0);
    assert_eq!(fader_led(0.75, false), 0.75);
    assert_eq!(fader_led(1.5, false), 1.0);
    assert_eq!(fader_led(0.5, true), 1.0);
    assert_eq!(fader_led(0.0, true), 0.0);
    assert_eq!(fader_led(1.0, true), 0.0);
    assert_eq!(fader_led(0.25, true), 0.5);
}

#[test]
fn the_led_stays_still_under_pickup_until_the_fader_arrives() {
    let (mut t, mut p) = left_at(0.1, 0.7);
    let mut leds = Vec::new();
    for i in 1..=10 {
        step(
            &mut t,
            TakeoverMode::Pickup,
            0.1 + 0.08 * f64::from(i),
            &mut p,
        );
        leds.push(fader_led(p.v, false));
    }
    assert!(leds[..6].iter().all(|l| close(*l, 0.7)), "{leds:?}");
    assert!(leds[7] > 0.7 && leds[9] > leds[8], "{leds:?}");
}

#[test]
fn a_bank_routes_modes_and_the_fader_never_shows_an_arrow() {
    let mut b = Takeovers::drawn(TakeoverModes::default());
    let mut v = 0.2;
    assert!(b.move_to(Control::Fader, 0.2, v, false, |x| x));
    assert!(b.move_to(Control::K1, 0.2, v, false, |x| x));
    v = 0.8;
    assert_eq!(b.arrow(Control::Fader, v, false), None);
    assert_eq!(b.arrow(Control::K1, v, false), Some(Arrow::Up));
    assert!(!b.move_to(Control::Fader, 0.3, v, false, |x| x), "pickup");
    assert!(b.move_to(Control::K1, 0.3, v, false, |x| x), "scaled");
    b.modes.knob_fx = TakeoverMode::Instant;
    b.retarget_knobs();
    assert_eq!(b.arrow(Control::K1, v, true), None);
    assert!(b.move_to(Control::K1, 0.35, v, true, |x| {
        v = x;
        x
    }));
    assert!(close(v, 0.35));
    let h = Takeovers::hardware(TakeoverModes::default());
    assert_eq!(h.get(Control::K2).position(), None);
}
