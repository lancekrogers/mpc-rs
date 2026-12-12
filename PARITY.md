# Device parity

How mpc-rs measures up to the device as its user guide (v1.3.0) describes it. The rows start from term-mpc's `PARITY.md`, with the same IDs and guide pages, so the two tables line up; rows that table omits were added from the guide. The goal is the device, not term-mpc: where term-mpc had to compromise for a terminal, this table says what the desktop app should do instead.

## Status values

- **done**: works end to end in the app as the guide describes, and a test drives it through the panel model or the panel input and checks the result.
- **reachable, untested**: built, and a panel control reaches it, but no test drives it through the panel model (`panel/engine/tests`) or the panel input (`panel/input_tests.rs`, `panel/direct_tests.rs`); the note names the control and what no test checks. Engine tests or goldens may still cover the behaviour underneath.
- **engine only**: implemented and tested in `mpc-core` or `mpc-audio`, but nothing in the app's UI reaches it yet. A behaviour that plays correctly when a project file sets it, but that no control can set, is engine only.
- **UI only**: drawn in the panel but not connected to the engine.
- **approximated**: differs from the guide; the note says how. Used when the implemented behaviour itself differs, even if it is engine only; the note then says so.
- **missing**: not built anywhere.
- **needs hardware**: impossible without physical hardware the app does not have.

One status per row. When a row has both an engine part and a panel control that reaches it, it is reachable, untested until a model test drives it, then done. A row whose built behaviour differs from the guide stays approximated even when the panel reaches it. A Features row with several functions takes the status of its primary function; the note covers the rest.

## What was read

- The guide, v1.3.0, front to back. Every cited page was checked against the guide's text; the Device column of the differences section and every added row come from the guide itself.
- `main` at `e8208ef`. The panel is the app's default window and runs over the engine model (`crates/mpc-app/src/panel/engine`): pads, transport, MIDI and every mode and screen act on the real engine, and the graphical display is filled from it. The demo model remains behind `--panel-demo`; the old pad grid is `--simple`.
- A row is done only when a panel control reaches the behaviour, it behaves as the guide says, and a test drives it through the engine model (`panel/engine/tests`) or the panel input (`panel/input_tests.rs`) and checks the result. A row the panel reaches but no such test checks is reachable, untested, and its note says "no model test drives it" or names what is not asserted. The 68 rows moved there (48 from engine only, 20 from missing) were sorted by their notes at `8d9eb8f`; eight approximated rows whose notes also say no model test drives them stay approximated, and P69 stays engine only because its note describes a different return page from the guide's.
- Tests and fixture cases are cited by name from the code. They were not run for this table. Fixture sets: `fixtures/golden` (pad playback), `fixtures/sessions` (sequencer), `fixtures/seqedit.json`, `fixtures/projects`, `fixtures/golden-chop`, `fixtures/golden-fx`, `fixtures/golden-song`. All are term-mpc renders; they prove parity with term-mpc, not with the device.
- Nothing was checked on a real device except this: on one Linux touchscreen laptop, pads play with two fingers at once and feel immediate. Latency was not measured. No effect, take or sequence has been checked by ear. Every done row rests on tests over a null audio backend; the panel has not been tried on a device, with a MIDI controller or with a real microphone.

## Count

| Status | term-mpc's rows | Rows added from the guide | Features chapter rows |
| --- | --- | --- | --- |
| done | 177 | 31 | 37 |
| reachable, untested | 0 | 0 | 0 |
| engine only | 36 | 2 | 1 |
| UI only | 0 | 0 | 0 |
| approximated | 15 | 16 | 13 |
| missing | 5 | 4 | 0 |
| needs hardware | 0 | 5 | 1 |
| **total** | **233** | **58** | **52** |

The Features rows are counted one per table row (term-mpc counts some of them differently).

## Features chapter, control by control (guide pp.15-23)

| ID | # | Control | Primary function | SHIFT function | Status | Where | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| F1 | 1 | POWER | power on/off | — | **approximated** | window close; panel QUIT (main) | quitting saves an open project folder without asking (test `changes_save_by_themselves_and_quitting_saves`); the app reopens at its last state only when started with the same `--project` (J22) |
| F2 | 2 | USB-C | power, audio/MIDI, files | — | **approximated** | OS audio and MIDI devices, files on disk | audio through cpal; MIDI in and out through midir, or the app's own virtual ports when MIDI Port is USB (macOS and Linux, from the next launch); no USB device mode, no power or charging (H2-H4) |
| F3 | 3 | REC GAIN | analogue input level of the rear inputs | — | **approximated** | mpc-audio `capture`; panel `engine::settings`, `engine::record` (main) | a digital trim, -24 to +24 dB on the Settings page (Rec Gain), applied to the input before the meter, threshold, take and monitor, and kept with the project (test `rec_gain_in_settings_scales_the_input_before_the_meter_and_the_take`); it cannot raise an input that clips before it reaches the app |
| F4 | 4 | AUDIO IN | line/mic input | — | **approximated** | mpc-audio `input`, `input_list`; panel Settings and Sample Record (main) | the computer's input devices, chosen on the Settings page (SETTINGS button, Input Config B2, MIDI Config B3) or with `--input`, and kept in the project by the host's device id with its label as a fallback (tests `equal_labels_resolve_to_the_device_picked_by_id_and_the_next_take_uses_it`, `the_laptop_listing_offers_the_system_default_and_the_codec_only`); on Linux the list is the system default plus hardware capture devices; K1 Source picks a stereo pair, one channel or Resample (test `k1_walks_the_guide_sources_and_keeps_the_channels_in_the_project`) |
| F5 | 5 | AUDIO OUT | output | — | **approximated** | mpc-audio `output` (main) | plays through the default output device only; no output picker; heard on one Linux laptop |
| F6-9 | 6-9 | MIDI IN/OUT, SYNC OUT, PHONES, microSD | — | — | **approximated** | mpc-audio `midi`, `midi_out`; app `midi_link` (main) | MIDI IN plays pads and drives the MIDI Config rows (M rows); MIDI OUT sends pad notes (live and sequenced) and MIDI clock or time code (test `pad_midi_out_sends_live_hits_on_the_out_channel`); SYNC OUT's 5 V pulse needs hardware (M10); PHONES is the computer's output; folders stand in for the card |
| F10 | 10 | Display | menus and parameters | — | **done** | panel `gfx`, filled by `engine::paint` and `paint_lists` (main) | every screen is drawn graphically from the engine (tests `every_screen_fits_the_display`, `every_screen_renders_on_the_panel`); the waveform playhead, the live take waveform and the compressor's gain-reduction meter are fed from the engine (tests `the_waveform_shows_a_playhead_while_the_pad_plays`, `a_take_is_drawn_as_it_records`, `the_compressor_screen_meters_its_gain_reduction`); every list scrolls to keep its highlight shown, and its rows are tapped, dragged and wheeled through like the ENCODER (tests `settings_down_and_the_wheel_reach_every_row_and_leave_the_input_alone`, `every_other_list_selects_with_the_arrows_the_wheel_and_a_tap`) |
| F11-12 | 11-12 | Battery, Charging icons | — | — | **needs hardware** | — | the app has no battery of its own (H7, H8) |
| F13 | 13 | MAIN VOLUME | output level | — | **done** | panel MAIN VOLUME; mpc-core `Mixer::set_main_volume` (main) | a drag scales the output and is saved with the project (test `trim_sample_writes_a_new_file_and_main_volume_scales_the_output`); golden `main_volume_half` |
| F14 | 14 | Meters | output level; input level while recording | — | **approximated** | panel meters from the engine's peaks and the capture meter (main) | stereo output peaks with a held peak (test `meters_follow_the_output_and_hold_the_peak`); while sampling the input replaces them, but one input level drives both bars (test `sample_record_takes_a_fake_input_onto_a_tapped_pad`) |
| F15-16 | 15-16 | Speaker, Microphone | — | — | **approximated** | OS devices | the computer's speaker is the default output; its microphone is an input for Sample Record |
| F17 | 17 | SHIFT | hold for secondary functions | — | **done** | panel `engine::holds` (main) | a true hold by touch, mouse and key; a quick tap latches SHIFT for the next control (test `shift_is_held_or_latched_by_a_tap_and_shift_pad_runs_the_printed_function`) |
| F18 | 18 | ENCODER | navigate, adjust, push | — | **done** | panel (main) | turn and push reach every screen that uses them (tests `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live`, `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing`); a drag turns it, a touch pushes it (test `a_touch_on_the_encoder_pushes_it_and_a_drag_turns_it`) |
| F19 | 19 | -/+ | decrease/increase, list down/up | UNDO / REDO | **done** | panel (main) | -/+ adjust and browse; SHIFT+− and SHIFT++ undo and redo (test `play_continue_and_undo_redo_of_a_take`) |
| F20 | 20 | B1-B3 | page and function buttons | per screen | **done** | panel (main) | each screen's B1-B3 (tests `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live`, `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing`) |
| F21 | 21 | K1-K3 | parameters; arrows toward the value | per screen | **done** | panel `engine::takeover` (main) | absolute drag with takeover and arrows (test `a_knob_keeps_its_position_on_a_new_page_and_meets_the_parameter_scaled`); MIDI CC reaches K1-K3 (test `cc_70_turns_k1_through_its_takeover`) |
| F22 | 22 | FADER | pad volume by default; Step Edit timing | (PAD 9 picks the target) | **approximated** | panel `engine::menus`, `takeover` (main) | Pad Volume by default, targets from SHIFT+PAD 9, Pickup takeover and the LED (tests `the_fader_moves_its_target_and_turns_off`, `the_fader_picks_up_a_new_pad_only_when_it_passes_its_value`); in Step Edit the fader nudges the picked event (S56) |
| F23 | 23 | ERASE | erase sample / events / sequence / automation | COPY | **approximated** | panel `engine::pads`, `controls` (main) | held ERASE + pad erases a sample, a pad's events or a sequence (tests `erase_held_with_a_pad_erases_its_sample_and_undo_brings_it_back`, `half_double_erase_copy_and_time_correct_edit_the_sequence`); COPY completes on release (test `copy_completes_when_shift_and_erase_are_let_go`); erasing automation is missing (S34) |
| F24 | 24 | NOTE REPEAT | repeat at the division, B1-B3 division, hold | TRIPLET | **done** | panel; mpc-core `Seq::note_repeat` (main) | a tap latches, a hold is momentary, B1-B3 pick the division, SHIFT the triplets (test `note_repeat_latches_holds_and_b_buttons_pick_divisions`) |
| F25 | 25 | PAD BANK | next bank; hold + pad 1-8 jumps | previous bank | **done** | panel; mpc-core `kit` (main) | test `pad_banks_cycle_jump_by_hold_and_reach_all_128_pads` |
| F26 | 26 | SAMPLE SELECT | browser | SAVE SAMPLE | **approximated** | panel `engine::menus` (main) | a flat list of the project's samples, no folders (J10; test `sample_select_puts_a_project_sample_on_the_pad`); SAVE SAMPLE asks for a name, then B3 Do It saves (J16) |
| F27 | 27 | TAP TEMPO | tap a tempo; hold + ENCODER | METRO | **done** | panel; mpc-app `transport` (main) | taps set the tempo, SHIFT cycles the metronome, hold + ENCODER sets the BPM (test `tap_tempo_metronome_count_in_and_hold_tap_encoder`) |
| F28 | 28 | PADS | velocity-sensitive pads with aftertouch | functions under each pad (below) | **approximated** | panel `input`, `expressive`; `touch`; MIDI (main) | velocity from touch force where the platform reports it, else from where the finger lands (top = loud); pressure from force or a mouse slide (tests `a_pressed_pad_reports_its_pressure_first_and_while_the_mouse_slides_up`, `pad_fx_takes_the_press_pressure_and_follows_it_until_release`); MIDI velocity and poly aftertouch (test `poly_aftertouch_presses_pad_fx_on_the_pad_its_note_holds`); force and contact area are unverified on a device; two fingers verified on one Linux laptop; on Linux the panel also reads the touchscreen directly, for three or more fingers on every control and for contact area (synthetic tests `three_and_four_fingers_play_four_pads_while_the_compositor_cancels_window_touches`, `contact_size_from_the_device_sets_velocity_and_pressure_on_the_panel`), not yet tried on a device |
| F29 | 29 | SAMPLE | Sample Mode; hold + pad selects | INPUT CONFIG | **done** | panel Sample Mode (main) | Sample Mode pages (P4-P21); hold + pad selects (test `hold_sample_and_press_a_pad_selects_without_playing`); INPUT CONFIG (test `sample_record_takes_a_fake_input_onto_a_tapped_pad`) |
| F30 | 30 | SEQ | Sequence Mode | STEP EDIT | **done** | panel `engine::seq`, `stepedit` (main) | tests `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing`, `step_edit_steps_selects_nudges_and_erases_events` |
| F31 | 31 | PAD FX | Pad FX | FLEX BEAT | **done** | panel `engine::fx`; mpc-core `fx` (main) | PAD FX and FLEX BEAT open their pages (test `pad_fx_holds_compressor_and_flex_beat_reach_the_engine_and_save`) |
| F32 | 32 | KNOB FX | Knob FX on/off | FX SELECT | **done** | panel `engine::fx`; mpc-core `fx::knob` (main) | KNOB FX toggles the loaded effect; FX SELECT loads one (test `knob_fx_engages_from_any_screen_and_k1_k3_edit_it`). Added: KNOB FX held and the encoder, Up/Down or a list move turned steps the loaded effect from any screen and names it, leaving it on or off as it was; the wheel over KNOB FX steps it without a hold (tests `holding_knob_fx_and_turning_picks_the_effect_and_leaves_on_or_off_as_it_was`, `the_wheel_over_knob_fx_and_list_moves_while_held_step_it_too`, `shift_knob_fx_still_opens_fx_select_and_its_encoder_moves_the_list`) |
| F33 | 33 | CHOP | Chop | NOTE ON | **done** | panel `engine::chop`; mpc-core `chop` (main) | test `chop_slices_the_pad_and_pads_play_and_edit_slices`; NOTE ON is SHIFT+CHOP, no model test drives it (P30) |
| F34 | 34 | LOOP | loop | REVERSE | **done** | panel; mpc-core `mixer`, `voice`, `pad` (main) | LOOP toggles the selected pad (test `trim_page_moves_start_end_with_loop_lock_and_zoom`); REVERSE is SHIFT+LOOP, no model test drives it (P32) |
| F35 | 35 | MUTE | mute mode; hold | UNMUTE ALL | **done** | panel (main) | test `mute_latches_on_a_tap_and_is_momentary_when_held` |
| F36 | 36 | 16 LEVELS | 16 Levels | TYPE | **done** | panel; mpc-core `levels` (main) | test `sixteen_levels_and_full_level_play_the_selected_pad`; TYPE (SHIFT) is not driven by a model test (P52) |
| F37 | 37 | SAMPLE RECORD | Sample Record | RECALL | **done** | panel `engine::record`; app `capture` (main) | Sample Record (test `sample_record_takes_a_fake_input_onto_a_tapped_pad`); RECALL is approximated (R13) |
| F38 | 38 | SEQ RECORD | Sequence Record | RECALL | **done** | panel; mpc-app `transport`, mpc-core `seq` (main) | test `seq_rec_arms_play_counts_in_records_and_stop_keeps_the_take`; RECALL is SHIFT+SEQ RECORD, no model test drives it (S60) |
| F39 | 39 | PLAY | play from the start | CONTINUE | **done** | panel; mpc-app `transport` (main) | PLAY starts from the start, SHIFT+PLAY continues (test `play_continue_and_undo_redo_of_a_take`) |
| F40 | 40 | STOP | stop; double-press stops all audio | — | **done** | panel; mpc-app `transport` (main) | S23, S24 (tests `seq_rec_arms_play_counts_in_records_and_stop_keeps_the_take`, `double_stop_silences_everything`) |
| FP1 | PAD 1 | — | — | FULL LEVEL | **done** | panel; mpc-core `mixer/hits` (main) | P56; tests `sixteen_levels_and_full_level_play_the_selected_pad`, `shift_is_held_or_latched_by_a_tap_and_shift_pad_runs_the_printed_function` |
| FP2/3 | PAD 2 / 3 | — | — | HALF SEQ / DOUBLE SEQ | **done** | panel; mpc-core `seqtools` (main) | test `half_double_erase_copy_and_time_correct_edit_the_sequence` |
| FP4 | PAD 4 | — | — | COUNT-IN | **done** | panel; mpc-app `transport`; mpc-core `seq` (main) | SHIFT+PAD 4 toggles the count-in and the transport shows 1234 (test `tap_tempo_metronome_count_in_and_hold_tap_encoder`); it is heard only with the metronome On or Record (test `the_count_in_is_heard_only_when_the_metronome_is_on_or_record`) |
| FP5 | PAD 5 | — | — | COMPRESSOR | **done** | panel `engine::fx`; mpc-core `fx::compressor` (main) | opens the Compressor; B3 engages it (test `pad_fx_holds_compressor_and_flex_beat_reach_the_engine_and_save`) |
| FP6/7 | PAD 6 / 7 | — | — | HALF SPEED / DOUBLE SPEED | **done** | panel; mpc-core `seqtools` (main) | SHIFT+PAD 6 and 7 halve and double the speed |
| FP8 | PAD 8 | — | — | MIDI CONFIG | **done** | panel `engine::midi_config` (main) | tests `midi_config_rows_change_and_are_kept_in_the_project`, `midi_config_sets_the_takeover_modes_and_the_project_keeps_them` |
| FP9 | PAD 9 | — | — | FADER | **done** | panel `engine::menus` (main) | test `the_fader_moves_its_target_and_turns_off` |
| FP10 | PAD 10 | — | — | REC QUANTIZE | **done** | panel; mpc-core `seq` (main) | SHIFT+PAD 10 toggles Rec Quantize |
| FP11 | PAD 11 | — | — | RESAMPLE | **engine only** | panel `engine::record`; mpc-core `export::resample` (main) | SHIFT+PAD 11 opens Resample and a pad renders onto it; the model test only draws the page (R15) |
| FP12 | PAD 12 | — | — | SONG | **done** | panel `engine::song` (main) | G1-G14; test `make_a_song_from_pads_and_export_it_as_the_core_renders_it` |
| FP13 | PAD 13 | — | — | TRIM SAMPLE | **done** | panel `engine::sample` (main) | test `trim_sample_writes_a_new_file_and_main_volume_scales_the_output` |
| FP14 | PAD 14 | — | — | TIME CORRECT | **done** | panel `engine::seq` (main) | test `half_double_erase_copy_and_time_correct_edit_the_sequence` |
| FP15 | PAD 15 | — | — | WARP | **done** | panel; mpc-core `mixer`, `voice`, `pad` (main) | SHIFT+PAD 15 toggles Stretch / Pitch on the selected pad |
| FP16 | PAD 16 | — | — | PROJECT | **approximated** | panel `engine::project`; mpc-app `session` (main) | the Project menu saves, saves as, starts new and loads a folder beside the open one (test `project_menu_saves_as_starts_new_and_loads_another`); it needs a project folder (`--project`); folders stand in for the card |
| FL | — | Button lights | bright = active, dim = available, off = unavailable | SHIFT lights its functions red | **done** | panel lights from the engine model (main) | lit, on and dark come from engine state (tests `mute_latches_on_a_tap_and_is_momentary_when_held`, `buttons_with_nothing_to_do_are_dark_and_shift_shows_its_functions`); SHIFT held or latched sets the view's SHIFT flag, which draws the SHIFT names red |
| FD | — | Unavailable buttons dark (p.23) | a button with no function in this mode is off | — | **done** | panel `engine::view` (main) | CHOP, LOOP and 16 LEVELS are dark outside Sample Mode, and K1-K3, B1-B3 and the encoder are dark where a screen leaves them out (test `buttons_with_nothing_to_do_are_dark_and_shift_shows_its_functions`) |
| FS | — | Shift icon (p.17) | shows that a page has SHIFT parameters | — | **done** | panel `gfx` (main) | the knob row shows a SHIFT mark when the screen has SHIFT parameters, from the engine (test `the_knob_row_marks_pages_that_have_shift_parameters`) |

## Rows

Row IDs: P = pads and Sample Mode, C = Chop, R = Sample Record, S = Sequence Mode and recording, G = Song, E = effects, J = project and browser, H = hardware, I/O and limits, M = MIDI and sync. Rows past term-mpc's last ID in each group (P66, R20, S65, G14, E30, J21 on) and all H and M rows were added from the guide. Fixture cases are written as `<set> <case>`; `golden` is `fixtures/golden`, `session` is `fixtures/sessions`.

### Pads and Sample Mode

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| P1 | p.19 | 8 pad banks A-H; PAD BANK cycles | **done** | panel; mpc-core `kit`, `mixer` hold 128 pads (main) | test `pad_banks_cycle_jump_by_hold_and_reach_all_128_pads` | H wraps to A |
| P2 | p.19 | SHIFT+PAD BANK goes back | **done** | as P1 | test `pad_banks_cycle_jump_by_hold_and_reach_all_128_pads` | — |
| P3 | p.19 | Hold PAD BANK + pad 1-8 jumps | **done** | as P1 | test `pad_banks_cycle_jump_by_hold_and_reach_all_128_pads` | hold + pad 8 jumps to H without cycling |
| P4 | p.25 | B1 cycles Trim / Mix / Amp Env | **engine only** | panel Sample Mode; mpc-core `mixer`, `voice`, `pad` (main) | test `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live` | B1 reaches the pages; the model test asserts Trim to Mix, not Amp Env |
| P5 | p.27 | B2 cycles Tune / Play | **done** | as P4 | test `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live` | — |
| P6 | p.29 | B3 cycles Filter / Filt Env | **engine only** | as P4 | test `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live` | B3 reaches Filter and Filt Env; the model test reaches Filter only |
| P7 | p.25 | Trim: K1 Start, K2 End, K3 Loop | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `start_end_window`, `loop_point`, `loop_lock`; test `trim_page_moves_start_end_with_loop_lock_and_zoom` | K1 Start and K2 End are asserted through the model; K3 Loop is not |
| P8 | p.25 | Trim: SHIFT+K1/K2/K3 Zoom Start/End/Loop | **engine only** | panel Trim page; mpc-core `sample_edit::zoom_range`, `peaks` (main) | tests `waveform_peaks_and_zoom_match`, `each_point_keeps_its_own_zoom`, `trim_page_moves_start_end_with_loop_lock_and_zoom` | each point keeps its own zoom and the waveform follows it; the model test drives SHIFT+K1 only |
| P9 | p.25 | Mix: K1 Volume (-INF, -74..+6 dB) | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `volume_minus_9db`, `volume_neg_inf`; test `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live` | K1 lowers the volume and the pad plays quieter |
| P10 | p.25 | Mix: SHIFT+K2 Kit Volume | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `kit_volume_minus_6`; test `kit_and_main_volume_scale_the_output` | SHIFT shows KIT VOL on K2 (test `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live`) |
| P11 | p.25 | Mix: K3 Pan 50L-C-50R | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `pan_left`, `pan_right_25`; test `pan_is_equal_power_with_unity_centre` | reachable on MIX |
| P12 | p.26 | Amp Env: K1 Attack, K2 Decay (Release when Note On), K3 Vel Sens | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `amp_attack`, `amp_decay_from_start`, `note_on_release`, `vel_sens_64` | reachable on AMP ENV |
| P13 | p.26 | Amp Env: SHIFT+K2 Decay From | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `amp_decay_from_start`, `amp_decay_from_end` | reachable on AMP ENV |
| P14 | p.27 | Tune: K1 Semi (-24..24), K2 Fine (-90..90) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main) | golden `tune_semi_up_7`, `tune_semi_down_fine`; test `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live` | K1 Semi is asserted through the model; K2 Fine is not |
| P15 | p.27 | Tune: K3 Warp (Off, 50-200 %, Seq) | **done** | mpc-core `mixer`, `voice`, `pad` (main), `stretch` | golden `warp_stretch_150`, `warp_stretch_60_reverse`, `warp_seq_stretch`; test `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live` | — |
| P16 | p.27 | Tune: SHIFT+K3 # Beats | **done** | mpc-core `mixer`, `voice`, `pad` (main), `stretch` | golden `warp_seq_stretch`, `warp_seq_pitch` | reachable on TUNE |
| P17 | p.28 | Play: K1 Polyphony, K2 Mute Group, K3 Offset | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `mono_retrigger`, `mute_group`, `offset` | reachable on PLAY |
| P18 | p.28 | Play: SHIFT+K2 Pad Link | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `pad_link`; test `pad_link_plays_the_linked_pad_once_without_chaining` | reachable on PLAY |
| P19 | p.29 | Filter: K1 Cutoff, K2 Reso, K3 Type (no SHIFT params) | **engine only** | mpc-core `mixer`, `voice`, `pad` (main), `dsp` | golden `filter_*` (11 cases); test `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live` | K1 Cutoff and K2 Reso are asserted through the model; K3 Type is not |
| P20 | p.30 | Filt Env: K1 Attack, K2 Decay/Release, K3 Depth, SHIFT+K2 Decay From | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `filter_env_from_start`, `filter_env_from_end`, `filter_env_note_on` | reachable on FILT ENV |
| P21 | p.24 | SHIFT+B1 Loop Lock | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `loop_lock`, `loop_lock_ignores_loop_point`; test `trim_page_moves_start_end_with_loop_lock_and_zoom` | — |
| P22 | p.24 | SHIFT+B2 Normalize | **done** | mpc-core `sample_edit::normalize_sample` (main) | test `sample_edits_match_bit_for_bit` | SHIFT+B2 writes a normalized copy onto the pad |
| P23 | p.25 | Waveform with Start/End/Loop markers | **done** | panel `gfx::wave`, fed by `engine::paint`; peaks in `sample_edit::peaks` (main) | tests `trim_page_moves_start_end_with_loop_lock_and_zoom`, `chop_slices_the_pad_and_pads_play_and_edit_slices`, `the_waveform_shows_a_playhead_while_the_pad_plays` | the pad's own audio with Start/End/Loop markers; a playhead follows the pad's newest voice |
| P24 | p.32 | Note On icon | **done** | panel Sample screen, `engine::paint` (main) | test `shift_chop_makes_a_pad_note_on_so_it_stops_when_released` | drawn from the pad's Note On |
| P25 | p.33 | Loop icon | **done** | panel Sample screen, `engine::paint` (main) | test `trim_page_moves_start_end_with_loop_lock_and_zoom` | — |
| P26 | p.33 | Reverse icon | **done** | as P24 | test `shift_loop_reverses_the_pad` | drawn from the pad's Reverse |
| P27 | p.35 | 16 Levels icon | **done** | as P24 | test `the_16_levels_icon_follows_the_setting` | drawn from the 16 Levels setting |
| P28 | p.34 | Muted pad's waveform greyed | **done** | panel `gfx::wave` (main) | none | a muted pad's waveform is drawn in the muted colour |
| P29 | p.25 | Mix page shows volume and pan meters | **done** | panel `gfx::wave` (main) | none | Sample Mode draws the pad's volume and pan beside the waveform |
| P30 | p.32 | One Shot vs Note On (SHIFT+CHOP) | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `note_on_release`, `note_on_loop_release`; test `release_ends_note_on_voices_and_leaves_one_shots` | SHIFT+CHOP toggles One Shot / Note On on the selected pad; a Note On pad stops when released |
| P31 | p.33 | LOOP toggles loop | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `loop_point`, `loop_retrigger_stops`; test `trim_page_moves_start_end_with_loop_lock_and_zoom` | — |
| P32 | p.33 | SHIFT+LOOP Reverse | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `reverse`, `reverse_window` | SHIFT+LOOP toggles Reverse |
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
| P46 | p.34 | MUTE then pad toggles mute | **done** | panel; mpc-core `mixer`, `voice`, `pad` (main) | golden `pad_mute`; tests `muting_a_pad_fades_its_voices_and_stops_new_hits`, `mute_latches_on_a_tap_and_is_momentary_when_held` | — |
| P47 | p.34 | MUTE hold engages temporarily | **done** | as P46 | test `mute_latches_on_a_tap_and_is_momentary_when_held` | held MUTE + pad, then letting go, leaves mute mode |
| P48 | p.34 | Muted pads lit red (unmuted yellow) | **done** | panel `engine::view` (main) | test `in_mute_mode_muted_pads_are_red_and_the_rest_yellow` | in mute mode muted pads are red and the rest yellow, from the engine |
| P49 | p.34 | SHIFT+MUTE unmutes all | **done** | panel (main) | test `mute_latches_on_a_tap_and_is_momentary_when_held` | — |
| P50 | p.22 | Muted pads keep their events | **engine only** | mpc-core `seq` (main) | session `off_past_end_and_mute` | — |
| P51 | p.35 | 16 LEVELS copies the selected pad across 16 pads | **done** | panel; mpc-core `levels`, `mixer/hits` (main) | golden-chop `sixteen_*` (12 cases); test `sixteen_levels_and_full_level_play_the_selected_pad` | — |
| P52 | p.35 | SHIFT+16 LEVELS cycles type Velocity/Filter/Tune | **done** | as P51 | test `reads_like_term_mpc` | SHIFT+16 LEVELS cycles the type |
| P53 | p.35 | Velocity ramp | **done** | as P51 | golden-chop `sixteen_velocity`, `sixteen_velocity_live`; test `sixteen_levels_and_full_level_play_the_selected_pad` | — |
| P54 | p.35 | Filter ramp: pads 1-8 min→Cutoff, 9-16 Cutoff→max | **done** | as P51 | golden-chop `sixteen_filter_off`, `sixteen_filter_typed_env` | reachable by the type cycle (P52) |
| P55 | p.35 | Tune ramp, original pitch on pad 4 | **done** | as P51 | golden-chop `sixteen_tune` | reachable by the type cycle (P52) |
| P56 | p.20 | SHIFT+PAD 1 FULL LEVEL | **done** | panel; mpc-core `mixer/hits`, `player` (main); MIDI map (main) | golden-chop `full_level_*` (4 cases); tests `full_level_leaves_sequenced_hits_and_lifts_live_ones`, `sixteen_levels_and_full_level_play_the_selected_pad`, `shift_is_held_or_latched_by_a_tap_and_shift_pad_runs_the_printed_function` | — |
| P57 | p.24 | SAMPLE held + pad selects without triggering | **done** | panel `engine::pads` (main) | test `hold_sample_and_press_a_pad_selects_without_playing` | — |
| P58 | p.18 | ERASE + pad erases the sample (stopped, Sample Mode) | **done** | panel; mpc-core `sample_edit::erase_sample` (main) | tests `next_free_erase_assign`, `erase_held_with_a_pad_erases_its_sample_and_undo_brings_it_back` | SHIFT+− brings it back |
| P59 | p.19 | SHIFT+COPY copies the selected pad to tapped pads | **done** | panel `engine::controls`; mpc-core `seqtools::copy_pad` (main) | tests `copy_completes_when_shift_and_erase_are_let_go`, `a_held_copy_takes_b2_with_shift_and_erase_down`, `a_tapped_copy_with_events_takes_the_pads_notes_and_undo_restores_every_byte` | the copy completes when SHIFT and ERASE are let go; a pad tapped twice is unpicked. Added: while a pad copy waits, B1 SAMPLE ONLY (the default, the guide's copy) or B2 + EVENTS, which also puts the source pad's events in the current sequence onto each target in place of the target's own; one undo takes back both |
| P60 | p.20 | SHIFT+PAD 13 TRIM SAMPLE | **done** | panel; mpc-core `sample_edit::trim_sample` (main) | tests `trim_keeps_the_window_and_moves_the_loop_point`, `sample_edits_match_bit_for_bit`, `trim_sample_writes_a_new_file_and_main_volume_scales_the_output` | — |
| P61 | p.58 | Fader menu (SHIFT+PAD 9): encoder browses, push selects | **done** | panel `engine::menus` (main) | test `the_fader_moves_its_target_and_turns_off` | — |
| P62 | p.58 | Fader targets: Pad Volume, Pan, Tune, Amp Attack, Amp Decay/Release, Filter Cutoff, Kit Volume | **done** | panel `engine::menus`; mpc-core `Mixer::set_param`, `set_kit_volume_db` (main) | golden `params_change_mid_voice`; test `the_fader_moves_its_target_and_turns_off` | the guide's seven targets; the test moves Volume and Pan; the label reads RELEASE for a Note On pad |
| P63 | p.58 | Fader menu B3 turns the fader on/off | **done** | panel `engine::menus` (main) | test `the_fader_moves_its_target_and_turns_off` | — |
| P64 | p.61 | Takeover modes Pickup / Scaled / Instant for K1-K3 and the fader | **done** | panel `engine::takeover`; mpc-core `control` (main) | tests `a_knob_keeps_its_position_on_a_new_page_and_meets_the_parameter_scaled`, `the_fader_picks_up_a_new_pad_only_when_it_passes_its_value`, `midi_config_sets_the_takeover_modes_and_the_project_keeps_them` | defaults Scaled for the knobs and Knob FX, Pickup for the fader; Instant is not exercised by a model test |
| P65 | p.18 | Takeover arrows shown | **done** | panel `engine::takeover`, `gfx` (main) | test `a_knob_keeps_its_position_on_a_new_page_and_meets_the_parameter_scaled` | arrows beside the knobs only; the fader shows its value by LED (P71) |
| P66 | p.24 | ENCODER push cycles the K1-K3 parameters, turn or -/+ adjusts the chosen one, SHIFT+push cycles back | **engine only** | mpc-core `mixer`, `voice`, `pad` (main); encoder in the panel | test `sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live` | a push picks K2 and + nudges it (asserted); turning the encoder and SHIFT+push are not asserted |
| P67 | p.27 | With Warp mode Pitch, Semi Tune and Fine Tune are unavailable | **done** | mpc-core `mixer`, `voice`, `pad` (main) | golden `warp_pitch_75` | the Tune page shows -- for Semi and Fine and ignores them |
| P68 | p.33 | LOOP Lock is on by default, locking Start to the loop start | **done** | mpc-core `pad` defaults (main) | tests `missing_fields_take_defaults`, `trim_page_moves_start_end_with_loop_lock_and_zoom` | `loop_lock` defaults to on |
| P69 | p.22, 32 | CHOP again leaves Chop Mode and returns to Trim | **engine only** | mpc-core `chop` (main) | none | CHOP on the Chop screen returns to Sample Mode on its last page; no model test drives it |
| P70 | p.19 | The current bank letter is shown next to MAIN VOLUME | **done** | panel, from the engine model's bank (main) | test `pad_banks_cycle_jump_by_hold_and_reach_all_128_pads` | — |
| P71 | p.18, 58 | Fader LED brightness shows the parameter's value (brightest at the centre for Pad Pan and Pad Tune); takeover is regained when it changes again | **done** | panel `engine::takeover` (main) | test `the_fader_picks_up_a_new_pad_only_when_it_passes_its_value` | brightest at the centre for Pan and Tune; the LED stops following the handle until it picks up |

### Chop

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| C1 | p.31 | CHOP chops the selected pad between Start and End | **done** | panel `engine::chop`; mpc-core `chop` (main) | tests `threshold_chops_match_exactly`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | — |
| C2 | p.22 | Default chop type Threshold | **done** | as C1 | tests `rechop_and_edited_chop_match`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | the model test turns K3 two steps from the default and gets Regions 8 |
| C3 | p.31 | Pads play slices | **done** | as C1; mpc-core `mixer/hits` (main) | golden-chop `slice_*` (12 cases); tests `a_sequenced_slice_event_plays_its_slice`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | — |
| C4 | p.31 | Pads select a slice for editing | **done** | as C1 | tests `pads_past_the_last_slice_play_whole`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | — |
| C5 | p.31 | K1 slice Start | **approximated** | panel `engine::chop`; mpc-core `chop::set_slice_start`, `move_start` (main) | tests `slice_edits_match_exactly`, `moving_start_keeps_later_slices_in_place`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | K1 on the Chop screen; ports term-mpc's rule that K1 on slice 1 moves the pad's Start |
| C6 | p.31 | K2 slice End | **done** | mpc-core `chop::set_slice_end` (main) | test `slice_edits_match_exactly` | K2 on the Chop screen |
| C7 | p.31 | SHIFT+K1 Zoom: Start | **done** | panel `engine::chop`, `engine::sample::view_range`; mpc-core `sample_edit::zoom_range` (main) | tests `shift_k1_zoom_is_centred_on_the_picked_slice_start`, `waveform_peaks_and_zoom_match` | SHIFT+K1 zooms around the picked slice's start (SHIFT+K2 around its end) |
| C8 | p.31 | SHIFT+K2 Zoom: End | **done** | as C7 | test `shift_k2_zoom_is_centred_on_the_picked_slice_end` | SHIFT+K2 zooms around the picked slice's end, as the guide's Chop controls say; each zoom is kept apart from Trim's |
| C9 | p.31 | K3 chop type: Threshold | **done** | mpc-core `chop` (main) | test `threshold_chops_match_exactly` | K3 on the Chop screen |
| C10 | p.31 | K3 chop type: Regions 4/8/16 | **done** | as C1 | test `regions_and_bounds`; golden-chop `slice_regions4_each`; test `chop_slices_the_pad_and_pads_play_and_edit_slices` | — |
| C11 | p.31 | K3 chop type: Manual | **done** | mpc-core `chop` (main) | test `manual_taps_and_edges` | K3 on the Chop screen |
| C12 | p.31 | SHIFT+K3 threshold 0-100 % | **done** | mpc-core `chop` (main) | test `threshold_chops_match_exactly` | SHIFT+K3 on the Chop screen |
| C13 | p.31 | Higher threshold = fewer slices | **engine only** | mpc-core `chop` (main) | test `threshold_chops_match_exactly` | — |
| C14 | p.31 | Max 16 slices | **engine only** | mpc-core `chop` (main) | tests `manual_taps_and_edges`, `split_merge_remove` | — |
| C15 | p.31 | Manual: tap PAD 1 starts playback (and first slice point) | **done** | mpc-core `chop::chop_mark_point`, `player` (main) | test `chop_mark_follows_tune_and_reverse` | PAD 1 on the Chop screen in Manual |
| C16 | p.31 | Manual: tap pads to drop slice points | **done** | as C15 | tests `chop_mark_follows_tune_and_reverse`, `manual_taps_and_edges` | the other pads on the Chop screen in Manual |
| C17 | p.32 | SHIFT+B1 Extract → new sample on next free pad | **done** | panel `engine::chop`; mpc-core `sample_edit::extract_slice` (main) | tests `extract_resets_the_new_pad`, `sample_edits_match_bit_for_bit`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | — |
| C18 | p.32 | SHIFT+B2 Split | **done** | as C1 | tests `split_merge_remove`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | — |
| C19 | p.32 | SHIFT+B3 Merge with previous slice | **done** | as C1 | tests `split_merge_remove`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | — |
| C20 | p.32 | ERASE + pad removes a slice | **approximated** | panel `engine::chop`; mpc-core `chop::remove_slice` (main) | tests `split_merge_remove`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | held ERASE + pad on the Chop screen; ports term-mpc's rule that removing slice 1 merges it into the next |
| C21 | p.32 | Editing sets type Manual | **done** | as C1 | tests `rechop_and_edited_chop_match`, `chop_slices_the_pad_and_pads_play_and_edit_slices` | — |
| C22 | p.32 | Slice edits are not undoable | **engine only** | mpc-core `seqedit::History` (main) | test `undo_and_redo_walk_the_snapshots_and_keep_chops` | — |
| C23 | p.31 | Slice hits record into sequences | **engine only** | mpc-core `player` (main) | test `live_slice_hits_record_their_slice_and_level` | — |

### Sample Record

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| R1 | p.37 | K1 Source | **approximated** | panel Sample Record K1; mpc-core `record_source`; mpc-audio `input` (main) | tests `parses_default_index_and_names`, `k1_walks_the_guide_sources_and_keeps_the_channels_in_the_project`, `mic_takes_the_default_input_and_rear_goes_back_to_the_chosen_one` | K1 walks the guide's eight sources: Mic is the system's default input, Rear the input chosen at launch, both as a stereo pair, Rear L and Rear R one channel, Resample the app's output; USB, USB L and USB R need the hardware and are refused |
| R2 | p.37 | K2 Rec Length Free / Seq | **done** | panel Sample Record and Input Config K2, `engine::rec_length`; mpc-core `record::RecConfig` (main) | tests `k2_seq_records_exactly_one_pass_of_the_sequence_and_is_kept_in_the_project`, `the_cap_ends_the_take_at_exactly_the_limit` | FREE runs until stopped, up to 20 minutes; SEQ caps the take at one pass of the current sequence at its tempo, to the frame at 44.1 kHz (one bar at 120 BPM is 88,200 frames); stopped, the take starts at the tap (or the threshold) and the sequence is not started, which the guide leaves unsaid; kept in the project as `record.length` |
| R3 | p.38 | K3 Threshold -96..0 dB | **done** | panel Sample Record and Input Config K3; mpc-core `record`; app `capture` (main) | tests `threshold_start_keeps_the_pre_roll`, `a_threshold_start_lands_inside_the_pre_roll`, `sample_record_takes_a_fake_input_onto_a_tapped_pad` | adds 20 ms pre-roll before the crossing; the model test turns K3 on Input Config, which shares the setting |
| R4 | p.38 | Threshold on-screen indicator | **done** | panel Sample Record; mpc-core `record` (main) | test `meter_holds_the_peak_then_falls_to_the_level` | the Sample Record screen lights a threshold icon when the input passes the threshold |
| R5 | p.37 | B1 Monitor Off/Auto/On | **done** | panel Sample Record B1, Settings Monitor; mpc-audio `capture` (main) | tests `auto_monitors_only_while_sample_record_is_in_focus`, `monitoring_mixes_the_input_into_the_output_at_the_output_rate`, `monitor_latency_stays_bounded_when_input_runs_ahead` | B1 cycles Off / Auto / On; Auto monitors only while Sample Record is in focus; a microphone is never monitored (R22) |
| R6 | p.17 | Input meters replace the output meters | **approximated** | panel meters from `engine::record` (main) | test `sample_record_takes_a_fake_input_onto_a_tapped_pad` | the input meter replaces the output meters while Sample Record or Input Config is open or a take runs; one input level drives both bars |
| R7 | p.38 | Tap a pad to record | **done** | panel `engine::record`; app `capture` (main) | tests `the_ui_api_records_a_fake_input_onto_a_pad`, `sample_record_takes_a_fake_input_onto_a_tapped_pad`, `a_take_is_drawn_as_it_records` | the take is drawn as it records (at most 1024 peaks across the take) |
| R8 | p.38 | Tap the pad again stops; stays in Sample Record | **done** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main) | as R7 | tapping the recording pad again stops the take |
| R9 | p.38 | STOP stops; stays in Sample Record | **engine only** | mpc-core `record`, `take`; mpc-audio `capture`, `input`; app `capture` API (main) | tests `minimum_threshold_records_at_once_and_stop_returns_the_frames`, `a_take_is_written_to_samples_as_it_records_and_put_on_its_pad` | STOP ends and stores a panel take (asserted); staying in Sample Record is not asserted |
| R10 | p.38 | SAMPLE RECORD stops; lands in Sample Mode with the take selected | **done** | panel `engine::record` (main) | test `sample_record_takes_a_fake_input_onto_a_tapped_pad` | — |
| R11 | p.38 | Tapping other pads while recording chops | **missing** | — | none | a tap on another pad while recording says it is not built; it needs the take's frame at each tap carried into slices on several pads |
| R12 | p.37 | Seq length + playing: starts at the end of the current loop | **approximated** | panel `engine::rec_length` (main) | test `playing_a_seq_take_waits_for_the_end_of_the_loop` | the take waits, its pad flashing red, and starts on the first UI frame after the playhead wraps (or the next sequence starts), so up to one frame late (about 17 ms at 60 frames a second); the test measures within 30 ms. A second tap or STOP cancels the wait; stopping playback while it waits starts nothing |
| R13 | p.38 | SHIFT+SAMPLE RECORD Recall: last 25 s into the next free pad | **approximated** | panel `engine::record::recall`; mpc-core `recall`; app `capture` (main) | tests `recall_holds_the_last_25_seconds_only_while_listening`, `recall_listens_only_while_a_sampling_screen_is_open_and_lands_on_a_free_pad` | the last 25 s go to the next free pad from the current bank, written to `samples/`; the ring listens only while Sample Record, Input Config or Resample is open, where the device always can. The guide says 25 s here (p.23, p.38) and 30 s in its specifications (p.65) |
| R14 | p.37 | Resample source records the engine's own output | **done** | mpc-audio `tap` (main) | tests `live_resample_records_the_engines_own_output_without_an_input`, `resample_takes_nothing_played_before_the_arm` | K1 reaches Resample (test `k1_walks_the_guide_sources_and_keeps_the_channels_in_the_project`) |
| R15 | p.42 | SHIFT+PAD 11 renders the current sequence to a new sample on a chosen pad (offline) | **done** | panel Resample (SHIFT+PAD 11); mpc-core `export::resample`, `take` (main) | golden-song `off_resample`; test `offline_resample_renders_the_kit_at_the_take_rate` | SHIFT+PAD 11 opens Resample and a tapped pad receives the render. Added: B2 PAD resamples one pad instead: tap it, then an empty (green) pad, or B3 REPLACE to put it back on itself; the take is one full-velocity hit rendered alone with the compressor, the Knob FX when engaged and fed by the pad, and latched Pad FX, until its tail is silent for 0.5 s (30 s at most), and goes onto the pad with a new pad's settings; the pad it lands on stops feeding the Knob FX so the effect is not applied twice (tests `one_pad_resampled_through_the_knob_fx_matches_it_played_alone_with_the_tail`, `replacing_the_original_takes_it_off_the_knob_fx_and_undo_puts_it_back`). A latched Pad FX that follows the transport is rendered with the transport stopped; no test covers latched Pad FX |
| R16 | p.57 | Input Config opens with SHIFT+SAMPLE | **done** | panel `engine::record` (main) | test `sample_record_takes_a_fake_input_onto_a_tapped_pad` | — |
| R17 | p.57 | Input Config: Source | **approximated** | panel Input Config K1 (main) | test `k1_walks_the_guide_sources_and_keeps_the_channels_in_the_project` | Input Config's K1 is Sample Record's source setting (R1); the model test turns it on Sample Record |
| R18 | p.57 | Input Config: Rec Input Effects | **missing** | — | none | needs the input routed through Knob FX (R25) first |
| R19 | p.57 | Input Config closes with B3 (back to previous page) | **done** | panel `engine::record` (main) | test `sample_record_takes_a_fake_input_onto_a_tapped_pad` | B3 returns to the page Input Config opened from |
| R20 | p.37, 57 | Single-channel sources (Rear L, Rear R, USB L, USB R) and stereo pairs | **approximated** | panel Sample Record K1; mpc-audio `input` (main) | tests `the_feed_makes_stereo_and_drops_whole_frames`, `a_stereo_pair_or_one_channel_of_a_multichannel_input_is_recorded`, `k1_walks_the_guide_sources_and_keeps_the_channels_in_the_project` | Rear L and Rear R are one channel of the open input and are kept in the project; USB L and USB R need the hardware; mono devices are doubled |
| R21 | p.37, 57 | Sample Record K1-K3 and B1 follow Input Config's Source, Monitor, Rec Length and Threshold (one set of settings) | **approximated** | panel `engine::record` (main) | none | one set of settings serves Sample Record and Input Config (K1 source, K3 threshold, B1 monitor); Rec Length is one setting for both pages; only the channels and Rec Length are kept in the project; a model test compares K2 (Rec Length) on the two screens (`k2_seq_records_exactly_one_pass_of_the_sequence_and_is_kept_in_the_project`), none compares the others |
| R22 | p.17, 37 | The built-in speaker is muted while the built-in Mic records or is monitored, and the speaker icon is crossed out | **approximated** | panel `engine::record` (main) | test `a_microphone_is_never_monitored_and_the_speaker_icon_is_crossed_out` | a microphone (the Mic source, or an input whose name says microphone or mic) is never mixed into the output, and the speaker icon is crossed out while Monitor asks for it; the app's own output keeps playing, because the computer cannot tell speakers from headphones |
| R23 | p.65 | Takes are 24-bit 44.1 kHz | **done** | mpc-core `take::TAKE_RATE`, `wav24` (main) | test `wav24_matches_term_mpc_bytes_and_reads_back` | panel takes are written this way (R7) |
| R24 | p.65 | Up to 20 minutes per sample | **done** | mpc-core `limits`, `record`, `take_stream`; app `capture` (main) | tests `a_long_take_goes_to_disk_as_it_records_and_matches_the_in_memory_bytes`, `a_take_is_written_to_samples_as_it_records_and_put_on_its_pad`, `a_take_cut_short_by_a_crash_is_recovered_when_the_project_opens`, `without_a_project_the_status_line_says_nothing_is_saved_and_takes_run_to_20_minutes`, `a_take_that_cannot_grow_ends_with_what_it_has` | with a project folder a take is written to `samples/` as it records, up to 20 minutes, and a take cut short by a crash is recovered on open; without a folder a take stays in memory, also up to 20 minutes, and ends with what it has if memory runs out; the status line then shows `not saved: no project folder` |
| R25 | p.65 | Knob FX on external inputs in real time (input effects route) | **missing** | — | none | monitoring bypasses every effect; routing the input into the engine's effects needs the input ring read on the audio thread |

### Sequence Mode and recording

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| S1 | p.40 | SEQ: pads select sequences | **done** | panel `engine::seq` (main) | test `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing` | — |
| S2 | p.40 | Lit pad = sequence has events | **done** | panel `engine::seq` (main) | test `sequence_pads_light_with_events_and_queue_while_playing` | — |
| S3 | p.40 | Selecting while playing queues for the end of the current sequence | **done** | panel `engine::seq`, mpc-core `seq` (main) | session `tempo_queue_seq_bpm_locate`; test `sequence_pads_light_with_events_and_queue_while_playing` | a pad picks the next sequence; it plays at the end of the current one |
| S4 | p.40 | Queued pad blinks | **done** | panel `engine::seq` (main) | none | a queued sequence pad blinks |
| S5 | p.40 | Sample/Seq: hold SEQ + SAMPLE keeps the Sequence display while pads play samples | **done** | panel `engine::controls`, `engine::view` (main) | tests `both_buttons_flash_while_sample_seq_is_engaged`, `seq_and_sample_held_together_keep_the_sequence_display_with_sample_pads` | both buttons flash while Sample/Seq is engaged, also while SEQ REC is armed or recording |
| S6 | p.39 | K1 length 1,2,4…128 (stepped) | **done** | panel `engine::seq`; mpc-core `seqtools` (main) | test `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing` | 1, 2, 4 … bars |
| S7 | p.39 | SHIFT+K1 any 1-128 | **done** | as S6 | test `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing` | — |
| S8 | p.39 | K2 Q | **done** | panel `engine::seq`; mpc-core `seq`, `timing` (main) | session `off_rt_swing_triplet_q`, `rec_quantize_edges`; test `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing` | — |
| S9 | p.39 | SHIFT+K2 time signature | **done** | as S8 | session `off_three_four_decimal`, `metronome_three_four`; tests `divisions_and_bars_match_term_mpc`, `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing` | — |
| S10 | p.39 | K3 RT Swing | **done** | panel `engine::seq`; mpc-core `seq` (main) | session `off_rt_swing`, `rt_swing_record`; tests `swing_moves_the_off_beat_and_unswing_undoes_it`, `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing` | — |
| S11 | p.40 | SHIFT+K3 metronome volume | **engine only** | mpc-core `seq::click` (main) | session `metronome_three_four` | SHIFT+K3 on the Sequence screen; the model test turns it without checking the level |
| S12 | p.39 | Hold B1 for BPM (with decimals) | **done** | panel `engine::seq` (main) | test `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing` | while B1 is held the encoder sets the BPM, a push switches whole numbers and decimals, letting go closes the window |
| S13 | p.39 | B2 SEQ/GBL BPM | **done** | panel `engine::seq`; mpc-core `seq` (main) | session `off_seq_bpm_warp_offset`, `tempo_queue_seq_bpm_locate`; test `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing` | — |
| S14 | p.39 | B3 Rec Quantize | **done** | panel `engine::seq`; mpc-core `seq` (main) | session `rec_quantize_edges`; test `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing` | — |
| S15 | p.39 | ENCODER moves the playhead by beats | **done** | panel `engine::seq`; mpc-core `Seq::locate` (main) | session `tempo_queue_seq_bpm_locate`; test `sequence_pads_light_with_events_and_queue_while_playing` | — |
| S16 | p.39 | SHIFT+ENCODER moves it by Q | **done** | as S15 | as S15 | SHIFT+ENCODER on the Sequence screen |
| S17 | p.41 | SEQ RECORD arms (pads go to Sample/Seq) | **done** | panel; mpc-app `transport`, mpc-core `seq` (main) | session `rec_armed_overdub`; tests `the_whole_app_records_a_take_by_touch_and_saves_it`, `seq_rec_arms_play_counts_in_records_and_stop_keeps_the_take` | SEQ RECORD lights while armed |
| S18 | p.41 | PLAY starts recording | **done** | panel; mpc-app `transport` (main) | tests `a_take_recorded_through_the_engine_saves_reloads_and_undoes`, `seq_rec_arms_play_counts_in_records_and_stop_keeps_the_take` | — |
| S19 | p.41 | Hits record with velocity | **done** | mpc-core `seq` (main) | test `hits_at_known_frames_record_exact_ticks_at_48k`; session `rec_armed_overdub` | the velocity itself comes from touch height (F28) |
| S20 | p.22 | Note-On durations record | **done** | mpc-core `seq` (main) | session `off_note_on_durations`, `note_on_held_over_loop` | SHIFT+CHOP sets Note On from the panel (P30) |
| S21 | p.41 | Reaching the end switches to overdub | **done** | mpc-core `seq` (main) | session `rec_armed_overdub`; test `a_second_take_overdubs_and_undo_removes_only_it` | — |
| S22 | p.41 | SEQ RECORD again stops recording, keeps playing | **done** | mpc-app `transport` (main), mpc-core `seq` (main) | session `punch_in_out_recall` | — |
| S23 | p.41 | STOP stops (recording and playback) | **done** | panel; mpc-app `transport` (main) | tests `transport_buttons_and_keys_send_commands_and_play_no_pad`, `seq_rec_arms_play_counts_in_records_and_stop_keeps_the_take` | — |
| S24 | p.23 | Double STOP stops all audio | **done** | panel; mpc-app `transport` (main) | tests `stop_all_fades_every_voice`, `double_stop_silences_everything` | second STOP within 0.4 s |
| S25 | p.23 | SHIFT+PLAY continues from the playhead | **done** | panel; mpc-app `transport` (main) | test `play_continue_and_undo_redo_of_a_take` | — |
| S26 | p.40 | Metronome Off/On/Record (SHIFT+TAP TEMPO) | **done** | panel; mpc-app `transport`, `seq::click` (main) | session `metronome_three_four`; test `tap_tempo_metronome_count_in_and_hold_tap_encoder` | SHIFT+TAP TEMPO cycles Off / On / Record |
| S27 | p.40 | Count-in (SHIFT+PAD 4) | **done** | panel SHIFT+PAD 4; mpc-core `seq` (main) | session `count_in_record_off`, `rec_count_in_metronome`; tests `count_in_then_recording_starts_on_the_downbeat`, `tap_tempo_metronome_count_in_and_hold_tap_encoder`, `the_count_in_is_heard_only_when_the_metronome_is_on_or_record` | SHIFT+PAD 4 toggles it and the transport shows 1234; the count-in is heard only with the metronome On or Record (`SeqConfig::count_in_always_clicks` keeps term-mpc's rule for its goldens) |
| S28 | p.19 | TAP TEMPO | **done** | panel; mpc-app `transport` (main) | tests `tap_tempo_averages_the_taps_and_tempo_stays_in_range`, `tap_tempo_metronome_count_in_and_hold_tap_encoder` | — |
| S29 | p.19 | Hold TAP TEMPO + ENCODER for BPM | **done** | panel; mpc-core `Seq::set_global_bpm` (main) | test `tap_tempo_metronome_count_in_and_hold_tap_encoder` | 1 BPM a detent, 0.1 with SHIFT |
| S30 | p.18 | ERASE held + pad while playing erases as the playhead passes | **done** | mpc-app `transport` (main), mpc-core `seq` (main) | session `erase_held`; test `erase_held_while_playing_removes_the_pad_as_the_playhead_passes` | touch, mouse and keys are true holds |
| S31 | p.41 | Armed + pad erases the pad's events | **done** | mpc-app `transport` (main), mpc-core `seqedit::erase_pad` | test `sequence_edits_match_term_mpc` | — |
| S32 | p.18 | Sequence Mode ERASE + pad erases the whole sequence | **done** | panel `engine::pads`; mpc-core `seqtools::erase_sequence` (main) | test `half_double_erase_copy_and_time_correct_edit_the_sequence` | — |
| S33 | p.41 | Automation of K1-K3/fader recorded while recording (volume, tune, pan, envelopes, vel sens, offset) | **approximated** | panel `engine::params::automation`; mpc-core `seq` (main) | session `automation_recorded`, `off_automation` | K1-K3 and the fader on Sample Mode pages send automation while recording: Cutoff is recorded, Reso is not; the guide's list does not name Cutoff; no model test drives it |
| S34 | p.41 | ERASE + move a control erases automation after a B3 confirm | **done** | panel `engine::erase_auto` (main) | test `erase_and_a_knob_erase_that_parameters_automation_after_b3` | ERASE held while turning K1-K3 on a Sample Mode page, or moving the FADER set to a pad parameter, asks; B3 DO IT erases that parameter's automation for the selected pad in the current sequence (undoable), B1 CANCEL keeps it; the knob itself does not move |
| S35 | p.19 | NOTE REPEAT toggle | **done** | panel; mpc-core `Seq::note_repeat` (main) | session `note_repeat_record`, `note_repeat_through_count_in`; test `note_repeat_latches_holds_and_b_buttons_pick_divisions` | — |
| S36 | p.19 | NOTE REPEAT hold (temporary) | **done** | as S35 | test `note_repeat_latches_holds_and_b_buttons_pick_divisions` | a long hold is momentary |
| S37 | p.19 | B1-B3 pick the repeat division | **done** | panel; mpc-core `timing::Division` (main) | test `note_repeat_latches_holds_and_b_buttons_pick_divisions` | -/+ shift which three divisions B1-B3 show |
| S38 | p.19 | SHIFT shows triplets | **done** | as S37 | tests `divisions_and_bars_match_term_mpc`, `note_repeat_latches_holds_and_b_buttons_pick_divisions` | — |
| S39 | p.59 | Swing applies to Note Repeat | **engine only** | as S35 | session `note_repeat_record` (swing 62 %) | — |
| S40 | p.42 | SHIFT+PAD 2 Half Seq | **done** | panel; mpc-core `seqtools::half_seq` (main) | test `half_double_erase_copy_and_time_correct_edit_the_sequence` | — |
| S41 | p.42 | SHIFT+PAD 3 Double Seq | **done** | panel; mpc-core `seqtools::double_seq` (main) | test `half_double_erase_copy_and_time_correct_edit_the_sequence` | — |
| S42 | p.42 | SHIFT+PAD 6 Half Speed | **done** | panel; mpc-core `seqtools::half_speed` (main) | none | SHIFT+PAD 6 halves the speed |
| S43 | p.42 | SHIFT+PAD 7 Double Speed | **done** | panel; mpc-core `seqtools::double_speed` (main) | none | SHIFT+PAD 7 doubles the speed |
| S44 | p.59 | Time Correct opens (SHIFT+PAD 14) | **done** | panel `engine::seq`; mpc-core `seqedit::time_correct` (main) | tests `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`), `half_double_erase_copy_and_time_correct_edit_the_sequence` | — |
| S45 | p.59 | Time Correct: pick pads | **engine only** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | pads pick on the Time Correct screen; the model test only checks that B3 asks for pads first |
| S46 | p.59 | Time Correct: B2 all | **done** | as S44 | tests `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`), `half_double_erase_copy_and_time_correct_edit_the_sequence` | — |
| S47 | p.59 | Time Correct: K1 Q | **done** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | K1 on Time Correct |
| S48 | p.59 | Time Correct: K2 Shift | **done** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | K2 on Time Correct |
| S49 | p.59 | Time Correct: K3 Swing | **done** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | K3 on Time Correct |
| S50 | p.59 | Time Correct: B3 Do It | **done** | as S44 | tests `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`), `half_double_erase_copy_and_time_correct_edit_the_sequence` | SHIFT+− undoes it |
| S51 | p.59 | Time Correct: B1 Cancel | **done** | mpc-core `seqedit::time_correct` (main) | test `sequence_edits_match_term_mpc` (`fixtures/seqedit.json`) | B1 on Time Correct |
| S52 | p.43 | Step Edit opens (SHIFT+SEQ) | **done** | panel `engine::stepedit` (main) | test `step_edit_steps_selects_nudges_and_erases_events` | — |
| S53 | p.43 | Step Edit: ENCODER steps at Q | **done** | panel `engine::stepedit` (main) | test `step_edit_steps_selects_nudges_and_erases_events` | — |
| S54 | p.43 | Step Edit: -/+ selects an event | **done** | panel `engine::stepedit` (main) | none | -/+ pick an event on the step |
| S55 | p.43 | Step Edit: a pad selects its event | **done** | panel `engine::stepedit` (main) | none | a pad picks its event on the step and plays |
| S56 | p.43 | Step Edit: fader nudges timing | **done** | panel `engine::stepedit`, `controls` (main) | test `step_edit_steps_selects_nudges_and_erases_events` | each step of the fader (wheel, keys, 1/32 of a drag's travel, or MIDI CC 7) nudges the picked event by 10 ticks |
| S57 | p.43 | Step Edit: K3 velocity | **done** | panel `engine::stepedit` (main) | test `step_edit_steps_selects_nudges_and_erases_events` | — |
| S58 | p.43 | Step Edit: B3 erases the event | **done** | panel `engine::stepedit` (main) | test `step_edit_steps_selects_nudges_and_erases_events` | — |
| S59 | p.43 | Step Edit: ERASE + pad erases the pad's events, B1 Cancel / B3 Do It | **done** | panel `engine::stepedit` (main) | none | ERASE + pad asks, B3 Do It erases, B1 cancels |
| S60 | p.41 | SHIFT+SEQ RECORD Recall | **approximated** | panel; mpc-app `transport`, `Seq::recall` (main) | session `punch_in_out_recall` | SHIFT+SEQ RECORD on the panel; no model test drives it |
| S61 | p.19 | SHIFT+COPY copies the current sequence to tapped sequence pads | **done** | panel `engine::controls`; mpc-core `seqtools::copy_sequence` (main) | test `half_double_erase_copy_and_time_correct_edit_the_sequence` | the copy completes when SHIFT and ERASE are let go |
| S62 | p.17 | UNDO (SHIFT + −) | **done** | panel; mpc-app `transport`, `seqedit::History` (main) | tests `undo_and_redo_walk_the_snapshots_and_keep_chops`, `play_continue_and_undo_redo_of_a_take`, `undo_and_redo_name_the_edit_and_its_place_and_menu_lists_them` | takes, Recall, sequence edits, erases and copies are undoable; each undo and redo names the edit and its place ("Undo 2/7: erase pad A03"). Chop settings are not undone, except on a pad whose sample the step changes (a copy, an erase, a load), which gets its chop back with its sample |
| S63 | p.17 | REDO (SHIFT + +) | **done** | as S62 | test `play_continue_and_undo_redo_of_a_take` | — |
| S64 | p.41 | SHIFT + −/UNDO while recording removes everything recorded since recording began | **done** | as S62 | tests `a_second_take_overdubs_and_undo_removes_only_it`, `undo_while_recording_removes_every_pass_since_recording_began_and_keeps_recording` | the guide's press is the ordinary undo press (SHIFT + the −/UNDO button), so one UNDO while recording removes every pass since recording began; the engine stops playing them and recording goes on. Checked against the guide text: there is no separate SHIFT + UNDO combination |
| S65 | p.39-40 | Sequence display: sequence name and tempo, time signature, metronome state, count-in 1234 icon red when on, grey when off | **done** | panel Sequence screen, `engine::paint` (main) | tests `sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing`, `the_sequence_display_shows_tempo_time_signature_metronome_and_count_in` | drawn from the project and the engine (name, tempo, time signature, metronome, count-in, playhead) |
| S66 | p.41 | SEQ RECORD flashes while armed | **done** | panel `engine::view`; mpc-app `transport` (main) | tests `the_banner_tells_armed_count_in_and_recording_apart`, `seq_rec_arms_play_counts_in_records_and_stop_keeps_the_take` | SEQ RECORD flashes while armed and during the count-in, and is steady while recording; SAMPLE RECORD flashes while a take waits for the threshold and is steady while it records |
| S67 | p.41 | SAMPLE while armed returns to Sample Mode and keeps recording armed | **done** | — | none | SAMPLE goes to Sample Mode and leaves recording armed |
| S68 | p.43 | Step Edit: K1 length, K2 Q, SHIFT+K2 time signature, hold B1 for BPM | **done** | panel `engine::stepedit` (main) | none | K1, K2, SHIFT+K2 and held B1 work as in Sequence Mode |
| S69 | p.40 | Selected sequence flashes bright green while stopped and is solid while playing | **done** | panel `engine::seq` (main) | none | the selected sequence pad flashes while stopped and is lit while playing |
| S70 | p.59 | Time Correct: selected pads are highlighted on the display and lit | **done** | panel `engine::seq` (main) | none | picked pads are lit on Time Correct |
| S71 | p.59 | Q and Swing are shared between Time Correct and Sequence Mode | **done** | mpc-core `seq::SeqConfig` (main) | none | Time Correct's K1 is Sequence Mode's Q, and its Swing is the one Note Repeat uses, as p.59 says |
| S72 | p.65 | 960 pulses per quarter note | **done** | mpc-core `seq` (main) | session `rec_offset_at_pass_edges`; test `hits_at_known_frames_record_exact_ticks_at_48k` | the app records at this resolution |

### Song

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| G1 | p.44 | SHIFT+PAD 12 opens Song | **done** | panel `engine::song` (main) | test `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | — |
| G2 | p.44 | Pads pick a sequence | **done** | panel `engine::song`; mpc-core `song::song_insert` (main) | golden-song `edits`; tests `song_edits_match_term_mpc`, `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | — |
| G3 | p.44 | B3 inserts after the highlight | **done** | as G2 | golden-song `edits`; tests `song_edits_match_term_mpc`, `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | — |
| G4 | p.44 | B2 removes | **done** | panel `engine::song`; mpc-core `song::song_remove` (main) | golden-song `edits`; tests `song_edits_match_term_mpc`, `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | SHIFT+− undoes it |
| G5 | p.44 | ENCODER browses entries | **done** | panel `engine::song` (main) | none | the encoder browses the entries |
| G6 | p.44 | -/+ browse the song's entries | **done** | panel `engine::song` (main) | test `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | — |
| G7 | p.44 | PLAY plays the song from the top | **done** | panel `engine::song`; mpc-core `seq/song::play_song` (main) | golden-song `off_song`, `ses_song_steps_loop`; tests `songs_and_exports_match_term_mpc`, `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | — |
| G8 | p.44 | SHIFT+PLAY from the highlight | **done** | as G7 | golden-song `off_song_from` | SHIFT+PLAY on the Song screen |
| G9 | p.45 | B1 opens export | **done** | panel `engine::song` (main) | test `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | — |
| G10 | p.45 | B1 then B2: audio mixdown to a named WAV | **done** | panel `engine::song`, `name`; mpc-core `export::export_song` (main) | golden-song `exp_song`, `exp_song_loud`, `exp_song_name_taken`; tests `a_file_is_never_replaced`, `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | the file equals the core's render of the saved project; it needs a project folder |
| G11 | p.45 | B1 then B3: a new sequence in the next free slot | **done** | panel `engine::song`; mpc-core `song::song_to_sequence` (main) | golden-song `edit_join`, `edit_long`; test `song_to_sequence_and_an_empty_song_says_why` | — |
| G12 | p.45 | Song sequence over 128 bars has a fixed length | **done** | as G11 | golden-song `edit_long` | reachable by B1 then B3 |
| G13 | p.45 | B1 cancels the export | **done** | panel `engine::song` (main) | test `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | — |
| G14 | p.44 | Song: filled sequences lit bright, empty ones dim | **done** | panel `engine::song` (main) | test `make_a_song_from_pads_and_export_it_as_the_core_renders_it` | — |

### Effects

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| E1 | p.47 | PAD FX opens the Pad FX page; holding a pad engages its effect until let go | **done** | panel `engine::fx`; mpc-core `fx::pad_fx`; effects chain installed in mpc-audio `output` (main) | golden-fx `pad_*_live` (16 cases); test `pad_fx_holds_compressor_and_flex_beat_reach_the_engine_and_save` | on the Pad FX screen a MIDI note both sounds its pad and engages the effect, because MIDI notes play pads from the driver thread |
| E2 | p.47 | The 16 Pad FX (one per pad) with the guide's names | **engine only** | as E1 | golden-fx `pad_*_default`, `pad_*_max` (32 cases) | the 16 pads name their effects on the Pad FX screen; the model test holds pad 4 only |
| E3 | p.47 | K1-K3 parameters per the guide's Pad FX table | **engine only** | mpc-core `fx::pad_specs` (main) | tests `parameter_tables_match_term_mpc`; golden-fx `pad_param_change` | K1-K3 on the Pad FX screen; the model test turns K1 without checking the value |
| E4 | p.47 | Pressure = amount | **done** | panel `engine::pad_fx`, `midi_in`; mpc-core `expression` (main) | golden-fx `pad_pressure_moves`, `pad_zero_pressure`; tests `pad_fx_takes_the_press_pressure_and_follows_it_until_release`, `poly_aftertouch_presses_pad_fx_on_the_pad_its_note_holds`, `a_finger_on_the_captured_screen_engages_an_audible_effect_in_every_mode`, `a_mouse_click_engages_low_on_the_pad_and_a_drag_up_raises_the_amount`, `a_key_engages_the_effect_at_full_amount` | the amount follows Touch Velocity: FULL is full, POSITION the height on the pad (a drag changes it), PRESSURE touch force or size once the readings while held have shown a real range (a screen whose touch-down force is constant still ramps the effect), else height; a mouse uses height, a key is full, MIDI poly aftertouch drives it; a touch never engages under 20 %, and the amount shows as a bar on the pad and the display |
| E5 | p.47 | B1 Latch | **done** | panel `engine::pad_fx`; mpc-core `fx::pad_fx` `latch_pad` (main) | golden-fx `pad_latch`; tests `b1_latches_the_pad_touched_last_and_b1_again_lets_only_that_one_go`, `a_latched_pad_stays_on_alone_and_five_bypass_the_first_until_the_fifth_goes` | B1 (LATCH / UNLATCH) keeps the selected pad's effect on at its current amount (the pad held, else the one touched last); select it and B1 again lets it go. Latched pads are green. The project file's global `padFx.latch` is kept as read for term-mpc; the panel never sets it and turns the engine's off |
| E6 | p.47 | At most 4 at once; oldest bypassed; re-engages when newer ones are released | **done** | as E1 | golden-fx `pad_five_at_once`; test `a_fifth_effect_bypasses_the_first_until_it_is_let_go` | a bypassed effect's pad and cell turn red and the coach line says bypassed |
| E7 | p.50 | SHIFT+PAD FX opens Flex Beat | **done** | panel `engine::fx`; mpc-core `fx::flex_beat` (main) | tests `flex_beat_matches`, `pad_fx_holds_compressor_and_flex_beat_reach_the_engine_and_save` | — |
| E8 | p.50 | Pad 1 Empty (default when Flex Beat is entered) | **done** | as E7 | test `flex_beat_matches` | entering Flex Beat selects pad 1 Empty |
| E9 | p.50 | Pads 2-16: 15 time effects on the whole sequence | **engine only** | as E7 | golden-fx `flex_*` (19 cases) | the guide names none of the 15; the set is term-mpc's choice |
| E10 | p.50 | K1 One Shot / Loop | **done** | panel `engine::fx` (main) | golden-fx `flex_loop_mix_half`, `flex_retrigger`; test `pad_fx_holds_compressor_and_flex_beat_reach_the_engine_and_save` | — |
| E11 | p.50 | K3 Mix 0-100 % | **done** | as E7 | golden-fx `flex_mix_zero`, `flex_loop_mix_half` | K3 on Flex Beat |
| E12 | p.50 | B3 Quantize | **approximated** | as E7 | golden-fx `flex_quantize_playing` | B3 on Flex Beat toggles it; quantize is fixed at a 16th, as in term-mpc; no model test drives it |
| E13 | p.51 | KNOB FX engages / disengages the effect | **done** | panel `engine::fx`; mpc-core `fx::knob` (main) | test `knob_fx_bus_and_every_knob_effect_match`; test `knob_fx_engages_from_any_screen_and_k1_k3_edit_it` | the button lights; the status line names the effect until another message replaces it |
| E14 | p.52 | All 26 guide effects (28 entries: 3 reverbs) | **engine only** | as E13 | test `knob_fx_bus_and_every_knob_effect_match` (28 entries) | FX SELECT lists all 28 entries; the model test loads a reverb only |
| E15 | p.51 | K1-K3 parameters per the guide's table | **engine only** | mpc-core `fx::knob::specs` (main) | test `parameter_tables_match_term_mpc`; test `knob_fx_engages_from_any_screen_and_k1_k3_edit_it` | K3 on the loaded effect changes its sound (asserted); K1 and K2 are not |
| E16 | p.51 | SHIFT+K1-K3 parameters | **done** | as E15 | as E15 | SHIFT+K1-K3 while Knob FX is on |
| E17 | p.51 | FX SELECT (SHIFT+KNOB FX) lists effects; encoder or -/+ browse, push loads | **done** | panel `engine::fx`; mpc-core `fx::Fx::load_knob_fx` (main) | test `knob_fx_engages_from_any_screen_and_k1_k3_edit_it` | — |
| E18 | p.51 | Pads choose which pads feed Knob FX (on the settings page) | **done** | mpc-core `fx` pad routing (main) | test `knob_fx_bus_and_every_knob_effect_match` | pads on FX SELECT toggle which pads feed Knob FX |
| E19 | p.51 | B2 All Pads | **done** | as E18 | test `knob_fx_with_no_pads_chosen_says_so` | B2 on FX SELECT turns every pad on; KNOB FX with no pads chosen says so (the guide gives no default pad set; a new project has none) |
| E20 | p.51 | B3 Bypass | **done** | as E13 | golden-fx bypass cases in `knob_*` | B3 on FX SELECT |
| E21 | p.51 | K1-K3 control only the effect while Knob FX is on | **done** | panel `engine::fx`, `screen` (main) | test `knob_fx_engages_from_any_screen_and_k1_k3_edit_it` | — |
| E22 | p.56 | SHIFT+PAD 5 opens Compressor | **done** | panel `engine::fx`; mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases); test `pad_fx_holds_compressor_and_flex_beat_reach_the_engine_and_save`, `the_compressor_screen_meters_its_gain_reduction` | the gain-reduction meter shows the engine's reduction as last rendered |
| E23 | p.56 | K1 Attack 0.100-150 ms | **done** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | K1 on the Compressor |
| E24 | p.56 | K2 Release 3.0-300 ms | **done** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | K2 on the Compressor |
| E25 | p.56 | K3 Amount (threshold + ratio) | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | K3 on the Compressor; the model test turns it without checking |
| E26 | p.56 | SHIFT+K3 In Boost | **done** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | SHIFT+K3 on the Compressor |
| E27 | p.56 | B1 Color | **done** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | B1 on the Compressor |
| E28 | p.56 | B3 Bypass / engage | **done** | panel `engine::fx`; mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases); test `pad_fx_holds_compressor_and_flex_beat_reach_the_engine_and_save` | — |
| E29 | p.56 | Automatic make-up gain | **engine only** | mpc-core `fx::compressor` (main) | test `compressor_matches`; golden-fx `comp_*` (7 cases) | — |
| E30 | p.51 | Knob FX settings: enabled pads lit bright, others dim | **done** | panel `engine::fx` (main) | test `knob_fx_changes_only_the_pads_chosen_for_it` | FX SELECT lights the pads that feed Knob FX |
| E31 | p.51 | While Knob FX is engaged, K1-K3 do nothing else (no Start/End, no Pad FX parameters) | **done** | panel `engine::fx`, `screen` (main) | test `knob_fx_engages_from_any_screen_and_k1_k3_edit_it` | — |

### Project and browser

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| J1 | p.62 | Auto-save in the background | **done** | panel `engine` autosave, `machine_sync`; app `startup`, `machine` (main) | tests `changes_save_by_themselves_and_quitting_saves`, `the_first_launch_makes_a_project_that_plays_and_a_relaunch_reopens_it_with_its_takes`, `the_input_and_device_settings_come_back_after_a_restart_without_opening_anything` | the project saves 2 s after a change and on quit; settings that belong to the computer go to a settings file in the user's config folder; only `--no-project` and `--read-only` save nothing |
| J2 | p.62 | SHIFT+PAD 16 opens the Project menu | **done** | panel `engine::project` (main) | test `project_menu_saves_as_starts_new_and_loads_another` | — |
| J3 | p.62 | Load > Demos | **approximated** | mpc-app `session`, mpc-core `project` (main) | test `a_term_mpc_demo_opens_with_its_samples` | a demo folder opens with `--project DIR`; the Project menu loads folders beside the open project and has no Demos list |
| J4 | p.62 | Load > Kits: push = kit with sequences, B3 = samples only | **approximated** | mpc-core `kit` (main) | tests `reads_term_mpc_pad_fields_and_shares_samples`, `plain_wavs_go_on_pads_in_name_order` | `--kit DIR` plays a kit read-only; no samples-only load into the open project |
| J5 | p.62 | Load > User | **approximated** | panel `engine::project`; mpc-app `session` (main) | test `project_menu_saves_as_starts_new_and_loads_another` | the Project menu loads a project folder beside the open one |
| J6 | p.62 | Save Project with a typed name | **approximated** | panel `engine::project`, `name`; mpc-app `session` (main) | test `project_menu_saves_as_starts_new_and_loads_another` | SAVE AS takes a typed name and writes a new folder beside the open project, samples included; without `--project` there is nowhere to save |
| J7 | p.63 | New Project behind B3 confirm / B1 cancel (an encoder push does not confirm) | **approximated** | panel `engine::project`; mpc-app `session` (main) | test `project_menu_saves_as_starts_new_and_loads_another` | B3 confirms, a push does not, B1 cancels; the new project is an empty folder beside the open one, so it needs `--project` |
| J8 | p.62 | Projects saved as folders beside their samples | **done** | mpc-app `session`, mpc-core `project` (main) | tests `a_new_folder_is_written_on_save_and_reopens_the_same`, `save_is_atomic_and_leaves_no_temp_file` | — |
| J9 | — | (term-mpc) older project files are imported as the current project | **done** | mpc-core `project::migrate` (main) | test `every_fixture_reads_as_term_mpc_reads_it` (`fixtures/projects/v1-state`, `v2-state`) | no guide page; old term-mpc files are migrated on open |
| J10 | p.36 | SAMPLE SELECT opens the browser with folders | **done** | panel `engine::browser`, `engine::sample_files` (main) | tests `folders_come_first_open_with_a_push_and_b1_goes_up_then_closes`, `sample_select_puts_a_project_sample_on_the_pad` | the project's `samples/` as a tree, folders first, then the kit's samples in that folder and files not yet loaded; SHIFT+B3 opens a file menu (new folder, rename, move, delete to `samples/.trash`, restore; tests `move_and_rename_keep_the_pad_on_the_same_audio_after_reopening`, `delete_moves_to_the_trash_clears_the_pads_and_restore_and_undo_bring_it_back`); preview (J15) |
| J11 | p.36 | ENCODER browses; push opens a folder / loads a file | **done** | panel `engine::browser` (main) | test `folders_come_first_open_with_a_push_and_b1_goes_up_then_closes` | a push opens a folder or loads the file onto the selected pad; files outside `samples/` (the bundled kit) are listed at the top |
| J12 | p.36 | -/+ browse the list | **done** | panel `engine::browser` (main) | tests `minus_and_plus_browse_the_sample_list`, `sample_select_moves_down_on_down_and_up_on_up` | − moves down the list, + up |
| J13 | p.36 | B1 Back | **done** | panel `engine::browser` (main) | tests `folders_come_first_open_with_a_push_and_b1_goes_up_then_closes`, `sample_select_puts_a_project_sample_on_the_pad` | B1 goes up a folder, and closes at `samples/` |
| J14 | p.36 | B2 switches between internal storage and the card | **missing** | — | none | SAMPLE SELECT lists one project's samples; there is no storage switch |
| J15 | p.36 | B3 auto-preview on/off | **done** | panel `engine::preview`, `engine::browser`; mpc-audio `preview` (main) | tests `a_highlighted_sample_is_heard_and_stops_when_the_highlight_moves_or_the_page_closes`, `b3_and_settings_turn_preview_off_and_main_volume_scales_it`, `a_preview_while_recording_is_not_in_the_sequence_or_the_export`, `previews_start_replace_stop_and_run_out_without_allocating` | the highlighted sample plays through a preview voice beside the player (first 30 s, at MAIN VOLUME), decoded off the audio thread; B3 PREVIEW and Settings > Sample Preview turn it off and on, kept in the settings file; never recorded, exported or resampled |
| J16 | p.36 | SHIFT+SAMPLE SELECT saves a sample under a name | **done** | panel SHIFT+SAMPLE SELECT, `engine::name`; mpc-core `sample_file::save_sample` (main) | tests `resample_and_save`, `wav_bytes_match_and_save_never_replaces` | name entry with the sample's name filled in; B3 Do It writes `samples/<name>.wav`, never replacing a file; B1 Cancel |
| J17 | p.60 | SHIFT+PAD 8 MIDI Config shows takeover settings | **done** | panel `engine::midi_config`; mpc-core `midi_sync` (main) | tests `midi_config_rows_change_and_are_kept_in_the_project`, `midi_config_sets_the_takeover_modes_and_the_project_keeps_them` | every MIDI row and the three takeover rows; the resets are missing (J19, J20); the CV rows need hardware (M10) |
| J18 | p.61 | Takeover modes Pickup / Scaled / Instant with the guide's defaults | **done** | panel `engine::midi_config`, `takeover` (main) | test `midi_config_sets_the_takeover_modes_and_the_project_keeps_them` | Scaled for Parameter and Knob FX takeover, Pickup for the fader |
| J19 | p.61 | Reset Settings with B3 YES / B1 NO | **done** | panel `engine::midi_config` (main) | test `reset_factory_settings_asks_then_restores_midi_and_takeover` | the last MIDI Config row; B3 YES returns every MIDI row, takeover mode, the FADER's target, REC GAIN, Monitor and Threshold to their defaults and forgets the chosen input (the system default is used from the next launch); B1 NO keeps them; touch calibration and projects are kept, and nothing restarts |
| J20 | p.61 | Reset Data with B3 YES / B1 NO | **missing** | — | none | not built on purpose: on a computer, user content is the person's own project folders, and a control that deletes them all cannot be undone |
| J21 | p.36, 45, 62 | Name entry: ENCODER picks a character, push moves on, SHIFT for capitals, -/+ move, B2 erases one, SHIFT+B2 erases all, B3 Do It, B1 Cancel | **done** | panel `engine::name` (main) | tests `make_a_song_from_pads_and_export_it_as_the_core_renders_it`, `project_menu_saves_as_starts_new_and_loads_another` | the encoder picks a character, a push moves on, SHIFT+B2 clears and B3 does it (asserted) |
| J22 | p.6, 62 | Power on loads the startup demo project the first time, then the last auto-saved state | **done** | mpc-app `startup`, `session` (main) | tests `the_first_launch_makes_a_project_that_plays_and_a_relaunch_reopens_it_with_its_takes`, `a_project_given_on_the_command_line_becomes_the_one_a_plain_launch_reopens` | the first launch makes `Basic Kit` (the bundled kit and its four sequences) in the user's data folder and saves it at once; every later launch reopens the project open last |
| J23 | p.36 | On the card, the browser opens a Samples folder it created and can go anywhere on the card | **missing** | — | none | the browser stays inside the project's `samples/`; there is no second, read-only library folder |
| J24 | p.63 | SD Card Access: the card mounts on a connected computer; other modes are locked; B1 exits | **approximated** | files on disk | none | on a computer the folders are already reachable |
| J25 | p.65 | Import .wav, .mp3, .aif/.aiff, .snd, .s1s, .s3s, .flac, .ogg; 16 or 24-bit; 44.1, 48 or 96 kHz | **approximated** | panel SAMPLE SELECT; mpc-core `import`, `wav` (main) | tests `reads_16_bit_mono_into_both_channels`, `reads_stereo_float_and_24_bit`, `sample_select_imports_flac_ogg_and_mp3_onto_the_pad` | WAV, AIFF, FLAC, Ogg and MP3 from the project's `samples/`, decoded and stored as WAV; no .snd, .s1s or .s3s |
| J26 | p.65 | Per project: 16 samples x 8 banks, 16 sequences x 8 banks; no project limit | **done** | panel pad banks; mpc-core `kit`, `project` (main) | tests `every_fixture_reads_as_term_mpc_reads_it`, `pad_banks_cycle_jump_by_hold_and_reach_all_128_pads` | the panel reaches all 128 pads by bank (asserted) and the sequences by bank in Sequence Mode |
| J27 | p.62 | Saving copies the project to internal storage or the card | **approximated** | panel `engine::project`; mpc-app `session` (main) | test `project_menu_saves_as_starts_new_and_loads_another` | SAVE writes the open folder; SAVE AS copies the project and its samples to a new folder beside it |

### Hardware, I/O and limits

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| H1 | p.4 | Firmware updates from a web page or the vendor's updater; manual upload | **missing** | — | none | the app has no update check |
| H2 | p.15, 64 | USB-C power and battery charging (5 V, 2 A) | **needs hardware** | — | none | — |
| H3 | p.15, 64 | USB-C audio in and out with a computer or phone (the device as an audio interface) | **missing** | — | none | the app runs on the computer, so it is not that computer's audio interface; any device the system has can be the input (Settings) and the output |
| H4 | p.15, 64 | USB-C MIDI in and out with a computer or phone | **approximated** | mpc-audio `midi`; app `midi_link` (main) | tests `hold_a_virtual_port`, `send_clock_from_a_virtual_port` | with MIDI Port set to USB the app opens its own virtual MIDI in and out ports on macOS and Linux, from the next launch; none on Windows |
| H5 | p.15 | PHONES output follows MAIN VOLUME and mutes the speaker when plugged in | **approximated** | OS audio routing | none | the computer's own output switching |
| H6 | p.17 | Speaker plays when nothing is connected to PHONES or AUDIO OUT | **approximated** | OS audio routing | none | as H5 |
| H7 | p.16 | Battery icon: green 100-30 %, amber 29-15 %, red 14-5 %, blinking red under 5 % | **needs hardware** | — | none | — |
| H8 | p.16 | Charging icon lit while charging | **needs hardware** | — | none | — |
| H9 | p.64 | About 5 hours of playback on battery | **needs hardware** | — | none | — |
| H10 | p.65 | 32 stereo voices | **done** | mpc-core `mixer` (main) | test `sixty_four_triggers_keep_thirty_two_voices_and_the_output_bounded`; golden `voice_steal_40` | the oldest voice fades out at the limit |
| H11 | p.65 | Processing at 44.1 kHz, 32-bit float | **approximated** | mpc-core `mixer` (main) | test `a_44k_sample_lasts_its_duration_at_48k` | mixes at the output device's rate (48 kHz in the tests), resampling 44.1 kHz samples |
| H12 | p.64 | 8 GB internal storage (about 2 GB factory content), card expansion, 2 GB memory | **approximated** | computer disk and memory | none | no limits of its own |
| H13 | p.64 | Controls: 270° knobs, endless encoder with push, 30 mm fader, 16 RGB pads | **approximated** | panel (main) | tests `the_mouse_presses_drags_knobs_and_sets_the_fader`, `a_touch_on_the_encoder_pushes_it_and_a_drag_turns_it` | drawn controls: knobs and the fader take an absolute drag (a knob is 220 points end to end), the encoder turns and pushes, 16 pads |
| H15 | p.65 | Disk streaming for up to 32 voices | **approximated** | mpc-core `wav::read_wav` (main) | none | samples are read whole into memory; nothing streams from disk |
| H16 | p.64 | Button lights: 11 bi-colour, 8 single-colour, 4 unlit | **done** | panel lights (main) | test `buttons_with_nothing_to_do_are_dark_and_shift_shows_its_functions` | drawn from the engine model's state (FL) |
| H14 | p.65 | The vendor's desktop project format is not supported (import or export) | **done** | — | none | matches the device: neither supports it |

### MIDI and sync

| ID | Guide | Behaviour | Status | Where | Evidence | Note |
| --- | --- | --- | --- | --- | --- | --- |
| M1 | p.60 | MIDI Port: External (rear jacks) or USB | **approximated** | app `midi_link`, MIDI Config (main) | test `settings_use_the_guides_names_and_values_and_survive_a_round_trip` | External uses the OS port given with `--midi`; USB opens the app's own virtual ports on macOS and Linux; a change takes effect at the next launch |
| M2 | p.60 | MIDI In Channel: All or 1-16 | **approximated** | MIDI Config; app `--midi-channel` (main) | test `the_channel_filter` | a MIDI Config row and a launch flag; no model test changes the row |
| M3 | p.60 | MIDI Out Channel 1-16 | **done** | MIDI Config; app `midi_link`; mpc-audio `midi_out` (main) | test `pad_midi_out_sends_live_hits_on_the_out_channel` | — |
| M4 | p.60 | Pad MIDI In: Off / On | **approximated** | MIDI Config; app `--midi` (main) | none | a MIDI Config row; MIDI is off unless a port is given at launch or MIDI Port is USB; no model test changes the row |
| M5 | p.60 | Pad MIDI Out: Never / Always / Empty | **done** | MIDI Config; app `midi_link`; mpc-audio `midi_out`, `pad_notes`; mpc-core `player` (main) | tests `pad_midi_out_modes`, `pad_midi_out_sends_live_hits_on_the_out_channel`, `sequenced_notes_go_out_on_pad_midi_out_with_their_note_off`, `sequenced_notes_follow_never_and_empty`, `a_held_sequenced_note_gets_its_note_off_when_play_stops`, `sending_sequenced_pad_notes_does_not_allocate` | live hits go out at once; sequenced notes are stamped with their frame and leave in time with the audio, a one-shot's Note Off after the event's length (0.1 s for note repeat); a Note On pad's note ends with its release, and STOP ends any still sounding |
| M6 | p.60 | MIDI Sync In: Off / MIDI Clock / MTC | **done** | MIDI Config; mpc-audio `midi_tee`; mpc-core `midi_sync::mtc`; app `midi_link` (main) | tests `an_external_clock_drives_the_transport`, `the_masters_tempo_sets_global_tempo_mode_and_the_bpm`, `midi_sync_in_mtc_locates_starts_and_stops_the_transport`, `time_code_encodes_and_decodes_hours_minutes_seconds_and_frames`, `time_code_in_reads_the_masters_frame_rate` | MIDI Clock follows the master's transport and tempo. MTC (24, 25, 29.97 drop-frame or 30 fps, as the master sends): a full frame while stopped locates, the first complete quarter-frame group plays from its time, positions keep the playhead within 40 ticks (averaged over half a second), and a quarter of a second without quarter frames stops; time code carries no tempo, so the sequence keeps its own and seconds become ticks at it |
| M7 | p.60 | MIDI Sync Out: Off / MIDI Clock / MTC | **done** | MIDI Config; mpc-audio `midi_out`, `sync`; mpc-core `midi_sync::mtc` (main) | tests `the_output_thread_sends_clock_on_time_and_notes_at_once`, `midi_config_rows_change_and_are_kept_in_the_project`, `midi_sync_out_mtc_sends_a_full_frame_then_quarter_frames_while_playing`, `time_code_sent_from_the_audio_clock_is_followed_back_to_the_same_position`, `sending_time_code_does_not_allocate` | MIDI Clock, or MTC at 30 fps non-drop: a full frame where play starts, then quarter frames stamped by audio frame; the time runs on from the start position through loops; nothing is sent while stopped; MIDI Thru drops incoming time code while MTC goes out |
| M8 | p.60 | MIDI Thru | **done** | MIDI Config; mpc-audio `midi_tee` (main) | test `pad_midi_in_and_thru_wrap_any_port` | a MIDI Config row forwards input to the MIDI output |
| M9 | p.60 | Receive Program Change: Off / Sequence (selects sequences) | **done** | MIDI Config; mpc-audio `midi_tee` (main) | test `channel_messages_parse` | a MIDI Config row; with Sequence, a Program Change selects that sequence |
| M10 | p.15, 61 | SYNC OUT 5 V clock pulse: CV/Sync Out on/off, Base 1-8 PPQN, Division 1-24 | **needs hardware** | — | none | needs a DC-coupled output; see decisions |
| M11 | p.15, 60 | MIDI notes play the pads with velocity, and record into sequences | **done** | mpc-core `midi`; mpc-audio `midi`, second command ring (main) | tests `midi_hits_sound_through_the_engine_without_a_ui_frame`, `the_default_map_puts_note_36_on_pad_1` | hits enter the same engine command as a touch, so they record; the note map (36 = pad 1) is mpc-rs's own, the guide gives none; on the Pad FX screen a note both sounds the pad and engages the effect |
| M12 | p.15, 20 | Poly aftertouch drives pad pressure | **done** | panel `engine::midi_in`; mpc-core `expression` (main) | test `poly_aftertouch_presses_pad_fx_on_the_pad_its_note_holds` | channel aftertouch without a held note does nothing |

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
| R2 | K2 Free (no set length) or Seq; at most 20 minutes per sample (p.37, 65) | Free stops at 30 s | Free up to the device's 20 minutes (R24); Seq is one pass of the sequence, waiting for the loop's end while playing (R12) | **done** |
| R6 | the meters show the input source level while recording (p.17) | one IN meter | stereo input meters on the graphical display | **do it** |
| R13 | SHIFT+SAMPLE RECORD retrieves the last 25 s of the selected source to the next free pad (p.23, 38); the specifications say 30 s (p.65) | only while Sample Record or Input Config is open, monitoring, or a take runs | a ring of the chosen input; keeping it always means the input is open whenever the app runs | **decision** |
| S5 | hold SEQ and press SAMPLE (or the reverse); both buttons flash; either button exits (p.40) | lit, not flashing; held only with key releases | true hold and flashing lights | **done** |
| S12 | hold B1: the ENCODER sets BPM, a push switches whole numbers and decimals, letting go closes the window (p.39) | B1 opens a window, B1 again closes it | true hold | **do it** |
| S20 | a Note On pad plays while held (p.22) | only where releases are reported | already true on main | **do it** |
| S27 | the count-in is heard only with the metronome On or Record (p.40) | clicks even with the metronome Off | follow the metronome; this departs from the term-mpc goldens, so add a case | **do it** |
| S30 | hold ERASE and hold a pad while playing (p.18) | tapped ERASE erases at once | already true on main | **do it** |
| S33 | automation "including" Volume, Tuning, Pan, Amp and Filter Envelope (except Decay From), Vel Sens and Offset, by K1-K3 or the fader (p.41) | Cutoff and Reso recorded too | Cutoff is a fader target (P62), so fader moves on it need recording; Reso is outside the list | **decision** |
| S36 | hold NOTE REPEAT (p.19) | held only with key releases | true hold | **do it** |
| S61 | COPY of a sequence completes when SHIFT and COPY are released (p.19) | a second ERASE or a push | complete on release | **do it** |
| E4 | the more pressure on the pad, the more effect (p.47) | mouse height and vertical drag; a key is full | touch force or area where reported, MIDI poly aftertouch, else drag (F28) | **done**: follows Touch Velocity, never under 20 % |
| E5 | B1 latches an effect at its amount; select the pad and press B1 again to release it (p.47) | B1 latches all; a tap releases one | per-pad latch | **done** |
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

1. Built: Give the panel an engine-backed model in place of the demo and route pads, transport, MIDI and SAVE through it. (FL FD F18 F19 F20 P24-P27 P48 P49 P70 H16)
2. Built: Install the effects chain in the app's engine and send it the project's effect settings. (E1-E3 E6-E11 E13-E29 F31 F32 FP5)

### 2. Device-vs-terminal upgrades, before any new screen (the screens are built on these)

1. Built: Graphical display in place of the 48x12 character grid: real waveforms with Start/End/Loop markers and a zoom per point, greyed muted pads, Mix meters, shift icon, sequence display icons. (F10 P8 P23 P28 P29 C7 C8 FS S65)
2. Built: Pad input that carries velocity and pressure: touch force or contact area where reported, position as fallback; pressure drives Pad FX; MIDI velocity and poly aftertouch through the same path. (F28 E4 M12)
3. Built: True holds for SHIFT, PAD BANK, MUTE, NOTE REPEAT, SAMPLE, SEQ + SAMPLE, TAP + encoder, B1 BPM; COPY completes on release. (F17 P3 P47 P57 S5 S12 S36 F23 P59 S61)
4. Built: Absolute knobs and fader with Pickup / Scaled / Instant (guide defaults), knob arrows and fader LED brightness; MIDI CC to K1-K3 and the fader. (F21 F22 P64 P65 P71 J18 H13)
5. Partly built: Engine output and input peaks to stereo meters; input meters replace output meters while sampling. (F14 R6) Not built: stereo input meters; one input level drives both bars.

### 3. Wire engine features into the panel: screens

1. Built: Pad banks A-H on the grid with PAD BANK and SHIFT+PAD BANK. (P1 P2 F25 J26)
2. Built: Sample Mode pages: B1-B3 tabs, K1-K3 / SHIFT+K and the encoder editing every pad parameter live, icons from real pad state, MAIN VOLUME. (P4-P21 P30-P45 P66-P69 F29 F34 FP15 F13)
3. Built: MUTE mode and SHIFT+MUTE. (P46 P50 F35)
4. Built: Sequence Mode screen: Q, time signature, RT Swing, metronome level, SEQ/GBL, Rec Quantize, playhead by encoder, BPM by TAP + encoder; sequence pads lit and flashing. (S8-S11 S13-S16 S29 S71 S2 S4 S69 F30 FP10)
5. Built: NOTE REPEAT with B1-B3 divisions and triplets. (S35 S37-S39 F24)
6. Built: Automation recorded from K1-K3 and the fader; Note On set from the panel so held lengths record. (S33 S20)
7. Built: Time Correct screen with lit pads. (S44-S51 S70 FP14)
8. Built: Chop screen, slice editing and Manual marks; NOTE ON toggle. (C1-C23 F33)
9. Built: 16 Levels, Full Level, Normalize, Trim, ERASE + pad erases the sample, Save Sample. (P22 P51-P56 P58 P60 J16 F36 FP1 FP13)
10. Built: Sample Record screen over the capture API: source, threshold and indicator, monitor, take on a pad, Resample. (R1 R3-R9 R14 R23 F4 F37)
11. Built: Pad FX, Flex Beat, Knob FX (with its pad lights, holding K1-K3 while engaged), FX SELECT and Compressor screens. (E30 E31)
12. Built: Song screen with lit sequence pads, export, SHIFT+PAD 11 Resample. (G1-G4 G7-G12 G14 R15 FP11 FP12)
13. Built: MIDI Config screen over the existing map (port, channel, Pad MIDI In). (J17 FP8 M1 M2 M4)

### 4. Device-vs-terminal upgrades on the screens

1. Built: Transport on the panel as the device has it: PLAY from start, SHIFT+PLAY continue, SHIFT+SEQ REC Recall, SHIFT+TAP metronome, SHIFT+PAD 4 count-in following the metronome, SHIFT+−/+ UNDO/REDO, SEQ + pad selects (queued while playing), SEQ RECORD flashing, SAMPLE while armed. (F39 S25 S60 S26 S27 FP4 S62-S64 F19 S1 S3 S12 S66 S67).
2. Partly built: Per-pad Pad FX latch, KNOB FX toggle with flash, B2 All Pads, Flex Beat quantize to the sequence's Q. (E5 E12 E13 E19) Not built: a per-pad latch as the guide describes it; Flex Beat quantize to the sequence's Q.
3. Partly built: Audio I/O: input and output pickers, single channels and pairs, digital input trim, output mute while monitoring the built-in mic, quit that saves; stream long samples from disk. (F1 F2 F3 F4 F5 F15-16 R1 R17 R20 R22 H5 H6 H11 H15) Built: single channels and pairs, quit that saves. Not built: input and output pickers in the app, digital input trim, output mute while monitoring, streaming samples from disk for playback.

### 5. Missing features

1. Built: Sequence length K1 (stepped and any), Half/Double Seq, Half/Double Speed. (S6 S7 S40-S43 FP2/3 FP6/7)
2. Partly built: ERASE + pad erases the whole sequence in Sequence Mode; ERASE + control erases automation. (S32 S34) Not built: ERASE + control erases automation.
3. Built: COPY of pads and sequences. (P59 S61 F23)
4. Built: Step Edit, with its length, Q, time signature and BPM controls. (S52-S59 S68 F30)
5. Partly built: Sample Record: Seq length and start at the loop end, chop by tapping other pads, landing mode, Monitor Auto, Recall ring, 20-minute takes written to disk as they record. (R2 R5 R10-R13 R24 H12 F37) Built: landing mode, Monitor Auto (as "while a take runs"), Recall ring, 20-minute takes, Seq length, start at the loop end (within a UI frame). Not built: chop by tapping.
6. Partly built: Input Config with shared record settings and Rec Input Effects; Knob FX on live inputs. (R16-R19 R21 R25) Built: shared record settings. Not built: Rec Input Effects, Knob FX on live inputs.
7. Built: Fader menu, targets and on/off. (P61-P63 FP9 F22)
8. Built: Name entry as the guide describes it. (J21)
9. Partly built: Project menu: Load demos, kits (samples only), user; Save with a name; New; auto-save and reopen at the last state; startup demo. (J1-J7 J22 J27 FP16) Built: load a user project, Save with a name, New, auto-save. Not built: Load demos, kits (samples only), reopening at the last state, startup demo.
10. Partly built: Sample browser with internal and card trees and auto-preview. (J10-J15 J23 J24 F26) Built: the project's samples in folders, with a file menu and a trash; auto-preview with B3. Not built: internal and card trees.
11. Built: Import formats beyond WAV. (J25)
12. Built: Song list browsing and export cancel. (G5 G6 G13)
13. Partly built: Reset Factory Settings and Reset Factory Data. (J19 J20) Built: Reset Factory Settings. Not built: Reset Factory Data, which would delete the person's projects.
14. Built: MIDI out, Out Channel, Pad MIDI Out (live and sequenced notes), Thru, Sync In and Out (MIDI Clock and MTC), Program Change to sequences. (M3 M5-M9 F6-9)
15. Partly built: A virtual MIDI device for other software; an update path. (H3 H4 H1 F2) Built: virtual MIDI ports on macOS and Linux. Not built: an update path.

### 6. Verification on real devices (alongside every step above)

1. Measure touch-to-sound latency and the granted buffer (aim: an output buffer under 10 ms); finger drumming without underruns. (F28 F5)
2. Three or more fingers through the direct touch path on Linux; touchscreens on macOS and Windows; build and run Windows. (F28)
3. Listening checks: effects tone, time-stretch, metronome, monitoring and takes from a real microphone. (E1-E29 P44 R3-R9)
4. A MIDI controller: notes, velocity, aftertouch, CC, clock. (F6-9 J17 M11)
5. Try the transport bar and sequencer on a device; each row marked engine only gets an app-level test once wired. (all engine only rows)
