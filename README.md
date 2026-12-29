<p align="center">
  <img src="docs/banner.svg" alt="voicemeeter-soundboard-rs: a soundboard and macro buttons for Voicemeeter" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Bluscream/voicemeeter-soundboard-rs/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Bluscream/voicemeeter-soundboard-rs?style=flat-square&color=16a3c4"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-056a82?style=flat-square"></a>
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-dea584?style=flat-square&logo=rust&logoColor=white">
  <img alt="Windows x86_64" src="https://img.shields.io/badge/platform-Windows%20x86__64-0a7fb5?style=flat-square">
  <a href="https://vb-audio.com/Voicemeeter/"><img alt="For Voicemeeter" src="https://img.shields.io/badge/for-Voicemeeter-55a55f?style=flat-square"></a>
  <br>
  <a href="https://github.com/Bluscream/voicemeeter-soundboard-rs/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/Bluscream/voicemeeter-soundboard-rs/total?style=flat-square&color=16a3c4"></a>
  <a href="https://github.com/Bluscream/voicemeeter-soundboard-rs/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/Bluscream/voicemeeter-soundboard-rs?style=flat-square&color=b8469e"></a>
  <a href="https://github.com/Bluscream/voicemeeter-soundboard-rs/commits"><img alt="Last commit" src="https://img.shields.io/github/last-commit/Bluscream/voicemeeter-soundboard-rs?style=flat-square&color=056a82"></a>
</p>

<p align="center">
  <b>Turn a folder of sounds into buttons and play them through Voicemeeter.</b><br>
  Three small Windows programs. Each is a single <code>.exe</code> that needs no installation,
  and the windows use about 10 MB of memory.
</p>

<p align="center">
  <img src="docs/screenshots/soundboard.png" alt="The soundboard: a tab for each folder and a colored button with an emoji for each sound" width="860">
</p>

## Download

| Program | What it does | Download |
| :--- | :--- | :--- |
| **Soundboard** | Turns a folder of sound files into buttons. | [voicemeeter-soundboard-rs-gui.exe](https://github.com/Bluscream/voicemeeter-soundboard-rs/releases/latest/download/voicemeeter-soundboard-rs-gui.exe) |
| **Macro Deck** | Programmable buttons. Can import maps from Voicemeeter's MacroButtons, without its limit of 80 buttons. | [voicemeeter-macro-deck-rs.exe](https://github.com/Bluscream/voicemeeter-soundboard-rs/releases/latest/download/voicemeeter-macro-deck-rs.exe) |
| **Command line** | Plays single sound files from a script or shortcut. | [voicemeeter-soundboard-rs-cli.exe](https://github.com/Bluscream/voicemeeter-soundboard-rs/releases/latest/download/voicemeeter-soundboard-rs-cli.exe) |

The programs work independently, so download only what you need. They are not signed, so Windows may
warn you at the first start. The file hashes are in the
[release notes](https://github.com/Bluscream/voicemeeter-soundboard-rs/releases/latest).

<img src="docs/banner-soundboard.svg" alt="Soundboard" width="100%">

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

<p align="center">
  <img src="docs/screenshots/soundboard-round.png" alt="The soundboard with round buttons and curved text" width="720">
</p>

<img src="docs/banner-macro-deck.svg" alt="Macro Deck" width="100%">

Right-click a button to change it. Buttons run Voicemeeter scripts when pressed, when released, and
when the program starts, and can have a system-wide shortcut.

<p align="center">
  <img src="docs/screenshots/macro-deck.png" alt="Macro Deck with twelve example buttons" width="720">
</p>

An import only reads the MacroButtons map. MIDI, audio triggers, gamepad buttons, GPIO, HID and
button images are not supported, and neither are script commands that MacroButtons handles itself
rather than passing them to Voicemeeter.

<img src="docs/banner-cli.svg" alt="Command line" width="100%">

It uses the sound output that is set in the soundboard:

```
voicemeeter-soundboard-rs-cli sound.mp3            # play a file and wait for its end
voicemeeter-soundboard-rs-cli sound.mp3 --loop     # repeat it until Ctrl+C
voicemeeter-soundboard-rs-cli sound.mp3 --detach   # return at once; Voicemeeter plays on
voicemeeter-soundboard-rs-cli --stop               # stop Voicemeeter's recorder and its loop
```

All three programs have an argument for every setting that matters to them, for example
`--output vban`. These count for that run only and are not saved. `--help` lists them.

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

[MIT](LICENSE). This is an independent project, not made or endorsed by VB-Audio.

On Linux with WayVR? See [wayvr-soundboard](https://github.com/Bluscream/wayvr-soundboard).
