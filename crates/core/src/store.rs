//! Loading and saving TOML files.

use std::path::{Path, PathBuf};

use serde::{Serialize, de::DeserializeOwned};
use toml::{Table, Value};

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    #[error("cannot access {path}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{path} is not a valid settings file")]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("the settings could not be written as TOML")]
    Serialize(#[from] toml::ser::Error),
    #[error("an argument has an unusable value")]
    Override(#[source] toml::de::Error),
}

/// A setting that is different for this run only.
#[derive(Debug, Clone, PartialEq)]
pub struct Override {
    /// Path of the setting in the file, such as `deck.layout.gap`.
    key: String,
    /// `None` leaves the setting out.
    value: Option<Value>,
}

impl Override {
    #[must_use]
    pub fn new(key: &str, value: Option<Value>) -> Self {
        Self {
            key: key.to_owned(),
            value,
        }
    }

    #[must_use]
    pub fn set(key: &str, value: Value) -> Self {
        Self::new(key, Some(value))
    }

    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }
}

/// Keeps [`Override`]s out of the settings file.
#[derive(Debug, Default)]
pub struct Pins(Vec<Pin>);

#[derive(Debug)]
struct Pin {
    key: String,
    saved: Option<Value>,
    used: Option<Value>,
}

fn get(table: &Table, key: &str) -> Option<Value> {
    let mut parts = key.split('.');
    let first = table.get(parts.next()?)?;
    parts
        .try_fold(first, |value, part| value.get(part))
        .cloned()
}

fn put(table: &mut Table, key: &str, value: Option<Value>) {
    if let Some((first, rest)) = key.split_once('.') {
        let inner = table
            .entry(first)
            .or_insert_with(|| Value::Table(Table::new()));
        if let Value::Table(inner) = inner {
            put(inner, rest, value);
        }
    } else if let Some(value) = value {
        table.insert(key.to_owned(), value);
    } else {
        table.remove(key);
    }
}

/// Like [`load`], with some settings changed for this run. Save with [`save_with`].
///
/// # Errors
/// Returns an error when the file is unusable or an override does not fit its setting.
pub fn load_with<T: Serialize + DeserializeOwned + Default>(
    path: &Path,
    overrides: &[Override],
) -> Result<(T, Pins), StoreError> {
    let saved: T = load(path)?;
    if overrides.is_empty() {
        return Ok((saved, Pins::default()));
    }
    let saved = Table::try_from(saved)?;
    let mut table = saved.clone();
    for change in overrides {
        put(&mut table, &change.key, change.value.clone());
    }
    let config: T = table.try_into().map_err(StoreError::Override)?;
    // As the program writes it, which can differ in the last digits of a number.
    let used = Table::try_from(&config)?;
    let pins = overrides
        .iter()
        .map(|change| Pin {
            key: change.key.clone(),
            saved: get(&saved, &change.key),
            used: get(&used, &change.key),
        })
        .collect();
    Ok((config, Pins(pins)))
}

/// Like [`save`], but writes the saved value of every override that was not changed since.
///
/// # Errors
/// Returns an error when the file cannot be written.
pub fn save_with<T: Serialize>(path: &Path, value: &T, pins: &Pins) -> Result<(), StoreError> {
    if pins.0.is_empty() {
        return save(path, value);
    }
    let mut table = Table::try_from(value)?;
    for pin in &pins.0 {
        if get(&table, &pin.key) == pin.used {
            put(&mut table, &pin.key, pin.saved.clone());
        }
    }
    save(path, &table)
}

/// Reads a TOML file; a missing file gives the defaults.
///
/// # Errors
/// Returns an error when the file exists but cannot be read or parsed.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> Result<T, StoreError> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).map_err(|source| StoreError::Parse {
            path: path.to_path_buf(),
            source,
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(source) => Err(StoreError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Writes a TOML file through a temporary file, so a crash cannot leave half a file behind.
///
/// # Errors
/// Returns an error when the file cannot be written.
pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    let text = toml::to_string_pretty(value)?;
    let io = |source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    let temporary = path.with_extension("toml.tmp");
    std::fs::write(&temporary, text).map_err(io)?;
    std::fs::rename(&temporary, path).map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Button;

    #[test]
    fn overrides_are_not_saved() -> Result<(), Box<dyn std::error::Error>> {
        use crate::backend::{BackendKind, OutputSettings};
        use crate::layout::GridSpec;
        #[derive(Debug, Default, PartialEq, Serialize, serde::Deserialize)]
        #[serde(default)]
        struct Config {
            layout: GridSpec,
            output: OutputSettings,
        }
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("c.toml");
        let mut before = Config::default();
        before.layout.per_page = Some(40);
        before.output.vban.host = "pc".into();
        save(&path, &before)?;

        let changes = [
            Override::set("layout.rounding", Value::Float(0.3)),
            Override::new("layout.per_page", None),
            Override::set("output.kind", Value::String("local".into())),
            Override::set("output.vban.host", Value::String("other".into())),
        ];
        let (mut config, pins): (Config, Pins) = load_with(&path, &changes)?;
        assert_eq!(config.layout.per_page, None);
        assert_eq!(config.output.kind, BackendKind::Local);
        // One setting is changed in the window, and one of the overridden ones, too.
        config.layout.gap = 3.0;
        config.output.vban.host = "new".into();
        save_with(&path, &config, &pins)?;

        before.layout.gap = 3.0;
        before.output.vban.host = "new".into();
        assert_eq!(load::<Config>(&path)?, before);

        let wrong = [Override::set("layout.gap", Value::String("x".into()))];
        assert!(matches!(
            load_with::<Config>(&path, &wrong),
            Err(StoreError::Override(_))
        ));
        Ok(())
    }

    #[test]
    fn round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("new").join("b.toml");
        assert_eq!(load::<Button>(&path)?, Button::default());
        let button = Button {
            name: "💣".into(),
            on: "Recorder.load=\"D:\\ä.mp3\";".into(),
            ..Button::default()
        };
        save(&path, &button)?;
        save(&path, &button)?;
        assert_eq!(load::<Button>(&path)?, button);
        std::fs::write(&path, "name = [")?;
        assert!(matches!(
            load::<Button>(&path),
            Err(StoreError::Parse { .. })
        ));
        Ok(())
    }
}
