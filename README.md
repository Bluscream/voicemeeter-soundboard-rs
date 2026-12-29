# voicemeeter-macro-deck-rs

Two small desktop apps for use with [Voicemeeter](https://vb-audio.com/Voicemeeter/), built on the same Rust and egui code:

- **voicemeeter-soundboard-rs** turns a folder of sound files into buttons and follows changes to the folder.
- **voicemeeter-macro-deck-rs** is a pad of programmable buttons that can import maps from Voicemeeter's
  MacroButtons, without its limit of 80 buttons.

The buttons scale with the window. They are either all on one page, which scrolls when they
would get too small, or split into pages. The *Button rounding* setting goes from rectangles to
circles; from 50 % on, the text curves around the emoji.

This is an independent project, not made or endorsed by VB-Audio.

## Soundboard

Choose a folder, or drop one on the window. Each subfolder becomes a tab. An emoji at the end of
a file name becomes the button's icon: `Mortar Dirt 4 - 💣.mp3`.

## Macro buttons

Right-click a button to change it. Buttons run Voicemeeter scripts when pressed, when released,
and when the app starts, and can have a system-wide shortcut.

An import only reads the MacroButtons map. MIDI, audio triggers, gamepad buttons, GPIO, HID and
button images are not supported, and neither are script commands that MacroButtons handles
itself rather than passing them to Voicemeeter.

## Sound output

| Output | How it plays |
| :--- | :--- |
| Voicemeeter (Windows default) | Voicemeeter's own recorder, through its Remote API, as MacroButtons does. One sound at a time; volume and routing are set in Voicemeeter. |
| Voicemeeter on another PC | The same scripts sent as VBAN text. That PC needs the same sound files and an incoming VBAN text stream with the same name. |
| Built-in player (default elsewhere) | Plays the file itself, to a virtual cable and to your own speakers, with separate volumes. No opus support. |

Voicemeeter does not report whether a file could be loaded, so a missing or unsupported file is
silent.

## Building

```
cargo build --release
```

Linux needs the ALSA development package. System-wide shortcuts there need X11.

Settings are TOML files in the user's configuration folder, or in `MACRO_DECK_CONFIG_DIR` if set.

## Layout

| Path | Contents |
| :--- | :--- |
| `crates/core` | Buttons, map import, folder scanning, grid geometry, playback. No UI. |
| `crates/ui` | The grid, settings, shortcuts and startup code both apps use. |
| `apps/*` | The two apps. |

Checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features`,
`cargo test --workspace`, `cargo doc --workspace --no-deps`.
