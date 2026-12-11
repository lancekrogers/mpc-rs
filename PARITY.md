# Device parity

How mpc-rs measures up to the device as its user guide (v1.3.0) describes it. The rows start from term-mpc's `PARITY.md`, with the same IDs and guide pages, so the two tables line up; rows that table omits were added from the guide. The goal is the device, not term-mpc: where term-mpc had to compromise for a terminal, this table says what the desktop app should do instead.

## Status values

- **done**: works end to end in the app as the guide describes.
- **engine only**: implemented and tested in `mpc-core` or `mpc-audio`, but nothing in the app's UI reaches it yet. A behaviour that plays correctly when a project file sets it, but that no control can set, is engine only.
- **UI only**: drawn in the panel but not connected to the engine.
- **approximated**: differs from the guide; the note says how. Used when the implemented behaviour itself differs, even if it is engine only; the note then says so.
- **missing**: not built anywhere.
- **needs hardware**: impossible without physical hardware the app does not have.

One status per row. When a row has both an engine part and a drawn control, it is engine only and the note mentions the panel. A Features row with several functions takes the status of its primary function; the note covers the rest.

## What was read

- The guide, v1.3.0, front to back. Every cited page was checked against the guide's text; the Device column of the differences section and every added row come from the guide itself.
- `main` at `793dc8c`, with chop, direct touch, MIDI input, capture, the panel, effects and song/export merged. The panel runs behind `--panel` over its demo model; it is not connected to the engine.
- Tests and fixture cases are cited by name from the code. They were not run for this table. Fixture sets: `fixtures/golden` (pad playback), `fixtures/sessions` (sequencer), `fixtures/seqedit.json`, `fixtures/projects`, `fixtures/golden-chop`, `fixtures/golden-fx`, `fixtures/golden-song`. All are term-mpc renders; they prove parity with term-mpc, not with the device.
- Nothing was checked on a real device except this: on one Linux touchscreen laptop, pads play with two fingers at once and feel immediate. Latency was not measured. No effect, take or sequence has been checked by ear. The done rows for the sequencer and transport rest on tests; the transport bar has not been tried on a device.

## Count

| Status | term-mpc's rows | Rows added from the guide | Features chapter rows |
| --- | --- | --- | --- |
| done | 12 | 4 | 3 |
| engine only | 143 | 7 | 22 |
| UI only | 7 | 4 | 11 |
| approximated | 20 | 14 | 9 |
| missing | 51 | 24 | 6 |
| needs hardware | 0 | 5 | 1 |
| **total** | **233** | **58** | **52** |

The Features rows are counted one per table row (term-mpc counts some of them differently).

## Features chapter, control by control (guide pp.15-23)

| ID | # | Control | Primary function | SHIFT function | Status | Where | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| F1 | 1 | POWER | power on/off | — | **approximated** | window close (main) | the app starts and quits; there is no power control in the panel's model yet (the panel has a quit action) |
| F2 | 2 | USB-C | power, audio/MIDI, files | — | **approximated** | OS audio and MIDI devices, files on disk | audio through cpal, MIDI input through midir; no USB device mode, no power or charging (H2-H4) |
| F3 | 3 | REC GAIN | analogue input level of the rear inputs | — | **missing** | — | no input gain stage, analogue or digital |
| F4 | 4 | AUDIO IN | line/mic input | — | **engine only** | mpc-audio `input` (main) | the computer's inputs, chosen with `--input` |
| F5 | 5 | AUDIO OUT | output | — | **approximated** | mpc-audio `output` (main) | plays through the default output device only; no output picker; heard on one Linux laptop |
| F6-9 | 6-9 | MIDI IN/OUT, SYNC OUT, PHONES, microSD | — | — | **missing** | MIDI IN: mpc-audio `midi` (main) | MIDI IN plays and records pads (notes only; M rows); MIDI OUT and SYNC OUT do not exist; PHONES is the computer's output; folders stand in for the card |
| F10 | 10 | Display | menus and parameters | — | **UI only** | panel `display` (main, `--panel`) | a 48x12 character grid over demo text; the device has a full-colour LCD with high-resolution waveform editing (p.64) |
| F11-12 | 11-12 | Battery, Charging icons | — | — | **needs hardware** | — | the app has no battery of its own (H7, H8) |
| F13 | 13 | MAIN VOLUME | output level | — | **engine only** | mpc-core `Mixer::set_main_volume` (main); knob in the panel | golden `main_volume_half`; not reachable on main |
| F14 | 14 | Meters | output level; input level while recording | — | **UI only** | panel meters (main) | demo levels; the engine reports no peaks |
| F15-16 | 15-16 | Speaker, Microphone | — | — | **approximated** | OS devices | the computer's speaker is the default output; its microphone is an input for sampling (no screen yet) |
| F17 | 17 | SHIFT | hold for secondary functions | — | **UI only** | panel (main) | SHIFT is a sticky toggle in the demo; the panel input does report holds |
| F18 | 18 | ENCODER | navigate, adjust, push | — | **UI only** | panel (main) | drag turns, touch pushes; drives the demo only |
| F19 | 19 | -/+ | decrease/increase, list down/up | UNDO / REDO | **UI only** | panel (main) | main has separate UNDO/REDO buttons |
| F20 | 20 | B1-B3 | page and function buttons | per screen | **UI only** | panel (main) | demo tabs only |
| F21 | 21 | K1-K3 | parameters; arrows toward the value | per screen | **UI only** | panel (main) | relative steps by drag or wheel; no takeover |
| F22 | 22 | FADER | pad volume by default; Step Edit timing | (PAD 9 picks the target) | **UI only** | panel (main) | drag sets an absolute position; no target menu |
| F23 | 23 | ERASE | erase sample / events / sequence / automation | COPY | **approximated** | mpc-app `transport` (main) | held ERASE + pad erases events (S30, S31); erasing a sample, sequence or automation and COPY are missing |
| F24 | 24 | NOTE REPEAT | repeat at the division, B1-B3 division, hold | TRIPLET | **engine only** | mpc-core `Seq::note_repeat` (main) | S35-S39 |
| F25 | 25 | PAD BANK | next bank; hold + pad 1-8 jumps | previous bank | **engine only** | mpc-core `kit` (main) | P1-P3 |
| F26 | 26 | SAMPLE SELECT | browser | SAVE SAMPLE | **missing** | — | no browser; SAVE SAMPLE exists in the engine (J16) |
| F27 | 27 | TAP TEMPO | tap a tempo; hold + ENCODER | METRO | **done** | mpc-app `transport` (main) | TAP button and `t`; METRO is its own button (S26); hold + ENCODER missing (S29) |
| F28 | 28 | PADS | velocity-sensitive pads with aftertouch | functions under each pad (below) | **approximated** | mpc-app `input`, `layout` (main); `touch` (main); MIDI (main) | velocity from where the finger lands (top = loud), keys 100, MIDI note velocity; no pressure or aftertouch; two fingers verified on one Linux laptop, more through the direct evdev path on Linux (unverified) |
| F29 | 29 | SAMPLE | Sample Mode; hold + pad selects | INPUT CONFIG | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | P4-P21; hold + pad (P57) and INPUT CONFIG (R16-R19) missing |
| F30 | 30 | SEQ | Sequence Mode | STEP EDIT | **engine only** | mpc-core `seq` (main) | Sequence Mode screen missing; STEP EDIT missing (S52-S59) |
| F31 | 31 | PAD FX | Pad FX | FLEX BEAT | **engine only** | mpc-core `fx` (main) | E1-E12 |
| F32 | 32 | KNOB FX | Knob FX on/off | FX SELECT | **engine only** | mpc-core `fx::knob` (main) | E13-E21 |
| F33 | 33 | CHOP | Chop | NOTE ON | **engine only** | mpc-core `chop` (main) | C1-C23; NOTE ON toggle P30 |
| F34 | 34 | LOOP | loop | REVERSE | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | P31-P35 |
| F35 | 35 | MUTE | mute mode; hold | UNMUTE ALL | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | P46-P50 |
| F36 | 36 | 16 LEVELS | 16 Levels | TYPE | **engine only** | mpc-core `levels` (main) | P51-P55 |
| F37 | 37 | SAMPLE RECORD | Sample Record | RECALL | **engine only** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main) | R1-R15; RECALL missing (R13) |
| F38 | 38 | SEQ RECORD | Sequence Record | RECALL | **done** | mpc-app `transport` (main), mpc-core `seq` (main) | S17-S22; RECALL is keyboard only (S60) |
| F39 | 39 | PLAY | play from the start | CONTINUE | **approximated** | mpc-app `transport` (main) | the PLAY button plays from the start when stopped and stops when playing; CONTINUE is keyboard only (S25) |
| F40 | 40 | STOP | stop; double-press stops all audio | — | **done** | mpc-app `transport` (main) | S23, S24 |
| FP1 | PAD 1 | — | — | FULL LEVEL | **engine only** | mpc-core `mixer/hits` (main) | P56 |
| FP2/3 | PAD 2 / 3 | — | — | HALF SEQ / DOUBLE SEQ | **missing** | — | S40, S41 |
| FP4 | PAD 4 | — | — | COUNT-IN | **approximated** | mpc-app `transport` (main) | COUNT button (S27) |
| FP5 | PAD 5 | — | — | COMPRESSOR | **engine only** | mpc-core `fx::compressor` (main) | E22-E29 |
| FP6/7 | PAD 6 / 7 | — | — | HALF SPEED / DOUBLE SPEED | **missing** | — | S42, S43 |
| FP8 | PAD 8 | — | — | MIDI CONFIG | **engine only** | mpc-core `midi` (main) | J17 |
| FP9 | PAD 9 | — | — | FADER | **missing** | — | P61-P63 |
| FP10 | PAD 10 | — | — | REC QUANTIZE | **engine only** | mpc-core `seq` (main) | S14 |
| FP11 | PAD 11 | — | — | RESAMPLE | **engine only** | mpc-core `export::resample` (main) | R15 |
| FP12 | PAD 12 | — | — | SONG | **engine only** | mpc-core `song`, `seq/song`; mpc-audio `Command::PlaySong` (main) | G1-G13 |
| FP13 | PAD 13 | — | — | TRIM SAMPLE | **engine only** | mpc-core `sample_edit` (main) | P60 |
| FP14 | PAD 14 | — | — | TIME CORRECT | **engine only** | mpc-core `seqedit::time_correct` (main) | S44-S51 |
| FP15 | PAD 15 | — | — | WARP | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | P45 |
| FP16 | PAD 16 | — | — | PROJECT | **approximated** | mpc-app `session`, mpc-core `project` (main) | J2-J8: `--project DIR` and SAVE; folders stand in for the card |
| FL | — | Button lights | bright = active, dim = available, off = unavailable | SHIFT lights its functions red | **UI only** | panel lights (main) | lit / on / dead states over demo state |
| FD | — | Unavailable buttons dark (p.23) | a button with no function in this mode is off | — | **UI only** | panel demo (main) | the demo darkens CHOP, LOOP and 16 LEVELS in Sequence Mode only |
| FS | — | Shift icon (p.17) | shows that a page has SHIFT parameters | — | **UI only** | panel (main) | a SHIFT ON tag and red SHIFT names; no per-page icon |

## Rows

Row IDs: P = pads and Sample Mode, C = Chop, R = Sample Record, S = Sequence Mode and recording, G = Song, E = effects, J = project and browser, H = hardware, I/O and limits, M = MIDI and sync. Rows past term-mpc's last ID in each group (P66, R20, S65, G14, E30, J21 on) and all H and M rows were added from the guide. Fixture cases are written as `<set> <case>`; `golden` is `fixtures/golden`, `session` is `fixtures/sessions`.

### Pads and Sample Mode

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| P1 | p.19 | 8 pad banks A-H; PAD BANK cycles | **engine only** | mpc-core `kit`, `mixer` hold 128 pads (main); PAD BANK in the panel (main) | none | the app grid plays bank A only; the panel (`--panel`, still on its demo model) cycles a bank letter without sound |
| P2 | p.19 | SHIFT+PAD BANK goes back | **engine only** | as P1 | none | as P1 |
| P3 | p.19 | Hold PAD BANK + pad 1-8 jumps | **engine only** | as P1 | none | the panel input tracks true holds (test `two_fingers_on_one_button_press_once_and_release_with_the_last`); nothing acts on PAD BANK + pad |
| P4 | p.25 | B1 cycles Trim / Mix / Amp Env | **engine only** | mpc-core `mixer`, `voice`, `pad` (main); B1-B3 in the panel | none | every pad parameter is read from the project and played; no Sample Mode page edits it |
| P5 | p.27 | B2 cycles Tune / Play | **engine only** | as P4 | none | as P4 |
| P6 | p.29 | B3 cycles Filter / Filt Env | **engine only** | as P4 | none | as P4 |
| P7 | p.25 | Trim: K1 Start, K2 End, K3 Loop | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `start_end_window`, `loop_point`, `loop_lock` | no knob edits Start/End/Loop |
| P8 | p.25 | Trim: SHIFT+K1/K2/K3 Zoom Start/End/Loop | **engine only** | mpc-core `sample_edit::zoom_range`, `peaks` (main) | test `waveform_peaks_and_zoom_match` | zoom maths only; no zoom knob |
| P9 | p.25 | Mix: K1 Volume (-INF, -74..+6 dB) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `volume_minus_9db`, `volume_neg_inf` | — |
| P10 | p.25 | Mix: SHIFT+K2 Kit Volume | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `kit_volume_minus_6`; test `kit_and_main_volume_scale_the_output` | — |
| P11 | p.25 | Mix: K3 Pan 50L-C-50R | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `pan_left`, `pan_right_25`; test `pan_is_equal_power_with_unity_centre` | — |
| P12 | p.26 | Amp Env: K1 Attack, K2 Decay (Release when Note On), K3 Vel Sens | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `amp_attack`, `amp_decay_from_start`, `note_on_release`, `vel_sens_64` | — |
| P13 | p.26 | Amp Env: SHIFT+K2 Decay From | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `amp_decay_from_start`, `amp_decay_from_end` | — |
| P14 | p.27 | Tune: K1 Semi (-24..24), K2 Fine (-90..90) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `tune_semi_up_7`, `tune_semi_down_fine` | — |
| P15 | p.27 | Tune: K3 Warp (Off, 50-200 %, Seq) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main), `stretch` | golden `warp_stretch_150`, `warp_stretch_60_reverse`, `warp_seq_stretch` | — |
| P16 | p.27 | Tune: SHIFT+K3 # Beats | **engine only** | mpc-core `mixer`, `voice`, `pad` (main), `stretch` | golden `warp_seq_stretch`, `warp_seq_pitch` | — |
| P17 | p.28 | Play: K1 Polyphony, K2 Mute Group, K3 Offset | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `mono_retrigger`, `mute_group`, `offset` | — |
| P18 | p.28 | Play: SHIFT+K2 Pad Link | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `pad_link`; test `pad_link_plays_the_linked_pad_once_without_chaining` | — |
| P19 | p.29 | Filter: K1 Cutoff, K2 Reso, K3 Type (no SHIFT params) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main), `dsp` | golden `filter_*` (11 cases) | — |
| P20 | p.30 | Filt Env: K1 Attack, K2 Decay/Release, K3 Depth, SHIFT+K2 Decay From | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `filter_env_from_start`, `filter_env_from_end`, `filter_env_note_on` | — |
| P21 | p.24 | SHIFT+B1 Loop Lock | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `loop_lock`, `loop_lock_ignores_loop_point` | — |
| P22 | p.24 | SHIFT+B2 Normalize | **engine only** | mpc-core `sample_edit::normalize_sample` (main) | test `sample_edits_match_bit_for_bit` | — |
| P23 | p.25 | Waveform with Start/End/Loop markers | **UI only** | panel display (main); real peaks in `sample_edit::peaks` (main) | test `the_panel_renders_offscreen_with_pads_display_and_text` | the demo draws a made-up waveform in character cells, not the pad's audio |
| P24 | p.32 | Note On icon | **UI only** | panel demo Sample screen (main) | none | text tags over demo state |
| P25 | p.33 | Loop icon | **UI only** | as P24 | none | as P24 |
| P26 | p.33 | Reverse icon | **UI only** | as P24 | none | as P24 |
| P27 | p.35 | 16 Levels icon | **UI only** | as P24 | none | as P24 |
| P28 | p.34 | Muted pad's waveform greyed | **missing** | — | none | pads have a muted look in the panel; no waveform is greyed |
| P29 | p.25 | Mix page shows volume and pan meters | **missing** | — | none | — |
| P30 | p.32 | One Shot vs Note On (SHIFT+CHOP) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `note_on_release`, `note_on_loop_release`; test `release_ends_note_on_voices_and_leaves_one_shots` | on main a Note On pad from a loaded project stops when the finger lifts (a true release); nothing toggles One Shot / Note On |
| P31 | p.33 | LOOP toggles loop | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `loop_point`, `loop_retrigger_stops` | — |
| P32 | p.33 | SHIFT+LOOP Reverse | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `reverse`, `reverse_window` | — |
| P33 | p.33 | Reverse + Loop: End → Start (or loop point), then back to End | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `loop_reverse` | — |
| P34 | p.33 | Decay From loop rules (End = loops forever; Start = ends with the envelope) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `amp_decay_loop_from_end` | — |
| P35 | p.33 | Tapping a looping pad again stops it (Note On + Loop loops while held) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `loop_retrigger_stops`, `note_on_loop_release` | — |
| P36 | p.28 | Mono retriggers and cuts itself | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `mono_retrigger`; test `mono_retrigger_leaves_one_voice_poly_keeps_both` | — |
| P37 | p.28 | Mute group: last pad played silences the group | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `mute_group`; test `a_mute_group_hit_silences_the_other_pad_within_the_fade` | — |
| P38 | p.28 | Pad Link triggers linked pad in the same bank | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `pad_link` | — |
| P39 | p.28 | Offset delays the trigger | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `offset`, `offset_slow_bpm` | — |
| P40 | p.29 | Filter types Off/Classic/LPF2/4/HPF2/4/BPF2/4, resonance | **engine only** | mpc-core `mixer`, `voice`, `pad` (main), `dsp` | golden `filter_classic`, `filter_lpf2/4`, `filter_hpf2/4`, `filter_bpf2/4`, `filter_cutoff_low_reso_0`; test `filter_types_pass_and_stop_the_right_bands` | — |
| P41 | p.30 | Filter envelope | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `filter_env_*` | — |
| P42 | p.26 | Amp envelope (attack, decay from Start/End, release) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `amp_attack`, `amp_decay_*`, `note_on_release` | — |
| P43 | p.26 | Vel Sens (0 = always full) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `vel_sens_64`, `velocity_64` | — |
| P44 | p.27 | Warp Off / 50-200 % / Seq | **engine only** | mpc-core `mixer`, `voice`, `pad` (main), `stretch` | golden `warp_*` (5 cases) | warp renders are prepared per tempo off the audio thread |
| P45 | p.20 | Stretch vs Pitch; SHIFT+PAD 15 toggles | **engine only** | mpc-core `mixer`, `voice`, `pad` (main), `stretch` | golden `warp_pitch_75`, `warp_seq_pitch` | — |
| P46 | p.34 | MUTE then pad toggles mute | **engine only** | mpc-core `mixer`, `voice`, `pad` (main); MUTE in the panel | golden `pad_mute`; test `muting_a_pad_fades_its_voices_and_stops_new_hits` | the panel demo toggles mute state without sound |
| P47 | p.34 | MUTE hold engages temporarily | **engine only** | as P46 | none | the panel input reports holds; nothing acts on a held MUTE |
| P48 | p.34 | Muted pads lit red (unmuted yellow) | **UI only** | panel pad looks (main) | none | demo state only |
| P49 | p.34 | SHIFT+MUTE unmutes all | **UI only** | panel demo (main) | none | the demo clears its own mute flags |
| P50 | p.22 | Muted pads keep their events | **engine only** | mpc-core `seq` (main) | session `off_past_end_and_mute` | — |
| P51 | p.35 | 16 LEVELS copies the selected pad across 16 pads | **engine only** | mpc-core `levels`, `mixer/hits` (main) | golden-chop `sixteen_*` (12 cases) | plays in the app when a project turns it on; no control does |
| P52 | p.35 | SHIFT+16 LEVELS cycles type Velocity/Filter/Tune | **engine only** | as P51 | test `reads_like_term_mpc` | — |
| P53 | p.35 | Velocity ramp | **engine only** | as P51 | golden-chop `sixteen_velocity`, `sixteen_velocity_live` | — |
| P54 | p.35 | Filter ramp: pads 1-8 min→Cutoff, 9-16 Cutoff→max | **engine only** | as P51 | golden-chop `sixteen_filter_off`, `sixteen_filter_typed_env` | — |
| P55 | p.35 | Tune ramp, original pitch on pad 4 | **engine only** | as P51 | golden-chop `sixteen_tune` | — |
| P56 | p.20 | SHIFT+PAD 1 FULL LEVEL | **engine only** | mpc-core `mixer/hits`, `player` (main); MIDI map (main) | golden-chop `full_level_*` (4 cases); test `full_level_leaves_sequenced_hits_and_lifts_live_ones` | — |
| P57 | p.24 | SAMPLE held + pad selects without triggering | **missing** | — | none | the panel reports a held SAMPLE; nothing selects without playing |
| P58 | p.18 | ERASE + pad erases the sample (stopped, Sample Mode) | **engine only** | mpc-core `sample_edit::erase_sample` (main) | test `next_free_erase_assign` | on main ERASE + pad while stopped and not armed only shows a message |
| P59 | p.19 | SHIFT+COPY copies the selected pad to tapped pads | **missing** | — | none | no copy of a pad in the code |
| P60 | p.20 | SHIFT+PAD 13 TRIM SAMPLE | **engine only** | mpc-core `sample_edit::trim_sample` (main) | tests `trim_keeps_the_window_and_moves_the_loop_point`, `sample_edits_match_bit_for_bit` | — |
| P61 | p.58 | Fader menu (SHIFT+PAD 9): encoder browses, push selects | **missing** | — | none | the panel draws and drags the fader; there is no Fader menu |
| P62 | p.58 | Fader targets: Pad Volume, Pan, Tune, Amp Attack, Amp Decay/Release, Filter Cutoff, Kit Volume | **engine only** | mpc-core `Mixer::set_param`, `set_kit_volume_db` (main) | golden `params_change_mid_voice` | the targets can be changed live; nothing maps the fader to them |
| P63 | p.58 | Fader menu B3 turns the fader on/off | **missing** | — | none | — |
| P64 | p.61 | Takeover modes Pickup / Scaled / Instant for K1-K3 and the fader | **missing** | — | none | panel knobs send relative steps; the fader sends an absolute position; no takeover logic |
| P65 | p.18 | Takeover arrows shown | **missing** | — | none | — |
| P66 | p.24 | ENCODER push cycles the K1-K3 parameters, turn or -/+ adjusts the chosen one, SHIFT+push cycles back | **engine only** | mpc-core `mixer`, `voice`, `pad` (main); encoder in the panel | none | the parameters exist; no page lets the encoder reach them |
| P67 | p.27 | With Warp mode Pitch, Semi Tune and Fine Tune are unavailable | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `warp_pitch_75` | with warp active in Pitch mode the engine ignores Semi and Fine (16 Levels tuning still applies); nothing greys the knobs |
| P68 | p.33 | LOOP Lock is on by default, locking Start to the loop start | **engine only** | mpc-core `pad` defaults (main) | test `missing_fields_take_defaults` | `loop_lock` defaults to on |
| P69 | p.22, 32 | CHOP again leaves Chop Mode and returns to Trim | **engine only** | mpc-core `chop` (main) | none | a pad's `chop.on` in the project; no button toggles it |
| P70 | p.19 | The current bank letter is shown next to MAIN VOLUME | **UI only** | panel (main, `--panel`) | test `the_panel_renders_offscreen_with_pads_display_and_text` | drawn from the demo model's bank |
| P71 | p.18, 58 | Fader LED brightness shows the parameter's value (brightest at the centre for Pad Pan and Pad Tune); takeover is regained when it changes again | **missing** | — | none | the panel draws the fader's value as text |

### Chop

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| C1 | p.31 | CHOP chops the selected pad between Start and End | **engine only** | mpc-core `chop` (main) | test `threshold_chops_match_exactly` | — |
| C2 | p.22 | Default chop type Threshold | **engine only** | mpc-core `chop` (main) | test `rechop_and_edited_chop_match` | — |
| C3 | p.31 | Pads play slices | **engine only** | mpc-core `chop` (main), `mixer/hits` | golden-chop `slice_*` (12 cases); test `a_sequenced_slice_event_plays_its_slice` | a pad a project has chopped plays its slices in the app; nothing chops from the app |
| C4 | p.31 | Pads select a slice for editing | **engine only** | mpc-core `chop::slice_for_pad` (main) | test `pads_past_the_last_slice_play_whole` | no chop screen |
| C5 | p.31 | K1 slice Start | **approximated** | mpc-core `chop::set_slice_start`, `move_start` (main) | tests `slice_edits_match_exactly`, `moving_start_keeps_later_slices_in_place` | engine only; ports term-mpc's rule that K1 on slice 1 moves the pad's Start |
| C6 | p.31 | K2 slice End | **engine only** | mpc-core `chop::set_slice_end` (main) | test `slice_edits_match_exactly` | — |
| C7 | p.31 | SHIFT+K1 Zoom: Start | **engine only** | mpc-core `sample_edit::zoom_range` (main) | test `waveform_peaks_and_zoom_match` | — |
| C8 | p.31 | SHIFT+K2 Zoom: End | **engine only** | as C7 | as C7 | — |
| C9 | p.31 | K3 chop type: Threshold | **engine only** | mpc-core `chop` (main) | test `threshold_chops_match_exactly` | — |
| C10 | p.31 | K3 chop type: Regions 4/8/16 | **engine only** | mpc-core `chop` (main) | test `regions_and_bounds`; golden-chop `slice_regions4_each` | — |
| C11 | p.31 | K3 chop type: Manual | **engine only** | mpc-core `chop` (main) | test `manual_taps_and_edges` | — |
| C12 | p.31 | SHIFT+K3 threshold 0-100 % | **engine only** | mpc-core `chop` (main) | test `threshold_chops_match_exactly` | — |
| C13 | p.31 | Higher threshold = fewer slices | **engine only** | mpc-core `chop` (main) | test `threshold_chops_match_exactly` | — |
| C14 | p.31 | Max 16 slices | **engine only** | mpc-core `chop` (main) | tests `manual_taps_and_edges`, `split_merge_remove` | — |
| C15 | p.31 | Manual: tap PAD 1 starts playback (and first slice point) | **engine only** | mpc-core `chop::chop_mark_point`, `player` (main) | test `chop_mark_follows_tune_and_reverse` | — |
| C16 | p.31 | Manual: tap pads to drop slice points | **engine only** | as C15 | tests `chop_mark_follows_tune_and_reverse`, `manual_taps_and_edges` | — |
| C17 | p.32 | SHIFT+B1 Extract → new sample on next free pad | **engine only** | mpc-core `sample_edit::extract_slice` (main) | tests `extract_resets_the_new_pad`, `sample_edits_match_bit_for_bit` | — |
| C18 | p.32 | SHIFT+B2 Split | **engine only** | mpc-core `chop` (main) | test `split_merge_remove` | — |
| C19 | p.32 | SHIFT+B3 Merge with previous slice | **engine only** | mpc-core `chop` (main) | test `split_merge_remove` | — |
| C20 | p.32 | ERASE + pad removes a slice | **approximated** | mpc-core `chop::remove_slice` (main) | test `split_merge_remove` | engine only; ports term-mpc's rule that removing slice 1 merges it into the next |
| C21 | p.32 | Editing sets type Manual | **engine only** | mpc-core `chop` (main) | test `rechop_and_edited_chop_match` | — |
| C22 | p.32 | Slice edits are not undoable | **engine only** | mpc-core `seqedit::History` (main) | test `undo_and_redo_walk_the_snapshots_and_keep_chops` | — |
| C23 | p.31 | Slice hits record into sequences | **engine only** | mpc-core `player` (main) | test `live_slice_hits_record_their_slice_and_level` | — |

### Sample Record

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| R1 | p.37 | K1 Source | **engine only** | mpc-audio `input`; app `--input` flag (main) | tests `parses_default_index_and_names`, `a_saved_name_wins_over_its_index_and_is_never_substituted` | the input is chosen at launch (`--input`); sources are a device's first two channels and Resample; no K1 list. The device lists Mic, Rear, Rear L, Rear R, Resample, USB, USB L, USB R |
| R2 | p.37 | K2 Rec Length Free / Seq | **missing** | mpc-core `record::RecConfig` (main) | test `the_cap_ends_the_take_at_exactly_the_limit` | Free exists with a 30 s cap; Seq length does not exist |
| R3 | p.38 | K3 Threshold -96..0 dB | **engine only** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main) | tests `threshold_start_keeps_the_pre_roll`, `minimum_threshold_records_at_once_and_stop_returns_the_frames`, `a_threshold_start_lands_inside_the_pre_roll` | adds 20 ms pre-roll before the crossing |
| R4 | p.38 | Threshold on-screen indicator | **engine only** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main) | test `meter_holds_the_peak_then_falls_to_the_level` | level is measured; no indicator is drawn |
| R5 | p.37 | B1 Monitor Off/Auto/On | **engine only** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main) | tests `monitoring_mixes_the_input_into_the_output_at_the_output_rate`, `monitor_latency_stays_bounded_when_input_runs_ahead` | monitor on/off only; there is no Auto (monitor only while Sample Record has focus) |
| R6 | p.17 | Input meters replace the output meters | **engine only** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main); panel input meter (main) | none | the panel can draw an input meter in place of L/R; nothing feeds it |
| R7 | p.38 | Tap a pad to record | **engine only** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main) | test `the_ui_api_records_a_fake_input_onto_a_pad` | no screen calls it |
| R8 | p.38 | Tap the pad again stops; stays in Sample Record | **engine only** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main) | as R7 | — |
| R9 | p.38 | STOP stops; stays in Sample Record | **engine only** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main) | test `minimum_threshold_records_at_once_and_stop_returns_the_frames` | — |
| R10 | p.38 | SAMPLE RECORD stops; lands in Sample Mode with the take selected | **missing** | — | none | — |
| R11 | p.38 | Tapping other pads while recording chops | **missing** | — | none | — |
| R12 | p.37 | Seq length + playing: starts at the end of the current loop | **missing** | — | none | — |
| R13 | p.38 | SHIFT+SAMPLE RECORD Recall: last 25 s into the next free pad | **missing** | — | none | no Recall ring. The guide says 25 s here (p.23, p.38) and 30 s in its specifications (p.65) |
| R14 | p.37 | Resample source records the engine's own output | **engine only** | mpc-audio `tap` (main) | tests `live_resample_records_the_engines_own_output_without_an_input`, `resample_takes_nothing_played_before_the_arm` | — |
| R15 | p.42 | SHIFT+PAD 11 renders the current sequence to a new sample on a chosen pad (offline) | **engine only** | mpc-core `export::resample`, `take` (main) | golden-song `off_resample`; test `offline_resample_renders_the_kit_at_the_take_rate` | no control starts it |
| R16 | p.57 | Input Config opens with SHIFT+SAMPLE | **missing** | — | none | — |
| R17 | p.57 | Input Config: Source | **missing** | — | none | only the `--input` launch flag |
| R18 | p.57 | Input Config: Rec Input Effects | **missing** | — | none | — |
| R19 | p.57 | Input Config closes with B3 (back to previous page) | **missing** | — | none | — |
| R20 | p.37, 57 | Single-channel sources (Rear L, Rear R, USB L, USB R) and stereo pairs | **missing** | mpc-audio `input` (main) | test `the_feed_makes_stereo_and_drops_whole_frames` | capture takes a device's first two channels; mono devices are doubled |
| R21 | p.37, 57 | Sample Record K1-K3 and B1 follow Input Config's Source, Monitor, Rec Length and Threshold (one set of settings) | **missing** | — | none | the project keeps term-mpc's `record` settings as read; nothing edits them |
| R22 | p.17, 37 | The built-in speaker is muted while the built-in Mic records or is monitored, and the speaker icon is crossed out | **missing** | — | none | nothing mutes the output while sampling |
| R23 | p.65 | Takes are 24-bit 44.1 kHz | **engine only** | mpc-core `take::TAKE_RATE`, `wav24` (main) | test `wav24_matches_term_mpc_bytes_and_reads_back` | — |
| R24 | p.65 | Up to 20 minutes per sample | **approximated** | mpc-core `record::RecConfig` (main) | test `the_cap_ends_the_take_at_exactly_the_limit` | engine only; a take stops at 30 s |
| R25 | p.65 | Knob FX on external inputs in real time (input effects route) | **missing** | — | none | monitoring bypasses every effect |

### Sequence Mode and recording

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| S1 | p.40 | SEQ: pads select sequences | **approximated** | mpc-app `transport` (main) | test `tempo_metronome_count_in_and_sequence_select_reach_the_engine` | SEQ −/+ buttons step the sequence; pads always play samples |
| S2 | p.40 | Lit pad = sequence has events | **missing** | — | none | — |
| S3 | p.40 | Selecting while playing queues for the end of the current sequence | **approximated** | mpc-app `transport` (main), mpc-core `seq` (main) | session `tempo_queue_seq_bpm_locate`; test `tempo_metronome_count_in_and_sequence_select_reach_the_engine` | queues correctly, but through SEQ −/+ rather than a sequence pad (S1) |
| S4 | p.40 | Queued pad blinks | **missing** | — | none | — |
| S5 | p.40 | Sample/Seq: hold SEQ + SAMPLE keeps the Sequence display while pads play samples | **missing** | — | none | on main pads always play samples while the transport runs |
| S6 | p.39 | K1 length 1,2,4…128 (stepped) | **missing** | — | none | bars play as stored; nothing changes the length |
| S7 | p.39 | SHIFT+K1 any 1-128 | **missing** | — | none | — |
| S8 | p.39 | K2 Q | **engine only** | mpc-core `seq` (main), `timing` | session `off_rt_swing_triplet_q`, `rec_quantize_edges` | — |
| S9 | p.39 | SHIFT+K2 time signature | **engine only** | mpc-core `seq` (main), `timing` | session `off_three_four_decimal`, `metronome_three_four`; test `divisions_and_bars_match_term_mpc` | — |
| S10 | p.39 | K3 RT Swing | **engine only** | mpc-core `seq` (main) | session `off_rt_swing`, `rt_swing_record`; test `swing_moves_the_off_beat_and_unswing_undoes_it` | — |
| S11 | p.40 | SHIFT+K3 metronome volume | **engine only** | mpc-core `seq::click` (main) | session `metronome_three_four` | level comes from the project |
| S12 | p.39 | Hold B1 for BPM (with decimals) | **approximated** | mpc-app `transport` (main) | test `tap_tempo_averages_the_taps_and_tempo_stays_in_range` | BPM −/+ buttons in whole steps and TAP; 30-300, rounded to 0.1; no held B1 |
| S13 | p.39 | B2 SEQ/GBL BPM | **engine only** | mpc-core `seq` (main) | session `off_seq_bpm_warp_offset`, `tempo_queue_seq_bpm_locate` | — |
| S14 | p.39 | B3 Rec Quantize | **engine only** | mpc-core `seq` (main) | session `rec_quantize_edges` | — |
| S15 | p.39 | ENCODER moves the playhead by beats | **engine only** | mpc-core `Seq::locate` (main) | session `tempo_queue_seq_bpm_locate` | — |
| S16 | p.39 | SHIFT+ENCODER moves it by Q | **engine only** | as S15 | as S15 | — |
| S17 | p.41 | SEQ RECORD arms (pads go to Sample/Seq) | **done** | mpc-app `transport` (main), mpc-core `seq` (main) | session `rec_armed_overdub`; test `the_whole_app_records_a_take_by_touch_and_saves_it` | REC button; banner shows ARMED |
| S18 | p.41 | PLAY starts recording | **done** | mpc-app `transport` (main) | tests `the_whole_app_records_a_take_by_touch_and_saves_it`, `a_take_recorded_through_the_engine_saves_reloads_and_undoes` | — |
| S19 | p.41 | Hits record with velocity | **done** | mpc-core `seq` (main) | test `hits_at_known_frames_record_exact_ticks_at_48k`; session `rec_armed_overdub` | the velocity itself comes from touch height (F28) |
| S20 | p.22 | Note-On durations record | **engine only** | mpc-core `seq` (main) | session `off_note_on_durations`, `note_on_held_over_loop` | recording a held length works by touch, mouse and key, but only for a pad a project file sets to Note On; nothing in the app sets it |
| S21 | p.41 | Reaching the end switches to overdub | **done** | mpc-core `seq` (main) | session `rec_armed_overdub`; test `a_second_take_overdubs_and_undo_removes_only_it` | — |
| S22 | p.41 | SEQ RECORD again stops recording, keeps playing | **done** | mpc-app `transport` (main), mpc-core `seq` (main) | session `punch_in_out_recall` | — |
| S23 | p.41 | STOP stops (recording and playback) | **done** | mpc-app `transport` (main) | test `transport_buttons_and_keys_send_commands_and_play_no_pad` | — |
| S24 | p.23 | Double STOP stops all audio | **done** | mpc-app `transport` (main) | tests `tempo_metronome_count_in_and_sequence_select_reach_the_engine`, `stop_all_fades_every_voice` | second STOP within 0.4 s |
| S25 | p.23 | SHIFT+PLAY continues from the playhead | **approximated** | mpc-app `transport` (main) | test `term_mpc_keys_map_to_the_controls` | keyboard only (shift+space, `P`); no touch control continues |
| S26 | p.40 | Metronome Off/On/Record (SHIFT+TAP TEMPO) | **approximated** | mpc-app `transport` (main), `seq::click` | test `tempo_metronome_count_in_and_sequence_select_reach_the_engine`; session `metronome_three_four` | a METRO button cycles Off/On/Record instead of SHIFT+TAP TEMPO |
| S27 | p.40 | Count-in (SHIFT+PAD 4) | **approximated** | mpc-app `transport` (main), mpc-core `seq` (main) | session `count_in_record_off`, `rec_count_in_metronome`; test `count_in_then_recording_starts_on_the_downbeat` | a COUNT button; the count-in clicks even with the metronome Off, as in term-mpc. On the device it is heard only with the metronome On or Record (p.40) |
| S28 | p.19 | TAP TEMPO | **done** | mpc-app `transport` (main) | test `tap_tempo_averages_the_taps_and_tempo_stays_in_range` | — |
| S29 | p.19 | Hold TAP TEMPO + ENCODER for BPM | **engine only** | mpc-core `Seq::set_global_bpm` (main); TAP TEMPO and encoder in the panel | none | panel draws the control, not connected |
| S30 | p.18 | ERASE held + pad while playing erases as the playhead passes | **done** | mpc-app `transport` (main), mpc-core `seq` (main) | session `erase_held`; test `erase_held_while_playing_removes_the_pad_as_the_playhead_passes` | touch, mouse and keys are true holds |
| S31 | p.41 | Armed + pad erases the pad's events | **done** | mpc-app `transport` (main), mpc-core `seqedit::erase_pad` | test `sequence_edits_match_term_mpc` | — |
| S32 | p.18 | Sequence Mode ERASE + pad erases the whole sequence | **missing** | — | none | — |
| S33 | p.41 | Automation of K1-K3/fader recorded while recording (volume, tune, pan, envelopes, vel sens, offset) | **approximated** | mpc-core `seq` (main) | session `automation_recorded`, `off_automation` | engine only (no knob reaches it); Cutoff and Reso are recorded as well, as in term-mpc. The guide lists Volume, Tuning, Pan, Amp and Filter Envelope (except Decay From), Vel Sens and Offset |
| S34 | p.41 | ERASE + move a control erases automation after a B3 confirm | **missing** | — | none | — |
| S35 | p.19 | NOTE REPEAT toggle | **engine only** | mpc-core `Seq::note_repeat` (main) | session `note_repeat_record`, `note_repeat_through_count_in` | — |
| S36 | p.19 | NOTE REPEAT hold (temporary) | **engine only** | as S35 | as S35 | the panel reports holds |
| S37 | p.19 | B1-B3 pick the repeat division | **engine only** | mpc-core `timing::Division` (main) | as S35 | — |
| S38 | p.19 | SHIFT shows triplets | **engine only** | as S37 | test `divisions_and_bars_match_term_mpc` | — |
| S39 | p.59 | Swing applies to Note Repeat | **engine only** | as S35 | session `note_repeat_record` (swing 62 %) | — |
| S40 | p.42 | SHIFT+PAD 2 Half Seq | **missing** | — | none | no half/double sequence or speed edit in the code |
| S41 | p.42 | SHIFT+PAD 3 Double Seq | **missing** | — | none | no half/double sequence or speed edit in the code |
| S42 | p.42 | SHIFT+PAD 6 Half Speed | **missing** | — | none | no half/double sequence or speed edit in the code |
| S43 | p.42 | SHIFT+PAD 7 Double Speed | **missing** | — | none | no half/double sequence or speed edit in the code |
| S44 | p.59 | Time Correct opens (SHIFT+PAD 14) | **engine only** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | no Time Correct screen |
| S45 | p.59 | Time Correct: pick pads | **engine only** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | no Time Correct screen |
| S46 | p.59 | Time Correct: B2 all | **engine only** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | no Time Correct screen |
| S47 | p.59 | Time Correct: K1 Q | **engine only** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | no Time Correct screen |
| S48 | p.59 | Time Correct: K2 Shift | **engine only** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | no Time Correct screen |
| S49 | p.59 | Time Correct: K3 Swing | **engine only** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | no Time Correct screen |
| S50 | p.59 | Time Correct: B3 Do It | **engine only** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | no Time Correct screen |
| S51 | p.59 | Time Correct: B1 Cancel | **engine only** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | no Time Correct screen |
| S52 | p.43 | Step Edit opens (SHIFT+SEQ) | **missing** | — | none | no step-edit functions in the code |
| S53 | p.43 | Step Edit: ENCODER steps at Q | **missing** | — | none | no step-edit functions in the code |
| S54 | p.43 | Step Edit: -/+ selects an event | **missing** | — | none | no step-edit functions in the code |
| S55 | p.43 | Step Edit: a pad selects its event | **missing** | — | none | no step-edit functions in the code |
| S56 | p.43 | Step Edit: fader nudges timing | **missing** | — | none | no step-edit functions in the code |
| S57 | p.43 | Step Edit: K3 velocity | **missing** | — | none | no step-edit functions in the code |
| S58 | p.43 | Step Edit: B3 erases the event | **missing** | — | none | no step-edit functions in the code |
| S59 | p.43 | Step Edit: ERASE + pad erases the pad's events, B1 Cancel / B3 Do It | **missing** | — | none | no step-edit functions in the code |
| S60 | p.41 | SHIFT+SEQ RECORD Recall | **approximated** | mpc-app `transport` (main), `Seq::recall` | session `punch_in_out_recall` | keyboard only (shift+F10); no touch control |
| S61 | p.19 | SHIFT+COPY copies the current sequence to tapped sequence pads | **missing** | — | none | — |
| S62 | p.17 | UNDO (SHIFT + −) | **approximated** | mpc-app `transport` (main), `seqedit::History` | tests `a_take_recorded_through_the_engine_saves_reloads_and_undoes`, `undo_and_redo_walk_the_snapshots_and_keep_chops` | UNDO button and ctrl+z instead of SHIFT+−; only takes, Recall and ERASE + pad are undoable because nothing else edits |
| S63 | p.17 | REDO (SHIFT + +) | **approximated** | as S62 | as S62 | REDO button and ctrl+y |
| S64 | p.41 | SHIFT+UNDO removes everything recorded since recording began | **approximated** | as S62 | test `a_second_take_overdubs_and_undo_removes_only_it` | UNDO after a take removes the whole take; no SHIFT+UNDO during recording |
| S65 | p.39-40 | Sequence display: sequence name and tempo, time signature, metronome state, count-in 1234 icon red when on, grey when off | **UI only** | panel demo Sequence screen (main, `--panel`) | none | the demo prints fixed text; main's transport bar shows sequence, bar position and BPM |
| S66 | p.41 | SEQ RECORD flashes while armed | **approximated** | mpc-app `transport` (main) | test `the_banner_tells_armed_count_in_and_recording_apart` | main shows a yellow ARMED banner, not a flashing button |
| S67 | p.41 | SAMPLE while armed returns to Sample Mode and keeps recording armed | **missing** | — | none | — |
| S68 | p.43 | Step Edit: K1 length, K2 Q, SHIFT+K2 time signature, hold B1 for BPM | **missing** | — | none | no Step Edit page |
| S69 | p.40 | Selected sequence flashes bright green while stopped and is solid while playing | **missing** | — | none | — |
| S70 | p.59 | Time Correct: selected pads are highlighted on the display and lit | **missing** | — | none | — |
| S71 | p.59 | Q and Swing are shared between Time Correct and Sequence Mode | **engine only** | mpc-core `seq::SeqConfig` (main) | none | one `q` and one `swing` per project, used by Time Correct and Note Repeat |
| S72 | p.65 | 960 pulses per quarter note | **done** | mpc-core `seq` (main) | session `rec_offset_at_pass_edges`; test `hits_at_known_frames_record_exact_ticks_at_48k` | the app records at this resolution |

### Song

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| G1 | p.44 | SHIFT+PAD 12 opens Song | **engine only** | mpc-core `song`, `seq/song`; mpc-audio `Command::PlaySong` (main) | none | no Song screen; nothing in the app sends the song commands |
| G2 | p.44 | Pads pick a sequence | **engine only** | mpc-core `song::song_insert` (main) | golden-song `edits`; test `song_edits_match_term_mpc` | no Song screen; nothing in the app sends the song commands |
| G3 | p.44 | B3 inserts after the highlight | **engine only** | as G2 | as G2 | no Song screen; nothing in the app sends the song commands |
| G4 | p.44 | B2 removes | **engine only** | mpc-core `song::song_remove` (main) | as G2 | no Song screen; nothing in the app sends the song commands |
| G5 | p.44 | ENCODER browses entries | **missing** | — | none | — |
| G6 | p.44 | -/+ browse the song's entries | **missing** | — | none | no Song screen |
| G7 | p.44 | PLAY plays the song from the top | **engine only** | mpc-core `seq/song::play_song` (main) | golden-song `off_song`, `ses_song_steps_loop`; test `songs_and_exports_match_term_mpc` | no Song screen; nothing in the app sends the song commands |
| G8 | p.44 | SHIFT+PLAY from the highlight | **engine only** | as G7 | golden-song `off_song_from` | no Song screen; nothing in the app sends the song commands |
| G9 | p.45 | B1 opens export | **engine only** | mpc-core `export` (main) | none | no export menu |
| G10 | p.45 | B1 then B2: audio mixdown to a named WAV | **engine only** | mpc-core `export::export_song` (main) | golden-song `exp_song`, `exp_song_loud`, `exp_song_name_taken`; test `a_file_is_never_replaced` | no Song screen; nothing in the app sends the song commands |
| G11 | p.45 | B1 then B3: a new sequence in the next free slot | **engine only** | mpc-core `song::song_to_sequence` (main) | golden-song `edit_join`, `edit_long` | no Song screen; nothing in the app sends the song commands |
| G12 | p.45 | Song sequence over 128 bars has a fixed length | **engine only** | as G11 | golden-song `edit_long` | no Song screen; nothing in the app sends the song commands |
| G13 | p.45 | B1 cancels the export | **missing** | — | none | — |
| G14 | p.44 | Song: filled sequences lit bright, empty ones dim | **missing** | — | none | — |

### Effects

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| E1 | p.47 | PAD FX opens the Pad FX page; holding a pad engages its effect until let go | **engine only** | mpc-core `fx::pad_fx` (main) | golden-fx `pad_*_live` (16 cases) | the app does not install the effects chain in its engine yet, so even a project's effect settings are not heard (all E rows) |
| E2 | p.47 | The 16 Pad FX (one per pad) with the guide's names | **engine only** | as E1 | golden-fx `pad_*_default`, `pad_*_max` (32 cases) | — |
| E3 | p.47 | K1-K3 parameters per the guide's Pad FX table | **engine only** | mpc-core `fx::pad_specs` (main) | tests `parameter_tables_match_term_mpc`; golden-fx `pad_param_change` | — |
| E4 | p.47 | Pressure = amount | **engine only** | as E1 | golden-fx `pad_pressure_moves`, `pad_zero_pressure` | the engine takes continuous pressure; no input sends any (touch reports no force, MIDI aftertouch is not mapped) |
| E5 | p.47 | B1 Latch | **approximated** | as E1 | golden-fx `pad_latch` | engine only; ports term-mpc's latch of every engaged effect, not per pad |
| E6 | p.47 | At most 4 at once; oldest bypassed; re-engages when newer ones are released | **engine only** | as E1 | golden-fx `pad_five_at_once` | — |
| E7 | p.50 | SHIFT+PAD FX opens Flex Beat | **engine only** | mpc-core `fx::flex_beat` (main) | test `flex_beat_matches` | — |
| E8 | p.50 | Pad 1 Empty (default when Flex Beat is entered) | **engine only** | as E7 | test `flex_beat_matches` | — |
| E9 | p.50 | Pads 2-16: 15 time effects on the whole sequence | **engine only** | as E7 | golden-fx `flex_*` (19 cases) | the guide names none of the 15; the set is term-mpc's choice |
| E10 | p.50 | K1 One Shot / Loop | **engine only** | as E7 | golden-fx `flex_loop_mix_half`, `flex_retrigger` | — |
| E11 | p.50 | K3 Mix 0-100 % | **engine only** | as E7 | golden-fx `flex_mix_zero`, `flex_loop_mix_half` | — |
| E12 | p.50 | B3 Quantize | **approximated** | as E7 | golden-fx `flex_quantize_playing` | engine only; quantize is fixed at a 16th, as in term-mpc |
| E13 | p.51 | KNOB FX engages / disengages the effect | **engine only** | mpc-core `fx::knob` (main) | test `knob_fx_bus_and_every_knob_effect_match` | — |
| E14 | p.52 | All 26 guide effects (28 entries: 3 reverbs) | **engine only** | as E13 | test `knob_fx_bus_and_every_knob_effect_match` (28 entries) | — |
| E15 | p.51 | K1-K3 parameters per the guide's table | **engine only** | mpc-core `fx::knob::specs` (main) | test `parameter_tables_match_term_mpc` | — |
| E16 | p.51 | SHIFT+K1-K3 parameters | **engine only** | as E15 | as E15 | — |
| E17 | p.51 | FX SELECT (SHIFT+KNOB FX) lists effects; encoder or -/+ browse, push loads | **engine only** | mpc-core `fx::Fx::load_knob_fx` (main) | none | no FX SELECT list |
| E18 | p.51 | Pads choose which pads feed Knob FX (on the settings page) | **engine only** | mpc-core `fx` pad routing (main) | test `knob_fx_bus_and_every_knob_effect_match` | — |
| E19 | p.51 | B2 All Pads | **engine only** | as E18 | none | — |
| E20 | p.51 | B3 Bypass | **engine only** | as E13 | golden-fx bypass cases in `knob_*` | — |
| E21 | p.51 | K1-K3 control only the effect while Knob FX is on | **engine only** | as E13 | none | the knob routing is a panel job; not built |
| E22 | p.56 | SHIFT+PAD 5 opens Compressor | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | no Compressor screen |
| E23 | p.56 | K1 Attack 0.100-150 ms | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | — |
| E24 | p.56 | K2 Release 3.0-300 ms | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | — |
| E25 | p.56 | K3 Amount (threshold + ratio) | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | — |
| E26 | p.56 | SHIFT+K3 In Boost | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | — |
| E27 | p.56 | B1 Color | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | — |
| E28 | p.56 | B3 Bypass / engage | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | — |
| E29 | p.56 | Automatic make-up gain | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | — |
| E30 | p.51 | Knob FX settings: enabled pads lit bright, others dim | **missing** | — | none | — |
| E31 | p.51 | While Knob FX is engaged, K1-K3 do nothing else (no Start/End, no Pad FX parameters) | **missing** | — | none | no Knob FX page |

### Project and browser

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| J1 | p.62 | Auto-save in the background | **missing** | — | none | saves only on SAVE or ctrl+s |
| J2 | p.62 | SHIFT+PAD 16 opens the Project menu | **missing** | — | none | — |
| J3 | p.62 | Load > Demos | **approximated** | mpc-app `session`, mpc-core `project` (main) | test `a_term_mpc_demo_opens_with_its_samples` | a demo folder opens with `--project DIR`; no menu |
| J4 | p.62 | Load > Kits: push = kit with sequences, B3 = samples only | **approximated** | mpc-core `kit` (main) | tests `reads_term_mpc_pad_fields_and_shares_samples`, `plain_wavs_go_on_pads_in_name_order` | `--kit DIR` plays a kit read-only; no samples-only load into the open project |
| J5 | p.62 | Load > User | **approximated** | mpc-app `session`, mpc-core `project` (main) | tests `a_new_folder_is_written_on_save_and_reopens_the_same`, `every_fixture_reads_as_term_mpc_reads_it` | `--project DIR` at launch |
| J6 | p.62 | Save Project with a typed name | **approximated** | mpc-app `session`, mpc-core `project` (main) | test `the_save_button_and_ctrl_s_save_without_playing_a_pad` | SAVE writes the open folder in place; no name entry |
| J7 | p.63 | New Project behind B3 confirm / B1 cancel (an encoder push does not confirm) | **approximated** | mpc-app `session`, mpc-core `project` (main) | test `a_new_folder_is_written_on_save_and_reopens_the_same` | an empty folder starts from the bundled kit; no New Project in the app |
| J8 | p.62 | Projects saved as folders beside their samples | **done** | mpc-app `session`, mpc-core `project` (main) | tests `a_new_folder_is_written_on_save_and_reopens_the_same`, `save_is_atomic_and_leaves_no_temp_file` | — |
| J9 | — | (term-mpc) older project files are imported as the current project | **done** | mpc-core `project::migrate` (main) | test `every_fixture_reads_as_term_mpc_reads_it` (`fixtures/projects/v1-state`, `v2-state`) | no guide page; old term-mpc files are migrated on open |
| J10 | p.36 | SAMPLE SELECT opens the browser with folders | **missing** | — | none | no sample browser or preview |
| J11 | p.36 | ENCODER browses; push opens a folder / loads a file | **missing** | — | none | no sample browser or preview |
| J12 | p.36 | -/+ browse the list | **missing** | — | none | no sample browser or preview |
| J13 | p.36 | B1 Back | **missing** | — | none | no sample browser or preview |
| J14 | p.36 | B2 switches between internal storage and the card | **missing** | — | none | no sample browser or preview |
| J15 | p.36 | B3 auto-preview on/off | **missing** | — | none | no sample browser or preview |
| J16 | p.36 | SHIFT+SAMPLE SELECT saves a sample under a name | **engine only** | mpc-core `sample_file::save_sample` (main) | test `wav_bytes_match_and_save_never_replaces` | no name entry |
| J17 | p.60 | SHIFT+PAD 8 MIDI Config shows takeover settings | **engine only** | mpc-core `midi::map`; app `--midi-*` flags (main) | tests `a_configured_map_and_learn`, `the_channel_filter`, `velocity_curves_and_full_level` | port, channel, base note and velocity curve are launch flags; no MIDI Config screen, no takeover settings. The device's rows are M1-M10 and J18-J20 |
| J18 | p.61 | Takeover modes Pickup / Scaled / Instant with the guide's defaults | **missing** | — | none | — |
| J19 | p.61 | Reset Settings with B3 YES / B1 NO | **missing** | — | none | — |
| J20 | p.61 | Reset Data with B3 YES / B1 NO | **missing** | — | none | — |
| J21 | p.36, 45, 62 | Name entry: ENCODER picks a character, push moves on, SHIFT for capitals, -/+ move, B2 erases one, SHIFT+B2 erases all, B3 Do It, B1 Cancel | **missing** | — | none | names come from the folder or are generated |
| J22 | p.6, 62 | Power on loads the startup demo project the first time, then the last auto-saved state | **approximated** | mpc-app `session` (main) | test `a_term_mpc_demo_opens_with_its_samples` | starts with the bundled kit, or the folder given with `--project` |
| J23 | p.36 | On the card, the browser opens a Samples folder it created and can go anywhere on the card | **missing** | — | none | — |
| J24 | p.63 | SD Card Access: the card mounts on a connected computer; other modes are locked; B1 exits | **approximated** | files on disk | none | on a computer the folders are already reachable |
| J25 | p.65 | Import .wav, .mp3, .aif/.aiff, .snd, .s1s, .s3s, .flac, .ogg; 16 or 24-bit; 44.1, 48 or 96 kHz | **approximated** | mpc-core `wav` (main) | tests `reads_16_bit_mono_into_both_channels`, `reads_stereo_float_and_24_bit` | WAV only (16-bit, 24-bit, float, any rate) |
| J26 | p.65 | Per project: 16 samples x 8 banks, 16 sequences x 8 banks; no project limit | **engine only** | mpc-core `kit`, `project` (main) | test `every_fixture_reads_as_term_mpc_reads_it` | all 128 pads and 128 sequences are kept and played; the grid shows bank A; SEQ −/+ reach all 128 sequences |
| J27 | p.62 | Saving copies the project to internal storage or the card | **approximated** | mpc-app `session`, mpc-core `project` (main) | test `a_new_folder_is_written_on_save_and_reopens_the_same` | saves to the folder it was opened from |

### Hardware, I/O and limits

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| H1 | p.4 | Firmware updates from a web page or the vendor's updater; manual upload | **missing** | — | none | the app has no update check |
| H2 | p.15, 64 | USB-C power and battery charging (5 V, 2 A) | **needs hardware** | — | none | — |
| H3 | p.15, 64 | USB-C audio in and out with a computer or phone (the device as an audio interface) | **missing** | — | none | — |
| H4 | p.15, 64 | USB-C MIDI in and out with a computer or phone | **missing** | — | none | the app reads OS MIDI ports; it offers none of its own |
| H5 | p.15 | PHONES output follows MAIN VOLUME and mutes the speaker when plugged in | **approximated** | OS audio routing | none | the computer's own output switching |
| H6 | p.17 | Speaker plays when nothing is connected to PHONES or AUDIO OUT | **approximated** | OS audio routing | none | as H5 |
| H7 | p.16 | Battery icon: green 100-30 %, amber 29-15 %, red 14-5 %, blinking red under 5 % | **needs hardware** | — | none | — |
| H8 | p.16 | Charging icon lit while charging | **needs hardware** | — | none | — |
| H9 | p.64 | About 5 hours of playback on battery | **needs hardware** | — | none | — |
| H10 | p.65 | 32 stereo voices | **done** | mpc-core `mixer` (main) | test `sixty_four_triggers_keep_thirty_two_voices_and_the_output_bounded`; golden `voice_steal_40` | the oldest voice fades out at the limit |
| H11 | p.65 | Processing at 44.1 kHz, 32-bit float | **approximated** | mpc-core `mixer` (main) | test `a_44k_sample_lasts_its_duration_at_48k` | mixes at the output device's rate (48 kHz in the tests), resampling 44.1 kHz samples |
| H12 | p.64 | 8 GB internal storage (about 2 GB factory content), card expansion, 2 GB memory | **approximated** | computer disk and memory | none | no limits of its own |
| H13 | p.64 | Controls: 270° knobs, endless encoder with push, 30 mm fader, 16 RGB pads | **UI only** | panel (main, `--panel`) | test `the_mouse_presses_drags_knobs_and_sets_the_fader` | drawn and draggable; knob travel is relative steps |
| H15 | p.65 | Disk streaming for up to 32 voices | **approximated** | mpc-core `wav::read_wav` (main) | none | samples are read whole into memory; nothing streams from disk |
| H16 | p.64 | Button lights: 11 bi-colour, 8 single-colour, 4 unlit | **UI only** | panel lights (main, `--panel`) | none | drawn over demo state (FL) |
| H14 | p.65 | The vendor's desktop project format is not supported (import or export) | **done** | — | none | matches the device: neither supports it |

### MIDI and sync

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| M1 | p.60 | MIDI Port: External (rear jacks) or USB | **approximated** | mpc-audio `midi`; app `--midi` (main) | test `port_names_win_over_indexes` | any one OS input port, chosen at launch |
| M2 | p.60 | MIDI In Channel: All or 1-16 | **approximated** | mpc-core `midi::map`; app `--midi-channel` (main) | test `the_channel_filter` | launch flag, not a menu |
| M3 | p.60 | MIDI Out Channel 1-16 | **missing** | — | none | no MIDI output |
| M4 | p.60 | Pad MIDI In: Off / On | **approximated** | app `--midi` (main) | none | MIDI is off unless a port is given at launch |
| M5 | p.60 | Pad MIDI Out: Never / Always / Empty | **missing** | — | none | — |
| M6 | p.60 | MIDI Sync In: Off / MIDI Clock / MTC | **missing** | mpc-core `midi` parser (main) | test `aftertouch_cc_and_clock_pass_through_unmapped` | clock bytes are parsed and dropped |
| M7 | p.60 | MIDI Sync Out: Off / MIDI Clock / MTC | **missing** | — | none | — |
| M8 | p.60 | MIDI Thru | **missing** | — | none | — |
| M9 | p.60 | Receive Program Change: Off / Sequence (selects sequences) | **missing** | mpc-core `midi` parser (main) | test `channel_messages_parse` | parsed, not mapped |
| M10 | p.15, 61 | SYNC OUT 5 V clock pulse: CV/Sync Out on/off, Base 1-8 PPQN, Division 1-24 | **needs hardware** | — | none | needs a DC-coupled output; see decisions |
| M11 | p.15, 60 | MIDI notes play the pads with velocity, and record into sequences | **done** | mpc-core `midi`; mpc-audio `midi`, second command ring (main) | tests `midi_hits_sound_through_the_engine_without_a_ui_frame`, `the_default_map_puts_note_36_on_pad_1` | hits enter the same engine command as a touch, so they record; the note map (36 = pad 1) is mpc-rs's own, the guide gives none |
| M12 | p.15, 20 | Poly aftertouch drives pad pressure | **missing** | mpc-core `midi` parser (main) | test `aftertouch_cc_and_clock_pass_through_unmapped` | parsed, not mapped (E4) |

## Where the device and term-mpc differ

Every row term-mpc marks approximated or not possible in a terminal: what the guide says the device does, what term-mpc does, and what the desktop app should do to match the device. **do it**: build it as described. **decision**: needs the owner's call (questions below). **needs hardware**: cannot be matched in software.

| Row | Device (guide) | term-mpc | Desktop app should | Call |
| --- | --- | --- | --- | --- |
| F1 | POWER turns the device on and off; work is auto-saved and reloads at the last state (p.15, 62) | ctrl+q / ctrl+c quits | a quit control that saves, and reopening in the last state (J1, J22) | **do it** |
| F2 | USB-C powers and charges the device, carries audio and MIDI to a computer or phone, and gives file access to the card (p.15) | none | audio and MIDI through the OS devices, files on disk; appearing to other software as an audio or MIDI device is a choice (H3, H4) | **decision** |
| F3 | REC GAIN sets the recording level of the line-level AUDIO IN (p.15) | set the level in the OS | a digital input trim before the threshold and meters | **do it** |
| F4 | two 1/4" TRS inputs for microphone, instrument or line (p.15, 64) | the Mac's input devices | any input device, as a stereo pair or a single channel (R20) | **do it** |
| F5 | two line outputs; MAIN VOLUME sets their level (p.15) | the default output | an output device picker; MAIN VOLUME scales the mix | **do it** |
| F6-9 | MIDI IN/OUT on 1/8" TRS type A; SYNC OUT is a 5 V clock pulse for modular gear; PHONES mutes the speaker; the card is external storage reached through SD Card Access (p.15) | none | MIDI in and out over OS ports with the M1-M9 settings; the pulse needs hardware (M10); PHONES is the OS output; the card is a folder | **decision** |
| F11-12 | battery icon in four states and a charging icon (p.16) | none | nothing; the OS shows the computer's battery (H7-H9) | **needs hardware** |
| F14 | meters show the main output, or the input source while recording a sample (p.17) | one IN meter in the chassis | stereo output peaks from the engine, stereo input peaks from capture (R6) | **do it** |
| F15-16 | built-in speaker plays when nothing is plugged in and is muted while the built-in microphone records; built-in condenser microphone (p.17) | the Mac's speaker and microphone | default to the computer's built-in devices; mute the output while monitoring the built-in microphone (R22) | **do it** |
| F17 | hold SHIFT for second functions; the Shift icon marks pages with more parameters (p.17) | tab arms it; held only where releases are reported | a true hold by touch, mouse and key; keep a sticky option for one-handed use | **do it** |
| F21 | absolute knobs; when a knob does not match the value an arrow beside the parameter name shows the way to turn (p.18) | keys are relative; takeover on mouse drags only | absolute drag over the knob's 270° travel and MIDI CC, with takeover (P64) and arrows (P65) | **do it** |
| F22 | absolute fader; its LED brightness shows the parameter's value, and control returns when the LED starts changing again (p.18, 58) | keys and mouse drag; the LED shows the value | keep the absolute drag; add targets (P61-P63), takeover (P64) and LED brightness (P71) | **do it** |
| F23 | hold ERASE for samples, events, sequences, automation; SHIFT+ERASE starts COPY, which completes when SHIFT and COPY are released (p.18-19) | COPY completes on a second ERASE or a push | complete COPY on release (P59, S61) | **do it** |
| F24 | hold NOTE REPEAT to engage it until released (p.19) | held only where releases are reported | true hold (S36) | **do it** |
| F25 | hold PAD BANK + PADS 1-8 jumps to a bank; the bank is shown beside MAIN VOLUME (p.19) | held only where releases are reported | true hold (P3); bank letter from the engine (P70) | **do it** |
| F28 | 16 velocity-sensitive RGB pads with poly aftertouch (p.20, 64) | key = 100; mouse height = velocity, vertical drag = pressure | velocity and pressure from touch force or contact area where the platform reports it (egui touch force; evdev ABS_MT_PRESSURE / TOUCH_MAJOR on Linux), else from where the finger lands; MIDI velocity and poly aftertouch (M12) | **do it** |
| F35 | hold MUTE to engage it until released (p.21) | held only where releases are reported | true hold (P47) | **do it** |
| FP4 | count-in of one bar, heard only when the metronome is On or Record; a 1234 icon shows it (p.40) | the count-in clicks even with the metronome Off | follow the metronome setting (S27) and draw the icon (S65) | **do it** |
| FP8 | MIDI Configuration: MIDI and CV settings, takeover, factory resets (p.20, 60-61) | takeover settings and resets only | every row (M1-M9, J18-J20); CV rows need hardware (M10) | **do it** |
| FP16 | Project: load, save, new, and SD Card Access to the card from a computer (p.20, 62-63) | projects/ folder | projects and samples in folders; no separate card mode (J24, J27) | **decision** |
| FS | Shift icon on pages whose K or B controls have SHIFT parameters (p.17) | ⇧ after the K1-K3 row | draw the icon on the graphical display | **do it** |
| P3 | hold PAD BANK + PADS 1-8 jumps (p.19) | held only with key releases; else a ~0.5 s window | true hold | **do it** |
| P8 | Zoom: Start, Zoom: End and Zoom: Loop, each 0-100 % at its own point (p.25) | one shared zoom | a zoom per point on a graphical waveform | **do it** |
| P30 | Note On plays only while the pad is held (p.32) | only where releases are reported | already true on main for touch, mouse and keys | **do it** |
| P47 | hold MUTE engages it until released (p.34) | held only with key releases | true hold | **do it** |
| P57 | hold SAMPLE + pad selects and shows a sample without playing it (p.24) | held only with key releases | true hold | **do it** |
| P59 | SHIFT+COPY, tap destination pads (red, tap again to deselect), release to copy (p.19) | a second ERASE or a push completes it | complete on release | **do it** |
| P62 | fader targets Pad Volume, Pad Pan, Pad Tune (semitones), Pad Amp Attack, Pad Amp Decay/Release, Pad Filter Cutoff, Kit Volume (p.58) | Decay/Release labelled DECAY | the guide's names; Decay or Release by the pad's playback mode | **do it** |
| P64 | absolute knobs and fader; Pickup, Scaled or Instant; Scaled is the default for Parameter and Knob FX takeover, Pickup for the fader (p.18, 61) | takeover on mouse drags only | absolute drags and MIDI CC with the three modes and the guide's defaults | **do it** |
| P65 | an arrow beside a knob's parameter name; the fader has no arrow, its LED brightness shows the value (p.18, 58) | arrows beside the knobs and ▲/▼ beside the fader; LED shows the value | arrows for knobs; LED brightness for the fader (P71), no fader arrows | **do it** |
| C5 | K1 moves the slice Start within the slice (p.31); slice 1 is not described | on slice 1 moves the pad's Start | keep: the guide is silent on slice 1 | **do it** |
| C20 | ERASE + pad removes a slice, merging it into the previous one (p.32); slice 1 is not described | slice 1 merges into the next | keep: the guide is silent on slice 1 | **do it** |
| R1 | K1 Source: Mic, Rear (stereo), Rear L, Rear R, Resample, USB (stereo), USB L, USB R (p.37) | the Mac's inputs, system audio, Resample | input device with a stereo pair or one channel (R20), plus Resample | **do it** |
| R2 | K2 Free (no set length) or Seq; at most 20 minutes per sample (p.37, 65) | Free stops at 30 s | Free up to the device's 20 minutes (R24); Seq is missing (R12) | **decision** |
| R6 | the meters show the input source level while recording (p.17) | one IN meter | stereo input meters on the graphical display | **do it** |
| R13 | SHIFT+SAMPLE RECORD retrieves the last 25 s of the selected source to the next free pad (p.23, 38); the specifications say 30 s (p.65) | only while Sample Record or Input Config is open, monitoring, or a take runs | a ring of the chosen input; keeping it always means the input is open whenever the app runs | **decision** |
| S5 | hold SEQ and press SAMPLE (or the reverse); both buttons flash; either button exits (p.40) | lit, not flashing; held only with key releases | true hold and flashing lights | **do it** |
| S12 | hold B1: the ENCODER sets BPM, a push switches whole numbers and decimals, letting go closes the window (p.39) | B1 opens a window, B1 again closes it | true hold | **do it** |
| S20 | a Note On pad plays while held (p.22) | only where releases are reported | already true on main | **do it** |
| S27 | the count-in is heard only with the metronome On or Record (p.40) | clicks even with the metronome Off | follow the metronome; this departs from the term-mpc goldens, so add a case | **do it** |
| S30 | hold ERASE and hold a pad while playing (p.18) | tapped ERASE erases at once | already true on main | **do it** |
| S33 | automation "including" Volume, Tuning, Pan, Amp and Filter Envelope (except Decay From), Vel Sens and Offset, by K1-K3 or the fader (p.41) | Cutoff and Reso recorded too | Cutoff is a fader target (P62), so fader moves on it need recording; Reso is outside the list | **decision** |
| S36 | hold NOTE REPEAT (p.19) | held only with key releases | true hold | **do it** |
| S61 | COPY of a sequence completes when SHIFT and COPY are released (p.19) | a second ERASE or a push | complete on release | **do it** |
| E4 | the more pressure on the pad, the more effect (p.47) | mouse height and vertical drag; a key is full | touch force or area where reported, MIDI poly aftertouch, else drag (F28) | **do it** |
| E5 | B1 latches an effect at its amount; select the pad and press B1 again to release it (p.47) | B1 latches all; a tap releases one | per-pad latch | **do it** |
| E9 | "16 different effects" (p.46): pad 1 Empty and 15 on pads 2-16; none named | term-mpc's own 15 | keep term-mpc's set | **decision** |
| E12 | Quantize starts the effect at the nearest time division; which division is not said (p.50) | fixed 16th | use the sequence's Q | **decision** |
| E13 | KNOB FX lights and briefly shows the current effect; press again to disengage (p.51) | opens the page and stays | toggle and flash the effect name | **do it** |
| E19 | B2 enables Knob FX on all pads at once (p.51) | a second B2 turns all off | B2 sets all on | **do it** |
| J14 | B2 switches the internal drive and a microSD card, which opens at a Samples folder the device created (p.36) | built-in samples/ and a USER tree | bundled content and a user folder (J23) | **decision** |
| J17 | MIDI Port, In and Out Channel, Pad MIDI In and Out, Sync In and Out (Clock or MTC), Thru, Receive Program Change, CV/Sync Out, Base and Division, three takeover settings, two factory resets (p.60-61) | takeover and resets only | all rows; the CV rows need hardware | **do it** |
| J19 | RESET FACTORY SETTINGS returns every setting to factory defaults and restarts (p.61) | resets takeover, input, intro | reset the app's settings and reload | **do it** |
| J20 | RESET FACTORY DATA deletes all internal user content, including the current project, restores factory content and restarts (p.61) | deletes only files the app wrote | delete only the app's own data folder | **decision** |

Decisions:

- H3, H4, F2: should the app appear to other software as a MIDI or audio device, as the device does over USB? Recommendation: a virtual MIDI in/out port where the OS supports one (macOS, Linux); no virtual audio device.
- M6, M7, M10, F6-9: how far to go on sync? Recommendation: MIDI Clock in and out first, MTC later; no analogue pulse (it needs a DC-coupled output).
- FP16, J14, J23, J24, J27: which folders stand in for internal storage and the card? Recommendation: bundled content as internal; one user-chosen folder as the card, with a Samples folder created inside it; projects saved in either.
- R2, R24: how long may a take run? Recommendation: the device's 20 minutes, written to disk as it records rather than held in memory.
- R13: 25 s (Operation chapter) or 30 s (specifications), and may the input stay open whenever the app runs so Recall always works? Recommendation: 25 s; keep the ring only while a sampling screen is open, unless the user turns on an always-listening setting.
- R22: mute the output while monitoring the computer's built-in microphone, as the device mutes its speaker? Recommendation: yes when both are the built-in devices, otherwise leave the output on.
- S33: record fader moves on Cutoff, and keep Reso? Recommendation: record Cutoff (it is a fader target), drop Reso to match the list.
- E9: which 15 Flex Beat effects? Recommendation: keep term-mpc's set; the guide names none.
- E12: which division does Flex Beat Quantize use? Recommendation: the sequence's Q.
- J20: what may Reset Factory Data delete on a computer? Recommendation: only the app's own data folder, never user-chosen folders.
- J25: which import formats beyond WAV? Recommendation: mp3, aif/aiff, flac and ogg through one decoding crate (a new dependency); .snd, .s1s and .s3s only if wanted.
- H1: an in-app update check, as the device checks firmware? Recommendation: no; ship releases through the usual package channels.
- H11: mix at 44.1 kHz like the device, or at the output device's rate as now? Recommendation: keep mixing at the output device's rate, which avoids a second resampling stage and matches the term-mpc renders; takes stay 24-bit 44.1 kHz as on the device (R23).
- F28: what velocity does a touch give on a screen that reports neither force nor contact area? Recommendation: keep velocity from where the finger lands, with a per-screen calibration.
- Note Repeat divisions are not named in the guide. Recommendation: keep the eight in `mpc-core::timing` (1/4 to 1/32 with triplets).

## What term-mpc's table had wrong or left out about the device

- Pages: every row's cited page was checked against the guide's text, and each describes its row, with two exceptions. G6 had no page; -/+ browsing the song list is on p.44, now cited. C23 (slice hits record into sequences) cites p.31, which only says pads trigger slices; recording them follows from how sequences record pads. J9 (term-mpc's old state file) is term-mpc's own and has no page.
- P65 and the fader: term-mpc marks P65 approximated because its fader LED "shows its value, not the takeover", and adds ▲/▼ arrows beside the fader. On the device the value LED is the takeover indicator: its brightness stops changing until the fader picks the value up, then changes again (p.18, 58). The fader has no arrows; only the knobs do.
- P8: the three zooms are separate parameters, each 0-100 % at its own point (p.25); term-mpc's notes treated how they interact as unspecified and shared one zoom.
- J17: MIDI Configuration has twelve MIDI and CV rows besides takeover and the resets (p.60-61). term-mpc's note names only port, channel, sync and CV, leaving out MIDI Out Channel, Pad MIDI In and Out, Thru, Receive Program Change, MTC, and the CV Base and Division settings.
- J19, J20: the guide calls them Reset Factory Settings and Reset Factory Data; both restart the device, and Data also restores factory content and removes the current project (p.61).
- R1: the device has eight sources, including single channels of the rear inputs and of USB audio (p.37), not three.
- R13: the guide is inconsistent: 25 s in the Features and Sample Record chapters (p.23, 38), 30 s in the specifications (p.65).
- S33: the guide's automation list is introduced with "including" (p.41), so Cutoff by fader may be in scope; term-mpc's extra Reso is not in the list.
- E9: the guide counts 16 Flex Beat effects, Empty included (p.46).
- Import formats: the guide adds .snd, .s1s and .s3s to term-mpc's list and limits import to 16 or 24-bit files at 44.1, 48 or 96 kHz (p.65).
- Limits term-mpc's table has no row for: 20 minutes per sample, 32 stereo voices, 2 GB memory, 8 GB storage, 960 PPQ, 44.1 kHz 32-bit float processing, 24-bit 44.1 kHz recording (p.64-65).
- Device behaviours term-mpc's table omits, now rows here: encoder navigation of the Sample Mode knobs (P66), Pitch warp disabling tune (P67), Loop Lock default (P68), CHOP back to Trim (P69), bank letter (P70), fader LED (P71), Knob FX holding the knobs (E31), single-channel sources (R20), shared record settings (R21), speaker mute while sampling (R22), input effects in real time (R25), sequence display icons (S65), SEQ RECORD flashing (S66), SAMPLE while armed (S67), Step Edit's other controls (S68), sequence pad lights (S69), Time Correct pad lights (S70), shared Q and Swing (S71), Song pad lights (G14), Knob FX pad lights (E30), name entry (J21), startup project (J22), card browser and access (J23, J24, J27), firmware, USB, power, battery, outputs, lights and limits (H1-H16), and every MIDI and sync setting (M1-M12).
- Not given rows (no behaviour to match): box contents, support and registration (p.3), the connection diagram (p.5, covered by the connector rows), dimensions and weight (p.64), trademarks (p.66). H14 records that the device cannot open the vendor's desktop projects either; it is counted done because there is nothing to build.

## Gap list, in build order

Sections run in order; each line names the rows it closes.

### 1. Wire engine features into the panel: the base

1. Give the panel an engine-backed model in place of the demo and route pads, transport, MIDI and SAVE through it. (FL FD F18 F19 F20 P24-P27 P48 P49 P70 H16)
2. Install the effects chain in the app's engine and send it the project's effect settings. (E1-E3 E6-E11 E13-E29 F31 F32 FP5)

### 2. Device-vs-terminal upgrades, before any new screen (the screens are built on these)

1. Graphical display in place of the 48x12 character grid: real waveforms with Start/End/Loop markers and a zoom per point, greyed muted pads, Mix meters, shift icon, sequence display icons. (F10 P8 P23 P28 P29 C7 C8 FS S65)
2. Pad input that carries velocity and pressure: touch force or contact area where reported, position as fallback; pressure drives Pad FX; MIDI velocity and poly aftertouch through the same path. (F28 E4 M12)
3. True holds for SHIFT, PAD BANK, MUTE, NOTE REPEAT, SAMPLE, SEQ + SAMPLE, TAP + encoder, B1 BPM; COPY completes on release. (F17 P3 P47 P57 S5 S12 S36 F23 P59 S61)
4. Absolute knobs and fader with Pickup / Scaled / Instant (guide defaults), knob arrows and fader LED brightness; MIDI CC to K1-K3 and the fader. (F21 F22 P64 P65 P71 J18 H13)
5. Engine output and input peaks to stereo meters; input meters replace output meters while sampling. (F14 R6)

### 3. Wire engine features into the panel: screens

1. Pad banks A-H on the grid with PAD BANK and SHIFT+PAD BANK. (P1 P2 F25 J26)
2. Sample Mode pages: B1-B3 tabs, K1-K3 / SHIFT+K and the encoder editing every pad parameter live, icons from real pad state, MAIN VOLUME. (P4-P21 P30-P45 P66-P69 F29 F34 FP15 F13)
3. MUTE mode and SHIFT+MUTE. (P46 P50 F35)
4. Sequence Mode screen: Q, time signature, RT Swing, metronome level, SEQ/GBL, Rec Quantize, playhead by encoder, BPM by TAP + encoder; sequence pads lit and flashing. (S8-S11 S13-S16 S29 S71 S2 S4 S69 F30 FP10)
5. NOTE REPEAT with B1-B3 divisions and triplets. (S35 S37-S39 F24)
6. Automation recorded from K1-K3 and the fader; Note On set from the panel so held lengths record. (S33 S20)
7. Time Correct screen with lit pads. (S44-S51 S70 FP14)
8. Chop screen, slice editing and Manual marks; NOTE ON toggle. (C1-C23 F33)
9. 16 Levels, Full Level, Normalize, Trim, ERASE + pad erases the sample, Save Sample. (P22 P51-P56 P58 P60 J16 F36 FP1 FP13)
10. Sample Record screen over the capture API: source, threshold and indicator, monitor, take on a pad, Resample. (R1 R3-R9 R14 R23 F4 F37)
11. Pad FX, Flex Beat, Knob FX (with its pad lights, holding K1-K3 while engaged), FX SELECT and Compressor screens. (E30 E31)
12. Song screen with lit sequence pads, export, SHIFT+PAD 11 Resample. (G1-G4 G7-G12 G14 R15 FP11 FP12)
13. MIDI Config screen over the existing map (port, channel, Pad MIDI In). (J17 FP8 M1 M2 M4)

### 4. Device-vs-terminal upgrades on the screens

1. Transport on the panel as the device has it: PLAY from start, SHIFT+PLAY continue, SHIFT+SEQ REC Recall, SHIFT+TAP metronome, SHIFT+PAD 4 count-in following the metronome, SHIFT+−/+ UNDO/REDO, SEQ + pad selects (queued while playing), SEQ RECORD flashing, SAMPLE while armed. (F39 S25 S60 S26 S27 FP4 S62-S64 F19 S1 S3 S12 S66 S67)
2. Per-pad Pad FX latch, KNOB FX toggle with flash, B2 All Pads, Flex Beat quantize to the sequence's Q. (E5 E12 E13 E19)
3. Audio I/O: input and output pickers, single channels and pairs, digital input trim, output mute while monitoring the built-in mic, quit that saves; stream long samples from disk. (F1 F2 F3 F4 F5 F15-16 R1 R17 R20 R22 H5 H6 H11 H15)

### 5. Missing features

1. Sequence length K1 (stepped and any), Half/Double Seq, Half/Double Speed. (S6 S7 S40-S43 FP2/3 FP6/7)
2. ERASE + pad erases the whole sequence in Sequence Mode; ERASE + control erases automation. (S32 S34)
3. COPY of pads and sequences. (P59 S61 F23)
4. Step Edit, with its length, Q, time signature and BPM controls. (S52-S59 S68 F30)
5. Sample Record: Seq length and start at the loop end, chop by tapping other pads, landing mode, Monitor Auto, Recall ring, 20-minute takes written to disk as they record. (R2 R5 R10-R13 R24 H12 F37)
6. Input Config with shared record settings and Rec Input Effects; Knob FX on live inputs. (R16-R19 R21 R25)
7. Fader menu, targets and on/off. (P61-P63 FP9 F22)
8. Name entry as the guide describes it. (J21)
9. Project menu: Load demos, kits (samples only), user; Save with a name; New; auto-save and reopen at the last state; startup demo. (J1-J7 J22 J27 FP16)
10. Sample browser with internal and card trees and auto-preview. (J10-J15 J23 J24 F26)
11. Import formats beyond WAV. (J25)
12. Song list browsing and export cancel. (G5 G6 G13)
13. Reset Factory Settings and Reset Factory Data. (J19 J20)
14. MIDI out, Out Channel, Pad MIDI Out, Thru, Sync In and Out, Program Change to sequences. (M3 M5-M9 F6-9)
15. A virtual MIDI device for other software; an update path. (H3 H4 H1 F2)

### 6. Verification on real devices (alongside every step above)

1. Measure touch-to-sound latency and the granted buffer (aim: an output buffer under 10 ms); finger drumming without underruns. (F28 F5)
2. Three or more fingers through the direct touch path on Linux; touchscreens on macOS and Windows; build and run Windows. (F28)
3. Listening checks: effects tone, time-stretch, metronome, monitoring and takes from a real microphone. (E1-E29 P44 R3-R9)
4. A MIDI controller: notes, velocity, aftertouch, CC, clock. (F6-9 J17 M11)
5. Try the transport bar and sequencer on a device; each row marked engine only gets an app-level test once wired. (all engine only rows)
