//! Command line arguments that the programs share: one for every setting.

use std::str::FromStr;

use clap::{ArgAction, Args};
use toml::Value;

use crate::backend::BackendKind;
use crate::store::Override;

/// Settings for this run only; the saved ones stay as they are.
#[derive(Debug, Default, Args)]
pub struct DeckArgs {
    #[command(flatten)]
    window: WindowArgs,
    #[command(flatten)]
    output: OutputArgs,
}

/// How the window looks.
#[derive(Debug, Default, Args)]
#[command(next_help_heading = "Settings for this run (not saved)")]
pub struct WindowArgs {
    /// Keep the window above others.
    #[arg(long, value_name = "BOOL", num_args = 0..=1, require_equals = true, default_missing_value = "true", action = ArgAction::Set)]
    always_on_top: Option<bool>,
    /// Draw with the graphics card.
    #[arg(long, value_name = "BOOL", num_args = 0..=1, require_equals = true, default_missing_value = "true", action = ArgAction::Set)]
    gpu: Option<bool>,
    /// Buttons per page, or `off` for a single page.
    #[arg(long, value_name = "N|off")]
    per_page: Option<PerPage>,
    /// Space between buttons.
    #[arg(long, value_name = "PIXELS", value_parser = gap)]
    gap: Option<f32>,
    /// Button rounding: 0 for rectangles, 100 for circles.
    #[arg(long, value_name = "PERCENT", value_parser = rounding)]
    rounding: Option<f32>,
}

/// Where sounds go.
#[derive(Debug, Default, Args)]
#[command(next_help_heading = "Settings for this run (not saved)")]
pub struct OutputArgs {
    /// Sound output: `voicemeeter`, `vban` or `local`.
    #[arg(long, value_name = "OUTPUT", value_parser = output)]
    output: Option<BackendKind>,
    /// Stop other sounds when playing a new one.
    #[arg(long, value_name = "BOOL", num_args = 0..=1, require_equals = true, default_missing_value = "true", action = ArgAction::Set)]
    stop_others: Option<bool>,
    /// Address of the PC with Voicemeeter, for `vban`.
    #[arg(long, value_name = "ADDRESS")]
    vban_host: Option<String>,
    #[arg(long, value_name = "PORT", help = "Port of that PC")]
    vban_port: Option<u16>,
    #[arg(long, value_name = "NAME", help = "Name of the VBAN text stream")]
    vban_stream: Option<String>,
    /// Sound folder on this PC, for `vban`.
    #[arg(long, value_name = "FOLDER")]
    vban_local_folder: Option<String>,
    /// The same folder as the other PC sees it.
    #[arg(long, value_name = "FOLDER")]
    vban_remote_folder: Option<String>,
    /// Device that others hear, for `local`; empty for none.
    #[arg(long, value_name = "NAME")]
    send_device: Option<String>,
    /// How loud others hear sounds, for `local`.
    #[arg(long, value_name = "PERCENT", value_parser = volume)]
    send_volume: Option<f32>,
    /// Device that you hear, for `local`; empty for the system default.
    #[arg(long, value_name = "NAME")]
    listen_device: Option<String>,
    /// How loud you hear sounds, for `local`.
    #[arg(long, value_name = "PERCENT", value_parser = volume)]
    listen_volume: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
struct PerPage(Option<usize>);

impl FromStr for PerPage {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text.parse() {
            _ if text == "off" => Ok(Self(None)),
            Ok(n @ 1..=500) => Ok(Self(Some(n))),
            _ => Err("expected a number from 1 to 500, or \"off\"".into()),
        }
    }
}

fn number(text: &str, max: f32) -> Result<f32, String> {
    match text.trim().trim_end_matches('%').trim_end().parse::<f32>() {
        Ok(n) if (0.0..=max).contains(&n) => Ok(n),
        _ => Err(format!("expected a number from 0 to {max}")),
    }
}

fn gap(text: &str) -> Result<f32, String> {
    number(text, 40.0)
}

fn rounding(text: &str) -> Result<f32, String> {
    number(text, 100.0).map(|n| n / 100.0)
}

fn volume(text: &str) -> Result<f32, String> {
    number(text, 150.0).map(|n| n / 100.0)
}

/// Uses the names of the settings file.
fn output(text: &str) -> Result<BackendKind, String> {
    let name = |kind: &BackendKind| {
        Value::try_from(kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    BackendKind::ALL
        .iter()
        .find(|kind| name(kind) == text)
        .copied()
        .ok_or_else(|| {
            let names: Vec<_> = BackendKind::ALL.iter().map(name).collect();
            format!("expected one of: {}", names.join(", "))
        })
}

fn float(value: Option<f32>) -> Option<Value> {
    value.map(|v| Value::Float(v.into()))
}

fn text(value: Option<&String>) -> Option<Value> {
    value.cloned().map(Value::String)
}

/// Only the settings that were given.
fn given<const N: usize>(all: [(&str, Option<Value>); N]) -> Vec<Override> {
    all.into_iter()
        .filter_map(|(key, value)| Some(Override::set(key, value?)))
        .collect()
}

impl WindowArgs {
    /// The given arguments as changes to the settings file.
    #[must_use]
    pub fn overrides(&self) -> Vec<Override> {
        let mut all = given([
            ("deck.always_on_top", self.always_on_top.map(Value::Boolean)),
            ("deck.gpu", self.gpu.map(Value::Boolean)),
            ("deck.layout.gap", float(self.gap)),
            ("deck.layout.rounding", float(self.rounding)),
        ]);
        let number = |n: usize| i64::try_from(n).ok().map(Value::Integer);
        all.extend(
            self.per_page
                .map(|PerPage(n)| Override::new("deck.layout.per_page", n.and_then(number))),
        );
        all
    }
}

impl OutputArgs {
    /// The given arguments as changes to the settings file.
    #[must_use]
    pub fn overrides(&self) -> Vec<Override> {
        let kind = self.output.and_then(|k| Value::try_from(k).ok());
        let port = self.vban_port.map(|p| Value::Integer(p.into()));
        given([
            ("deck.output.kind", kind),
            (
                "deck.output.stop_others",
                self.stop_others.map(Value::Boolean),
            ),
            ("deck.output.vban.host", text(self.vban_host.as_ref())),
            ("deck.output.vban.port", port),
            ("deck.output.vban.stream", text(self.vban_stream.as_ref())),
            (
                "deck.output.vban.local_folder",
                text(self.vban_local_folder.as_ref()),
            ),
            (
                "deck.output.vban.remote_folder",
                text(self.vban_remote_folder.as_ref()),
            ),
            (
                "deck.output.local.send_device",
                text(self.send_device.as_ref()),
            ),
            ("deck.output.local.send_volume", float(self.send_volume)),
            (
                "deck.output.local.listen_device",
                text(self.listen_device.as_ref()),
            ),
            ("deck.output.local.listen_volume", float(self.listen_volume)),
        ])
    }
}

impl DeckArgs {
    /// The given arguments as changes to the settings file.
    #[must_use]
    pub fn overrides(&self) -> Vec<Override> {
        [self.window.overrides(), self.output.overrides()].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::DeckSettings;
    use clap::Parser;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Parser)]
    struct Cli {
        file: Option<String>,
        #[command(flatten)]
        deck: DeckArgs,
    }

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Config {
        deck: DeckSettings,
    }

    #[test]
    fn every_setting_has_an_argument() -> Result<(), Box<dyn std::error::Error>> {
        let cli = Cli::try_parse_from([
            "app",
            "--always-on-top",
            "--gpu",
            "--per-page=7",
            "--gap=1",
            "--rounding=30%",
            "--output=local",
            "--stop-others=false",
            "--vban-host=h",
            "--vban-port=1",
            "--vban-stream=s",
            "--vban-local-folder=l",
            "--vban-remote-folder=r",
            "--send-device=a",
            "--send-volume=40",
            "--listen-device=b",
            "--listen-volume=50",
        ])?;
        let given: Vec<String> = cli
            .deck
            .overrides()
            .iter()
            .map(|o| o.key().into())
            .collect();

        let mut known = Vec::new();
        let mut open = vec![(
            String::new(),
            Value::try_from(Config {
                deck: DeckSettings {
                    layout: crate::layout::GridSpec {
                        per_page: Some(1),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            })?,
        )];
        while let Some((key, value)) = open.pop() {
            if let Value::Table(table) = value {
                open.extend(table.into_iter().map(|(name, value)| {
                    let dot = if key.is_empty() { "" } else { "." };
                    (format!("{key}{dot}{name}"), value)
                }));
            } else {
                known.push(key);
            }
        }
        for key in &known {
            assert!(given.contains(key), "{key} has no argument");
        }
        assert_eq!(known.len(), given.len(), "an argument changes nothing");

        let dir = std::env::temp_dir().join("macro-deck-no-such-file.toml");
        let (config, _): (Config, _) = crate::store::load_with(&dir, &cli.deck.overrides())?;
        assert_eq!(config.deck.layout.per_page, Some(7));
        assert!((config.deck.layout.rounding - 0.3).abs() < 0.001);
        assert_eq!(config.deck.output.kind, BackendKind::Local);
        assert!(!config.deck.output.stop_others);
        assert!((config.deck.output.local.send_volume - 0.4).abs() < 0.001);
        Ok(())
    }

    #[test]
    fn switches_do_not_swallow_the_file() -> Result<(), clap::Error> {
        let cli = Cli::try_parse_from(["app", "--gpu", "a.mp3"])?;
        assert_eq!(cli.file.as_deref(), Some("a.mp3"));
        assert_eq!(cli.deck.window.gpu, Some(true));
        Ok(())
    }

    #[test]
    fn mistakes_are_reported() {
        for wrong in [
            "--rounding=200",
            "--per-page=0",
            "--output=tape",
            "--gap=x",
            "--nope",
        ] {
            assert!(Cli::try_parse_from(["app", wrong]).is_err(), "{wrong}");
        }
    }
}
