//! Loading and saving TOML files.

use std::path::{Path, PathBuf};

use serde::{Serialize, de::DeserializeOwned};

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
