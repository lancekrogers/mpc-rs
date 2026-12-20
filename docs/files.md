# Your files

Like the device, the app saves as you work and starts where you left off.
`just run` (or the desktop entry) opens the project that was open last time.
The very first time it makes a project from the bundled kit, `Basic Kit`, with
four sequences ready to play, in the data folder:

| | Settings file | Projects |
| --- | --- | --- |
| Linux | `$XDG_CONFIG_HOME/mpc-rs/settings.json` (`~/.config/...`) | `$XDG_DATA_HOME/mpc-rs/projects/` (`~/.local/share/...`) |
| macOS | `~/Library/Application Support/mpc-rs/settings.json` | `~/Library/Application Support/mpc-rs/projects/` |
| iPad | the app's own folder | Files app: On My iPad > mpc-rs > mpc-rs > projects ([ipad.md](ipad.md)) |
| Windows | `%APPDATA%\mpc-rs\settings.json` | `%APPDATA%\mpc-rs\projects\` |

`MPC_RS_CONFIG_DIR` and `MPC_RS_DATA_DIR` move either folder. The project is
saved by itself, without asking: a few seconds after each change and on quit,
plus takes, exports, imports and saved samples into its `samples/` and
`recordings/`. The Project menu's New, Save As and Load work beside it, so in
the projects folder. `--project DIR` opens another folder instead (term-mpc's
format; try a copy first) and becomes the one the next plain launch opens.

The settings file keeps what belongs to this computer rather than a project:
the input to sample from (by id, with its label), its channels, REC GAIN,
Monitor, the threshold, touch calibrations, the takeover modes, MIDI Config,
the MIDI ports last given with `--midi` and `--midi-out`, the coach line, Big
Lists and Sample Preview once they are set, and the last project. The input, channels, REC GAIN, calibrations, takeover modes
and MIDI Config are also written into the project, where term-mpc reads them,
so a project still carries them. When both have a value, the settings file
wins; a value only the project has is taken over into the settings file. A
saved input that is not plugged in is replaced by the system default for that
run, with a note on the status line, and stays saved for when it comes back.
Choosing an input opens nothing; it is opened when sampling starts.

Lessons run on a practice project in `practice/` in the data folder, beside `projects/`.
It is made fresh for each lesson (whatever is in `practice/` is replaced), so nothing in
it is meant to be kept; your own project waits in memory meanwhile and comes back as it
was. The settings file keeps which lessons are done (`lessonsDone`) and that the first
launch offered them (`lessonsOffered`); while a lesson runs, nothing else in it changes.

`--kit DIR` plays a kit without saving it (settings are still kept).
`--no-project` plays the bundled kit and writes nothing at all, settings
included; the status line then shows `not saved: no project folder`, and takes
stay in memory (up to 20 minutes, or until memory runs out). `--read-only`
also writes nothing at all and shows `read-only`.

SAMPLE SELECT shows `samples/` as folders. SHIFT+B3 there opens a file menu:
new folder, rename, move to a folder, delete and restore. A move or rename
saves the project at once so every pad keeps its sample. Delete never removes
a file: it moves it into `samples/.trash/` at the same path (a `-2` suffix if
that name is taken), clears the pads that used it (SHIFT + − undoes that), and
"restore last deleted" puts it back. The app never empties the trash; delete
files in `samples/.trash/` yourself when you no longer want them. An empty
folder can be deleted; a folder with files in it cannot.

[Back to the README](../README.md)
