//! Effects: Pad FX (hold a pad, K1-K3 its parameters, B1 latch), Flex Beat (pads pick the
//! effect, K1 mode, K3 mix, B3 quantize), KNOB FX (engages the loaded effect; while it is on
//! K1-K3 and SHIFT+K1-K3 edit it on every screen), FX SELECT (the list, the feeding pads, B2 all
//! pads, B3 bypass) and the Compressor.

use std::collections::BTreeSet;

use mpc_audio::Command;
use mpc_core::PADS;
use mpc_core::fx::FxCommand;
use mpc_core::fx::compressor::{CompressorPatch, compressor_spec};
use mpc_core::fx::flex_beat::{FlexMode, flex_pads};
use mpc_core::fx::knob::specs::knob_fx_specs;
use mpc_core::fx::knob::{KnobFx, knob_fx_names};
use mpc_core::fx::pad_specs::pad_fx_specs;
use mpc_core::fx::params::{EffectSpec, format_param};

use super::EngineModel;
use super::screen::{Button, Knob, PadUse, Screen};
use crate::panel::data::{List, ScreenData, Value};
use crate::panel::model::{Line, PadLook, Span, Tone};

const STEP: f64 = 0.01;

#[derive(Debug, Default)]
pub struct FxUi {
    /// The Pad FX whose parameters K1-K3 edit.
    pub pad_sel: usize,
    pub held: BTreeSet<usize>,
    pub flex_pad: usize,
    /// FX SELECT's highlight.
    pub at: usize,
}

fn knob_of(spec: &EffectSpec, index: usize, norm: f64, all: Option<&[f64]>) -> Option<Knob> {
    let p = spec.params.get(index)?.as_ref()?;
    Some(Knob::new(p.label, format_param(p, norm, all), norm))
}

fn slot(k: usize, shift: bool) -> usize {
    k + if shift { 3 } else { 0 }
}

// ---- Knob FX ----

pub fn knob_fx_on(m: &EngineModel) -> bool {
    m.session.fx.knob_fx.on
}

fn knob_spec(m: &EngineModel) -> Option<EffectSpec> {
    let kind = &m.session.fx.knob_fx.kind;
    knob_fx_specs()
        .into_iter()
        .find(|s| s.name == kind.as_str())
}

/// K1-K3 while Knob FX is engaged.
pub fn knob_fx_knob(m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
    let spec = knob_spec(m)?;
    let params = &m.session.fx.knob_fx.params;
    let i = slot(k, shift);
    knob_of(&spec, i, *params.get(i)?, Some(params))
}

pub fn knob_fx_turn(m: &mut EngineModel, k: usize, dir: i32, shift: bool) -> bool {
    let i = slot(k, shift);
    if knob_fx_knob(m, k, shift).is_none() {
        return false;
    }
    let v = (m.session.fx.knob_fx.params[i] + dir as f64 * STEP).clamp(0.0, 1.0);
    m.send([Command::Fx(FxCommand::KnobFxParam { index: i, value: v })]);
    true
}

pub fn knob_fx_set(m: &mut EngineModel, k: usize, v: f64, shift: bool) -> bool {
    if knob_fx_knob(m, k, shift).is_none() {
        return false;
    }
    let index = slot(k, shift);
    m.send([Command::Fx(FxCommand::KnobFxParam {
        index,
        value: v.clamp(0.0, 1.0),
    })]);
    true
}

/// KNOB FX: engages or disengages the loaded effect and says its name.
pub fn knob_fx_button(m: &mut EngineModel) {
    let on = !knob_fx_on(m);
    m.send([Command::Fx(FxCommand::KnobFxOn(on))]);
    let kind = m.session.fx.knob_fx.kind.clone();
    m.say(if on {
        format!("KNOB FX {kind} on: K1-K3 edit it")
    } else {
        format!("KNOB FX {kind} off")
    });
}

fn load_knob_fx(m: &mut EngineModel, name: &str) {
    let k = &m.session.fx.knob_fx;
    let Some(fx) = KnobFx::loaded(m.rate as f64, name, k.on, k.bypass) else {
        m.say(format!("{name}: not an effect"));
        return;
    };
    m.session.fx.set_knob_type(name);
    m.session.dirty = true;
    m.send([Command::KnobFx(Box::new(fx))]);
    m.say(format!("KNOB FX {name} loaded"));
}

/// Every effect setting sent to the engine, after a project was opened.
pub fn sync_all(m: &mut EngineModel) {
    let fx = m.session.fx.clone();
    let mut cmds = Vec::new();
    for (pad, row) in fx.pad_fx.params.iter().enumerate() {
        for (index, &value) in row.iter().enumerate() {
            cmds.push(FxCommand::PadFxParam { pad, index, value });
        }
    }
    cmds.push(FxCommand::PadFxLatch(fx.pad_fx.latch));
    cmds.push(FxCommand::KnobFxAll(false));
    for (pad, on) in fx.knob_fx.pads.iter().enumerate() {
        if *on {
            cmds.push(FxCommand::KnobFxPad {
                pad,
                on: Some(true),
            });
        }
    }
    cmds.push(FxCommand::FlexMode(fx.flex_beat.mode));
    cmds.push(FxCommand::FlexQuantize(fx.flex_beat.quantize));
    cmds.push(FxCommand::FlexMix(fx.flex_beat.mix));
    let c = fx.compressor;
    cmds.push(FxCommand::Compressor(CompressorPatch {
        bypass: Some(c.bypass),
        color: Some(c.color),
        attack: Some(c.attack),
        release: Some(c.release),
        amount: Some(c.amount),
        in_boost: Some(c.in_boost),
    }));
    let mut out: Vec<Command> = cmds.into_iter().map(Command::Fx).collect();
    if let Some(k) = KnobFx::loaded(
        m.rate as f64,
        &fx.knob_fx.kind,
        fx.knob_fx.on,
        fx.knob_fx.bypass,
    ) {
        out.push(Command::KnobFx(Box::new(k)));
    }
    out.extend(
        fx.knob_fx
            .params
            .iter()
            .enumerate()
            .map(|(index, &value)| Command::Fx(FxCommand::KnobFxParam { index, value })),
    );
    m.backlog.extend(out);
}

fn values(spec: &EffectSpec, params: &[f64], selected: Option<usize>) -> Vec<Value> {
    (0..6)
        .filter_map(|i| {
            let knob = knob_of(spec, i, *params.get(i)?, Some(params))?;
            Some(Value {
                label: knob.label,
                display: knob.display,
                meter: knob.meter,
                selected: selected == Some(i),
                shift: i >= 3,
            })
        })
        .collect()
}

fn value_lines(spec: &EffectSpec, params: &[f64], out: &mut Vec<Line>) {
    for v in values(spec, params, None) {
        out.push(Line(vec![
            Span::new(
                format!("  {}{:<12}", if v.shift { "^" } else { " " }, v.label),
                Tone::Dim,
            ),
            Span::new(v.display, Tone::Text).bold(),
        ]));
    }
}

// ---- Pad FX ----

pub struct PadFxScreen;
pub static PAD_FX: PadFxScreen = PadFxScreen;

fn pad_spec(i: usize) -> EffectSpec {
    pad_fx_specs().swap_remove(i.min(15))
}

impl Screen for PadFxScreen {
    fn title(&self, m: &EngineModel) -> String {
        let i = m.ui.fx.pad_sel;
        format!("PAD FX  {:02} {}", i + 1, pad_spec(i).name)
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let i = m.ui.fx.pad_sel;
        let latch = m.session.fx.pad_fx.latch;
        out.push(Line(vec![Span::new(
            format!(
                "hold a pad: its effect until let go{}",
                if latch {
                    " (LATCH: tap to release)"
                } else {
                    ""
                }
            ),
            Tone::Dim,
        )]));
        out.push(Line::default());
        let params = m.session.fx.pad_fx.params[i];
        value_lines(&pad_spec(i), &params, out);
        let held: Vec<String> =
            m.ui.fx
                .held
                .iter()
                .map(|p| pad_spec(*p).name.to_string())
                .collect();
        out.push(Line::default());
        out.push(Line::plain(if held.is_empty() {
            "engaged: none".to_string()
        } else {
            format!("engaged: {}", held.join(", "))
        }));
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        if shift {
            return None;
        }
        let params = m.session.fx.pad_fx.params[m.ui.fx.pad_sel];
        knob_of(&pad_spec(m.ui.fx.pad_sel), k, params[k], Some(&params))
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, _shift: bool) {
        let pad = m.ui.fx.pad_sel;
        let v = (m.session.fx.pad_fx.params[pad][k] + dir as f64 * STEP).clamp(0.0, 1.0);
        m.send([Command::Fx(FxCommand::PadFxParam {
            pad,
            index: k,
            value: v,
        })]);
    }

    fn set_knob(&self, m: &mut EngineModel, k: usize, v: f64, _shift: bool) -> bool {
        let pad = m.ui.fx.pad_sel;
        m.send([Command::Fx(FxCommand::PadFxParam {
            pad,
            index: k,
            value: v.clamp(0.0, 1.0),
        })]);
        true
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        (b == 0).then(|| Button::new("LATCH", m.session.fx.pad_fx.latch))
    }

    fn press(&self, m: &mut EngineModel, _b: usize, _shift: bool) {
        let on = !m.session.fx.pad_fx.latch;
        m.send([Command::Fx(FxCommand::PadFxLatch(on))]);
        if !on {
            m.ui.fx.held.clear();
        }
        m.say(if on {
            "Pad FX latch on"
        } else {
            "Pad FX latch off"
        });
    }

    fn pad(&self, m: &mut EngineModel, local: usize, velocity: u8) -> PadUse {
        m.ui.fx.pad_sel = local;
        if m.session.fx.pad_fx.latch && m.ui.fx.held.remove(&local) {
            m.send([Command::Fx(FxCommand::PadFxUnlatch { pad: local })]);
            m.say(format!("{} released", pad_spec(local).name));
            return PadUse::Used;
        }
        m.ui.fx.held.insert(local);
        m.send([Command::Fx(FxCommand::PadFxDown {
            pad: local,
            pressure: velocity as f64 / 127.0,
        })]);
        m.say(format!("{} on", pad_spec(local).name));
        PadUse::Held
    }

    fn pad_up(&self, m: &mut EngineModel, pad: usize) {
        let local = pad % PADS;
        if m.session.fx.pad_fx.latch {
            return;
        }
        m.ui.fx.held.remove(&local);
        m.send([Command::Fx(FxCommand::PadFxUp { pad: local })]);
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        let on = m.ui.fx.held.contains(&local);
        Some(PadLook {
            name: pad_spec(local).name.to_string(),
            color: Tone::Orange,
            lit: true,
            flash: if on { 0.9 } else { 0.0 },
            selected: local == m.ui.fx.pad_sel,
            muted: false,
            tags: String::new(),
        })
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        let i = m.ui.fx.pad_sel;
        ScreenData {
            page: pad_spec(i).name.into(),
            values: values(&pad_spec(i), &m.session.fx.pad_fx.params[i], None),
            ..ScreenData::default()
        }
    }

    fn leave(&self, m: &mut EngineModel) {
        if !m.session.fx.pad_fx.latch {
            let held: Vec<usize> = std::mem::take(&mut m.ui.fx.held).into_iter().collect();
            m.send(
                held.into_iter()
                    .map(|pad| Command::Fx(FxCommand::PadFxUp { pad })),
            );
        }
    }
}

// ---- Flex Beat ----

pub struct FlexScreen;
pub static FLEX_BEAT: FlexScreen = FlexScreen;

fn flex_mode_knob(m: &EngineModel) -> Knob {
    let lp = m.session.fx.flex_beat.mode == FlexMode::Loop;
    Knob::new(
        "MODE",
        if lp { "Loop" } else { "One Shot" },
        if lp { 1.0 } else { 0.0 },
    )
}

impl Screen for FlexScreen {
    fn title(&self, m: &EngineModel) -> String {
        format!("FLEX BEAT  {}", flex_pads()[m.ui.fx.flex_pad])
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let f = &m.session.fx.flex_beat;
        out.push(Line(vec![Span::new(
            "pads pick a time effect on the whole mix; pad 1 is Empty",
            Tone::Dim,
        )]));
        out.push(Line::default());
        out.push(Line::plain(format!(
            "MODE {}   MIX {:.0}%   QUANTIZE {}",
            flex_mode_knob(m).display,
            f.mix * 100.0,
            if f.quantize { "on (1/16)" } else { "off" }
        )));
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        match (k, shift) {
            (0, false) => Some(flex_mode_knob(m)),
            (2, false) => {
                let mix = m.session.fx.flex_beat.mix;
                Some(Knob::new("MIX", format!("{:.0}%", mix * 100.0), mix))
            }
            _ => None,
        }
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, _shift: bool) {
        let cmd = if k == 0 {
            FxCommand::FlexMode(if dir > 0 {
                FlexMode::Loop
            } else {
                FlexMode::OneShot
            })
        } else {
            FxCommand::FlexMix((m.session.fx.flex_beat.mix + dir as f64 * STEP).clamp(0.0, 1.0))
        };
        m.send([Command::Fx(cmd)]);
    }

    fn set_knob(&self, m: &mut EngineModel, k: usize, v: f64, _shift: bool) -> bool {
        if k != 2 {
            return false;
        }
        m.send([Command::Fx(FxCommand::FlexMix(v.clamp(0.0, 1.0)))]);
        true
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        (b == 2).then(|| Button::new("QUANTIZE", m.session.fx.flex_beat.quantize))
    }

    fn press(&self, m: &mut EngineModel, _b: usize, _shift: bool) {
        let on = !m.session.fx.flex_beat.quantize;
        m.send([Command::Fx(FxCommand::FlexQuantize(on))]);
        m.say(format!(
            "Flex Beat quantize {}",
            if on { "on" } else { "off" }
        ));
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _v: u8) -> PadUse {
        m.ui.fx.flex_pad = local;
        m.send([Command::Fx(FxCommand::FlexPad(local))]);
        m.say(format!("Flex Beat: {}", flex_pads()[local]));
        PadUse::Used
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        Some(PadLook {
            name: flex_pads()[local].to_string(),
            color: Tone::Orange,
            lit: true,
            flash: if local == m.ui.fx.flex_pad && local > 0 {
                0.8
            } else {
                0.0
            },
            selected: local == m.ui.fx.flex_pad,
            muted: false,
            tags: String::new(),
        })
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.fx.flex_pad = 0;
        m.send([Command::Fx(FxCommand::FlexPad(0))]);
    }
}

// ---- FX SELECT ----

pub struct FxSelectScreen;
pub static FX_SELECT: FxSelectScreen = FxSelectScreen;

impl Screen for FxSelectScreen {
    fn title(&self, m: &EngineModel) -> String {
        let k = &m.session.fx.knob_fx;
        format!("FX SELECT  {}{}", k.kind, if k.on { " (on)" } else { "" })
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let names = knob_fx_names();
        let at = m.ui.fx.at.min(names.len() - 1);
        let first = at.saturating_sub(3);
        for (i, name) in names.iter().enumerate().skip(first).take(7) {
            let loaded = *name == m.session.fx.knob_fx.kind;
            let text = super::view::fit(&format!("{} {name}", if loaded { "*" } else { " " }), 22);
            let span = Span::new(text, Tone::Text);
            out.push(Line(vec![if i == at { span.on(Tone::Cyan) } else { span }]));
        }
        let fed = m.session.fx.knob_fx.pads.iter().filter(|p| **p).count();
        out.push(Line(vec![Span::new(
            format!("push loads; pads feed it ({fed} on)"),
            Tone::Dim,
        )]));
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        let k = &m.session.fx.knob_fx;
        match b {
            1 => Some(Button::new("ALL PADS", k.pads.iter().all(|p| *p))),
            2 => Some(Button::new("BYPASS", k.bypass)),
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        if b == 1 {
            m.send([Command::Fx(FxCommand::KnobFxAll(true))]);
            m.say("Knob FX: every pad feeds it");
        } else {
            let on = !m.session.fx.knob_fx.bypass;
            m.send([Command::Fx(FxCommand::KnobFxBypass(on))]);
            m.say(if on {
                "Knob FX bypassed"
            } else {
                "Knob FX engaged"
            });
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("effect")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let n = knob_fx_names().len() as i32;
        m.ui.fx.at = (m.ui.fx.at as i32 + dir).clamp(0, n - 1) as usize;
        let name = knob_fx_names()[m.ui.fx.at];
        m.say(format!("{name}: push loads it"));
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        let name = knob_fx_names()[m.ui.fx.at];
        load_knob_fx(m, name);
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        self.turn_encoder(m, dir, false);
        true
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _v: u8) -> PadUse {
        let pad = m.bank * PADS + local;
        m.send([Command::Fx(FxCommand::KnobFxPad { pad, on: None })]);
        let on = m.session.fx.knob_fx.pads[pad];
        m.say(format!(
            "pad {} {} Knob FX",
            m.pad_label(pad),
            if on { "feeds" } else { "skips" }
        ));
        PadUse::Used
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        let pad = m.bank * PADS + local;
        let on = m.session.fx.knob_fx.pads[pad];
        Some(PadLook {
            name: m.sample_name(pad).unwrap_or("").to_string(),
            color: if on { Tone::Green } else { Tone::Faint },
            lit: on,
            flash: 0.0,
            selected: false,
            muted: false,
            tags: String::new(),
        })
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        let names = knob_fx_names();
        let spec = knob_spec(m);
        ScreenData {
            page: m.session.fx.knob_fx.kind.clone(),
            list: Some(List {
                title: "FX SELECT".into(),
                rows: names.iter().map(|n| n.to_string()).collect(),
                selected: Some(m.ui.fx.at),
                marked: names
                    .iter()
                    .position(|n| *n == m.session.fx.knob_fx.kind)
                    .into_iter()
                    .collect(),
            }),
            values: spec
                .map(|s| values(&s, &m.session.fx.knob_fx.params, None))
                .unwrap_or_default(),
            ..ScreenData::default()
        }
    }

    fn enter(&self, m: &mut EngineModel) {
        let kind = m.session.fx.knob_fx.kind.clone();
        m.ui.fx.at = knob_fx_names().iter().position(|n| *n == kind).unwrap_or(0);
    }
}

// ---- Compressor ----

pub struct CompScreen;
pub static COMPRESSOR: CompScreen = CompScreen;

fn comp_params(m: &EngineModel) -> [f64; 6] {
    let c = &m.session.fx.compressor;
    [c.attack, c.release, c.amount, 0.0, 0.0, c.in_boost]
}

fn comp_patch(index: usize, v: f64) -> CompressorPatch {
    let mut p = CompressorPatch::default();
    match index {
        0 => p.attack = Some(v),
        1 => p.release = Some(v),
        2 => p.amount = Some(v),
        _ => p.in_boost = Some(v),
    }
    p
}

impl Screen for CompScreen {
    fn title(&self, m: &EngineModel) -> String {
        format!(
            "COMPRESSOR{}",
            if m.session.fx.compressor.bypass {
                "  (bypassed)"
            } else {
                ""
            }
        )
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let c = &m.session.fx.compressor;
        out.push(Line::plain(format!(
            "COLOR {}   make-up gain automatic",
            if c.color { "on" } else { "off" }
        )));
        out.push(Line::default());
        value_lines(&compressor_spec(), &comp_params(m), out);
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        let i = slot(k, shift);
        let p = comp_params(m);
        knob_of(&compressor_spec(), i, p[i], Some(&p))
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, shift: bool) {
        let i = slot(k, shift);
        let v = (comp_params(m)[i] + dir as f64 * STEP).clamp(0.0, 1.0);
        m.send([Command::Fx(FxCommand::Compressor(comp_patch(i, v)))]);
    }

    fn set_knob(&self, m: &mut EngineModel, k: usize, v: f64, shift: bool) -> bool {
        let i = slot(k, shift);
        m.send([Command::Fx(FxCommand::Compressor(comp_patch(
            i,
            v.clamp(0.0, 1.0),
        )))]);
        true
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        let c = &m.session.fx.compressor;
        match b {
            0 => Some(Button::new("COLOR", c.color)),
            2 => Some(Button::new(
                if c.bypass { "ENGAGE" } else { "BYPASS" },
                !c.bypass,
            )),
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        let c = m.session.fx.compressor;
        let patch = if b == 0 {
            CompressorPatch {
                color: Some(!c.color),
                ..CompressorPatch::default()
            }
        } else {
            CompressorPatch {
                bypass: Some(!c.bypass),
                ..CompressorPatch::default()
            }
        };
        m.send([Command::Fx(FxCommand::Compressor(patch))]);
        let c = m.session.fx.compressor;
        m.say(format!(
            "compressor {}, color {}",
            if c.bypass { "bypassed" } else { "engaged" },
            if c.color { "on" } else { "off" }
        ));
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        ScreenData {
            page: "COMPRESSOR".into(),
            values: values(&compressor_spec(), &comp_params(m), None),
            ..ScreenData::default()
        }
    }
}
