//! Plays sound files through Voicemeeter, or one of the other sound outputs, from the command
//! line. Uses the settings of the soundboard window.
#![forbid(unsafe_code)]

mod play;

use std::path::PathBuf;

use anyhow::Context as _;
use clap::Parser;
use macro_deck_core::args::OutputArgs;
use macro_deck_core::{DeckSettings, settings, store};
use serde::{Deserialize, Serialize};

/// Plays a sound file with the settings of the soundboard.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    /// Sound file to play.
    #[arg(required_unless_present = "stop")]
    file: Option<PathBuf>,
    /// Repeat the file until Ctrl+C.
    #[arg(long = "loop", requires = "file")]
    looped: bool,
    /// Return at once and let Voicemeeter play the file.
    #[arg(long, requires = "file")]
    detach: bool,
    /// Stop what Voicemeeter's recorder plays, including a loop.
    #[arg(long, conflicts_with = "file")]
    stop: bool,
    #[command(flatten)]
    output: OutputArgs,
}

/// The part of the soundboard's settings that matters without a window.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    deck: DeckSettings,
}

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let cli = Cli::parse();
    let path = settings::file(settings::SOUNDBOARD).context("no folder for settings was found")?;
    let (config, _): (Config, _) = store::load_with(&path, &cli.output.overrides())?;
    let output = config.deck.output;
    match &cli.file {
        Some(file) => play::file(
            output,
            file,
            play::Mode {
                looped: cli.looped,
                detach: cli.detach,
            },
        ),
        None => play::stop(output),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines() -> Result<(), clap::Error> {
        let parse = |args: &[&str]| Cli::try_parse_from([&["app"], args].concat());
        let play = parse(&["a b.mp3", "--loop", "--output", "vban"])?;
        assert_eq!(play.file, Some("a b.mp3".into()));
        assert!(play.looped && !play.detach);
        assert!(parse(&["--stop"])?.stop);
        for wrong in [&[][..], &["--loop"], &["--detach"], &["a.mp3", "--stop"]] {
            assert!(parse(wrong).is_err(), "{wrong:?}");
        }
        Ok(())
    }
}
