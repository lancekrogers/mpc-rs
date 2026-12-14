# Recording workflows, step by step

Each workflow from the user guide was walked through the app's panel model press by
press (`crates/mpc-app/src/panel/engine/tests/workflows.rs`). Every step must land on a
named page with a coach line. With `MPC_WORKFLOW_PNG_DIR=<dir>` the walk also draws each
step on the real panel and writes `steps.tsv` with the presses, page, coach line and status
for each step. Guide steps are paraphrased here; page numbers are the guide's (v1.3.0).

Status: **match** = the app does what the guide says; **fixed** = it differed and the
commit made it match; **added** = help the guide does not have, on top of unchanged behaviour;
**differs** / **missing** = still not as the guide says.

## Quickstart (pp.6-10)

| Step | Guide | App | Status | Fix |
| --- | --- | --- | --- | --- |
| Start | First power-on opens a demo project with sequences | A plain launch makes `Basic Kit` (four sequences) and reopens the last project after that | fixed | 24d68bb |
| Play sounds | Tap pads; PLAY plays sequence 1 | Same; PLAY is audible on a first launch | match | |
| Explore samples | SAMPLE SELECT, turn the encoder, push loads onto the pad; highlighted samples preview | Same; the highlighted sample previews through its own voice, B3 turns it off; on a touchscreen the list also opens big over the pads with LOAD on the highlighted row | fixed | 220fb2e, 205c58c |
| Play sequences | SEQ, PLAY; tap PAD 2 while playing: it blinks until sequence 1 ends, then lights | Same; the queued pad blinks and the coach says when it starts | match | |
| Pick an empty sequence | Tap a dim pad (PAD 9) | Same | match | |
| Tempo | Hold B1, turn the encoder | Same | match | |
| Rec Quantize, length | B3 toggles it, K2 sets Q, K1 sets bars | Same | match | |
| Arm | SEQ REC; it flashes and the pads play samples | SEQ REC flashed only as a steady light; now it flashes, SEQ and SAMPLE flash, the badge says REC ARMED | fixed | 7949547 |
| Record | PLAY records; at the end it keeps overdubbing | Same; COUNT-IN flashes for a bar when count-in is on, then SEQ REC is steady | fixed | 7949547 |
| Stop recording | SEQ REC again stops recording and keeps playing; STOP stops both | Same | match | |
| New project | SHIFT + PAD 16, New Project, B3 Do It | Same | match | |
| Record a sample | SAMPLE REC, tap a pad, record, tap it again / STOP / SAMPLE REC | Same; the third goes to Sample Mode with the take selected | match | |
| Waiting vs recording | (lights) | SAMPLE REC and the target pad flash while the take waits for the threshold, then stay lit; the badge says SAMPLE ARMED, then SAMPLING m:ss | fixed | 7949547 |
| Edit a sample | Knobs edit Start/End on the TRIM page | Same | match | |

## Recording sequences (pp.40-41)

| Step | Guide | App | Status | Fix |
| --- | --- | --- | --- | --- |
| Count-in | SHIFT + PAD 4 | Same | match | |
| Metronome | SHIFT + TAP TEMPO cycles Off / On / Rec | Same | match | |
| Rec Quantize | SHIFT + PAD 10 | Same | match | |
| Armed | SEQ REC flashes; SEQ and SAMPLE flash (Sample/Seq) | Same now | fixed | 7949547 |
| SAMPLE while armed | Back to Sample Mode, still armed | Same | match | |
| Overdub | Recording continues on top after the loop | Same | match | |
| Punch out | SEQ REC while recording | Same | match | |
| ERASE + pad while armed | Erases all that pad's recorded events | Asks first: "Erase Events / Pad A02?" with CANCEL over B1 and DO IT over B3, as on the reference recording; undoable | fixed | 7949547 |
| ERASE + held pad while playing | Removes the pad's notes as the playhead passes | Same | match | |
| Mutes while recording | (not in the guide) | With SEQ RECORD recording, MUTE then pad taps are recorded and replay each loop; the pad turns red as a recorded mute plays and a tap then unmutes it; STOP restores it; ERASE + MUTE erases the recorded mutes (asks first; undoable) | added | |
| Undo | SHIFT + − undoes the take | Same | match | |
| SHIFT + UNDO while recording | Removes everything since recording began | UNDO (SHIFT + −) while recording removes every pass since recording began and recording goes on (test `undo_while_recording_removes_every_pass_since_recording_began_and_keeps_recording`); the panel has no separate SHIFT + UNDO press | match | |

## Sample Record (pp.37-38)

| Step | Guide | App | Status | Fix |
| --- | --- | --- | --- | --- |
| Source | K1 | Same | match | |
| Rec Length | K2 Free / Seq | Same: SEQ makes a take exactly one pass of the current sequence; while it plays, the take waits (pad flashing, coach line "Waiting for the loop's end") and starts on the first frame after the loop wraps; stopped, it starts at the tap and the sequence stays stopped | fixed | |
| Threshold | K3; the waveform icon lights over it | Same | match | |
| Input Config | SHIFT + SAMPLE | Same | match | |
| Start | Tap the pad | Same; with no input chosen the first launch now uses the default input | fixed | 24d68bb |
| Chop while recording | Tap other pads | Says it is not built | missing | |
| Stop | Pad / STOP stay; SAMPLE REC goes to Sample Mode | Same | match | |
| Recall | SHIFT + SAMPLE REC keeps the last 25 s | Same | match | |

## Resample and save (pp.36, 38, 62)

| Step | Guide | App | Status | Fix |
| --- | --- | --- | --- | --- |
| Resample | SHIFT + PAD 11, tap the destination pad | Same | match | |
| With Knob FX | The engaged Knob FX is in the resample | The offline render used the Knob FX saved in the project, not the one engaged; now the live settings are used | fixed | 7949547 |
| Resample one pad | (mute every other pad, then resample the sequence) | RESAMPLE, B2 PAD, tap the pad, tap an empty (green) pad or B3 REPLACE: one hit of the pad with its Knob FX and tail, no muting; the result equals the pad played alone through the same effects (test). The new pad stops feeding the Knob FX; SHIFT + − undoes | added | |
| Save sample | SHIFT + SAMPLE SELECT, name it, B3 Do It; B1 Cancel | Wrote at once under the sample's name; now the name page comes first | fixed | 58c4bfe |
| Save project | SHIFT + PAD 16, Save Project | Same, and it saves itself after every change | match | |

## Flows seen on a reference recording of the hardware

| Flow | Step | App | Status | Fix |
| --- | --- | --- | --- | --- |
| Chop and layer | CHOP a loop, set regions, record chops in passes over one sequence | Same; each pass overdubs | match | |
| Resample pads | MUTE the other pads | Same | match | |
| | SHIFT + KNOB FX, pick an emulator, tap the pads that feed it (lit) | Same | match | |
| | KNOB FX on, SHIFT + PAD 11, destination pad | Same | match | |
| | Mute or erase the original events, record the new pad in | Same, by hand | match | |
| | MENU > Resample pads: pick pads, effect, destination, optionally swap their events for the new pad | Runs the same presses; a test proves the sound and state equal the hand-made result; pads that play in other banks are muted too (PAD BANK to each and back) | added | 7949547, e0ded75 |
| Erase, copy, undo | ERASE + pad erases a sample at once; SHIFT + − undoes | Same, and the coach line offers "tap here to undo" until the next edit | added | 7949547 |
| | Undo and redo say what they did | Each notice names the edit and its place in the history ("undid: erase pad A03 (2 of 7)"); with nothing left one way it names what the other way would bring back; MENU > Fix a mistake lists Undo and Redo with the edit each would act on | added | |
| | SHIFT + ERASE copies | Same; the pop-up reads COPY, ERASE reads ERASE and names what a tap removes | added | 7949547 |
| | Copy a pad with its notes | While a pad copy waits (held or tapped), B1 SAMPLE ONLY is lit; B2 + EVENTS also copies the source pad's events in the current sequence onto the target, in place of the target's own. One undo takes back the sample and the events together | added | |
| | Sequencer erase asks with Cancel / Do It | Same | fixed | 7949547 |
| ERASE by taps | Hold ERASE and press a pad | Same, and also a tap of ERASE arms it for the next pad (it blinks; the coach line says what a tap erases; ERASE again, Esc, another control or 8 s cancels). SHIFT + ERASE tapped arms COPY: a source pad, then a destination. Erasing a sequence shows the same "tap here to undo" notice as a sample; erase while playing is undoable too. MENU lists both | added | |

What could be compared on the recording: Sample Mode pads lit blue with the selected pad
outlined yellow (match); muted pads red and the others yellow (match); the FX list; the
Sequence display's tempo, name, time signature, bars and position (match); the Erase
Events pop-up with Cancel over B1 and "Do it!" over B3 (match in place; the app prints
DO IT); mode buttons lit white (match); the pads dim while a pop-up asks (fixed: Erase
Events, erase automation, New Project and an export dim them; ERASE, COPY, Tempo and Note
Repeat pop-ups leave them lit, as the pads are what they act on). What could not be judged: exact colours and
brightness, flash rates (the app uses a quarter second), the red SHIFT lights, and how the
emulator effects sound.

## Apply an effect (pp.46-51)

Walked in `apply_an_effect` and `erase_and_copy_by_taps`; with `MPC_WORKFLOW_PNG_DIR` the
steps are drawn to `apply-an-effect/` and `erase-copy-taps/`.

| Step | Guide | App | Status | Fix |
| --- | --- | --- | --- | --- |
| Open Pad FX | PAD FX | Same; stopped, the coach line says "PLAY first - effects act on what is playing" | added | |
| Play | Pad FX act on the playing audio | PLAY; the coach line becomes "Hold a pad for its effect; B1 keeps it on" | added | |
| Hold a pad | The more pressure, the more effect | The amount follows Settings > Touch Velocity (FULL full, POSITION the height, PRESSURE the force while held once its range is learned); a mouse uses the height and a vertical drag, a key is full; never under 20 %; a bar on the pad and in the display cell | fixed | |
| Latch | B1 latches the effect at its amount | B1 (LATCH) keeps the held pad's effect, or the one touched last, so one finger or a mouse can tap the pad and then B1; the pad turns green | fixed | |
| Unlatch | Select the pad, B1 again | Same: a tap on a latched pad selects it without changing its amount, B1 (UNLATCH) lets only that one go | fixed | |
| Five at once | The fifth bypasses the first, which comes back | Same; the bypassed pad and cell turn red and the coach line says bypassed | match | |
| Flex Beat | PLAY first; pads 2-16, pad 1 empty | Same; the coach line says PLAY first while stopped. Pads pick, they are not held, and K1 Loop keeps an effect going, so Flex Beat needs no latch | added | |
| Knob FX pads | SHIFT + KNOB FX, tap pads (lit = affected), B2 all, B3 bypass | Same; the coach line spells this out | added | |
| Knob FX on | KNOB FX | Same; with no pads chosen it says so (the guide gives no default; a new project has none) | added | |
| Change the Knob FX | SHIFT + KNOB FX, turn, push | Same; also, from any screen, hold KNOB FX and turn the encoder (or Up/Down) to step the effect, which is named on the status line and stays on or off as it was; the wheel over KNOB FX steps it without a hold; with one finger, a tap that turns it on leaves four seconds in which the encoder or Up/Down chooses (any other control ends it) | added | |
| Tapped ERASE | (hold ERASE and a pad) | A tap of ERASE arms it for one pad; SHIFT + ERASE tapped arms COPY for a source and a destination; the coach line names the cancel | added | |

## A first-time user's tasks

Presses counted by the walk (a tap is one press, SHIFT + something two):

| Task | Presses | Route | Where someone could get lost |
| --- | --- | --- | --- |
| Load a different sample on a pad | 4 | pad, SAMPLE SELECT, tap the row, LOAD | on a touchscreen the list opens big over the pads (rows 44 points or taller) and the highlighted sample previews |
| Trim it | 2 | K1, K2 on the TRIM page | — |
| Pad volume, pitch | 2 + 2 | B1 page, K1; B2 page, K1 | the pages hide behind B1-B3 tabs |
| Put an effect on a pad | 7 | SHIFT + KNOB FX, encoder, push, tap the pad, SAMPLE, KNOB FX | PAD FX sounds right but is a performance effect; MENU lists "Choose the Knob FX and its pads"; KNOB FX with no pads says so |
| Keep a Pad FX on | 3 | PAD FX, PLAY, tap the pad, B1 | the coach line says B1 keeps it on |
| Record a two-bar beat | 11 | SEQ, K1, SEQ REC, PLAY, pads, STOP | armed and recording look different now |
| Fix a wrong note | 5 | SAMPLE, PLAY, tap ERASE (or hold it), hold the pad for a loop, STOP | the coach names the ERASE tap and hold; SHIFT + − brings the notes back |
| Erase a sample | 2 | tap ERASE, tap the pad | the coach line offers undo |
| Make a second sequence | 7 | pad, SEQ REC, PLAY, pads, STOP | — |
| Chain them in a song | 6 | MENU, Song (one tap), pad, INSERT, pad, INSERT | SHIFT + PAD 12 is hard to guess; MENU shows it beside the entry; with Big Lists the song list covers pads 5-16 (PADS shows them) |
| Export | 3 | EXPORT, AUDIO, Do It | — |
| Save | 5 | SHIFT + PAD 16, Save | not needed: it saves itself |

## A new user's beat, from a recorded sound to reopening it

Walked on one project (test `workflows::a_new_user_makes_a_beat_from_a_recorded_sound_and_opens_it_again`;
with `MPC_WORKFLOW_PNG_DIR` it draws `new-user/NN-*.png`), asking at each step whether the
next press is plain from the screen:

| Task | Route | Changed after the walk |
| --- | --- | --- |
| Record a sample | SAMPLE REC, tap a pad, make the sound, SAMPLE REC | the status line's arrow did not draw in the panel font; it reads "->" now |
| Trim it | K1 START, K2 END on the take's TRIM page | — |
| A two-bar sequence in layers | SEQ, K1 to 2 bars, SEQ REC, PLAY, pads, STOP; again for the second layer | — |
| Fix a mistake | SEQ REC (armed), ERASE, the pad, B3; SHIFT + − undoes, SHIFT + + redoes | ERASE on the Sequence page with SEQ REC off erases a whole sequence; its prompt now says SEQ REC comes first for one pad's notes; "1 event" is no longer "1 events" |
| Add an effect and resample it in | SHIFT + KNOB FX, encoder, push, the pad; SAMPLE, KNOB FX; SHIFT + PAD 11, B2, the pad, B3 | with no empty pad in the bank nothing was green and the coach still said "tap an empty (green) pad"; it now names PAD BANK, a second tap on a pad, or B3 |
| Save and reopen | SHIFT + PAD 16, SAVE; NEW PROJECT, B3; SHIFT + PAD 16, LOAD my-beat | the Project page's coach said only how to leave; it now names what a push or B3 does on the lit row, and the New Project confirmation has its own line |

Judged unclear on that walk and changed since:

- A new project read "(changed)" before anything was done; it is saved as it is made now.
- After a take the coach went back to "Tap pads to play"; on SAMPLE it now says the take is
  on the pad and that K1 START and K2 END trim it.
- The status after the first PLAY in SEQ REC reads RECORDING, as the panel does.
- An empty bank coached "Tap pads to play"; it now says SAMPLE REC records a sound and
  SAMPLE SEL loads one.
- Saving printed the project's full folder path; it names the project.

The lessons (MENU, top row) now walk these routes step by step; see the README's Learn.

Judged still unclear, left as is:

- The PNGs are drawn from a test engine that renders audio only when the walk runs it, so a
  pad that was sounding at the last render stays lit as sounding in later stills; on the
  running app the light goes out with the sound.

## Still different, or not judged

- Chopping while recording is not built (PARITY row R11).
- Rec Length SEQ starts a playing take on the first UI frame after the loop wraps, so
  up to one frame late (R12). The guide does not say whether a stopped take starts the
  sequence; it does not.
- Rows on the display itself stay about 20 points tall, as the device draws them; MENU
  and, on a touchscreen, the long lists open as large sheets instead (44 points or more,
  measured on the laid-out rects at 1280x800 and 400x860), and Settings > Big Lists turns
  the lists back to the display alone.
- On a portrait window the coach line wraps onto two lines rather than shrinking below
  11 points; each message is tested at 1280x800, 800x1280 and 400x860.
- How the lights look on a real touchscreen, and whether the flash rate reads as
  "armed", needs a person in front of the screen.
