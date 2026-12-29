# voicemeeter-soundboard-rs

Small, fast Windows programs for playing sounds through
[Voicemeeter](https://vb-audio.com/Voicemeeter/), written in Rust:

| Program | What it is |
| :--- | :--- |
| **voicemeeter-soundboard-rs-gui** | A soundboard that turns a folder of sound files into buttons. |
| **voicemeeter-soundboard-rs-cli** | Plays single sound files from the command line. |
| **voicemeeter-macro-deck-rs** | A pad of programmable buttons that can import maps from Voicemeeter's MacroButtons, without its limit of 80 buttons. |

Each one is a single `.exe` that needs no installation. The windows need about 10 MB of memory.

This is an independent project, not made or endorsed by VB-Audio.

## Soundboard

Choose a folder, drop one on the window, or start the program with `--folder <path>`. Each subfolder
becomes a tab, and changes to the folder show up at once. An emoji at the end of a file name becomes
the button's icon: `Mortar Dirt 4 - 💣.mp3`.

| Click | What it does |
| :--- | :--- |
| Left | Plays the sound. The button pulses while it plays. |
| Right | Repeats the sound. Right-click again, press Stop or play another sound to end it. |
| Middle | Shows the file in Explorer and copies its full path. |

All buttons always fit the window, on one page or split into several. *Button rounding* goes from
rectangles to circles; from 50 % on, the text curves around the emoji.

## Command line

`voicemeeter-soundboard-rs-cli` uses the sound output that is set in the soundboard:

```
voicemeeter-soundboard-rs-cli sound.mp3            # play a file and wait for its end
voicemeeter-soundboard-rs-cli sound.mp3 --loop     # repeat it until Ctrl+C
voicemeeter-soundboard-rs-cli sound.mp3 --detach   # return at once; Voicemeeter plays on
voicemeeter-soundboard-rs-cli --stop               # stop Voicemeeter's recorder and its loop
```

All three programs have an argument for every setting that matters to them, for example
`--output vban`. These count for that run only and are not saved. `--help` lists them.

## Macro deck

Right-click a button to change it. Buttons run Voicemeeter scripts when pressed, when released, and
when the program starts, and can have a system-wide shortcut.

An import only reads the MacroButtons map. MIDI, audio triggers, gamepad buttons, GPIO, HID and
button images are not supported, and neither are script commands that MacroButtons handles itself
rather than passing them to Voicemeeter.

## Sound output

| Output | How it plays |
| :--- | :--- |
| Voicemeeter | Voicemeeter's own recorder, through its Remote API, as MacroButtons does. Volume and routing are set in Voicemeeter. |
| Voicemeeter on another PC | The same scripts, sent as VBAN text. That PC needs the same sound files and an incoming VBAN text stream with the same name. |
| Built-in player | Plays the file itself, to a virtual cable or Voicemeeter input and to your own speakers, with separate volumes. |

Voicemeeter's recorder plays one sound at a time. To overlap sounds, use the built-in player, send to
a Voicemeeter input and turn off *Stop other sounds when playing a new one*.

## Settings

Settings are TOML files in `%APPDATA%\macro-deck\config`, or in the folder that `MACRO_DECK_CONFIG_DIR`
names. The windows are drawn on the CPU, which needs little memory; *Draw with the graphics card*
switches to OpenGL at the next start.

## Building

```
cargo build --release
```

| Path | Contents |
| :--- | :--- |
| `apps/` | The three programs. |
| `crates/core` | Settings, arguments, sound folders, buttons, map import and playback. No user interface. |
| `crates/ui` | What the two windows share: the button grid, settings, shortcuts and startup. |

Checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`. With `--no-default-features`, the windows have
no OpenGL code and no setting for it.

## License

[MIT](LICENSE)
