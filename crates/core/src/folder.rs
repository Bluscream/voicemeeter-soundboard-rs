//! Turning a folder of sound files into buttons, and following changes to it.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use notify::{EventKind, RecursiveMode, Watcher};

use crate::board::{Button, ButtonColor};
use crate::library::Library;
use crate::script;

/// Copying files raises many events; the folder is rescanned once it has been quiet this long.
const QUIET: Duration = Duration::from_millis(300);

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FolderError {
    #[error("the sound folder could not be read")]
    Scan(#[from] crate::library::NotADirectory),
    #[error("changes to the sound folder are not followed: {0}")]
    Watch(#[from] notify::Error),
}

/// The sounds of one subfolder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub buttons: Vec<Button>,
}

/// A folder of this name is only a container: its subfolders become the groups.
const CONTAINER: &str = "Sounds";

/// Scans `root` once.
///
/// # Errors
/// Returns an error when the folder does not exist.
pub fn scan(root: &Path) -> Result<Vec<Group>, FolderError> {
    let library = crate::library::scan(&[root.to_path_buf()], &[CONTAINER.to_owned()])?;
    Ok(groups(&library))
}

fn groups(library: &Library) -> Vec<Group> {
    library
        .tabs
        .iter()
        .map(|tab| Group {
            name: tab.name.clone(),
            buttons: tab
                .sounds
                .iter()
                .filter_map(|sound| {
                    let Some(on) = script::play(&sound.path) else {
                        log::warn!("{} has an unusable file name", sound.path.display());
                        return None;
                    };
                    let (icon, name) = split_icon(&sound.title);
                    Some(Button {
                        name: icon.to_owned(),
                        subname: name.to_owned(),
                        color: ButtonColor::for_text(&sound.title),
                        on,
                        ..Button::default()
                    })
                })
                .collect(),
        })
        .collect()
}

/// Splits `Mortar Dirt 4 - 💣` into the icon `💣` and the name `Mortar Dirt 4`.
fn split_icon(title: &str) -> (&str, &str) {
    match title.rsplit_once(" - ") {
        Some((name, icon))
            if !icon.trim().is_empty()
                && !icon.chars().any(char::is_alphabetic)
                && has_symbol(icon) =>
        {
            (icon.trim(), name.trim())
        }
        _ => ("", title),
    }
}

/// Tells `💣` or `#️⃣` from a plain number such as the `2` in `Track - 2`.
fn has_symbol(text: &str) -> bool {
    text.chars().any(|c| !c.is_ascii() && !c.is_whitespace())
}

/// Follows a sound folder until dropped.
#[derive(Debug)]
pub struct FolderWatch {
    // Dropping the watcher closes the channel, which ends the scanning thread.
    _watcher: Option<notify::RecommendedWatcher>,
}

impl FolderWatch {
    /// Scans `root` in the background now and after every change, passing each result to
    /// `on_scan`. A folder that can be read but not watched is still scanned once; the second
    /// value then tells why.
    pub fn start(
        root: PathBuf,
        on_scan: impl Fn(Result<Vec<Group>, FolderError>) + Send + 'static,
    ) -> (Self, Option<FolderError>) {
        let (tx, rx) = mpsc::channel();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            match event {
                // Playing a sound reads the file, which must not trigger a rescan.
                Ok(event) if matches!(event.kind, EventKind::Access(_)) => {}
                Ok(_) => {
                    // The receiver only goes away together with this watcher.
                    let _ = tx.send(());
                }
                Err(e) => log::warn!("watching the sound folder: {e}"),
            }
        })
        .and_then(|mut watcher| {
            watcher.watch(&root, RecursiveMode::Recursive)?;
            Ok(watcher)
        });
        std::thread::spawn(move || {
            on_scan(scan(&root));
            while rx.recv().is_ok() {
                while rx.recv_timeout(QUIET).is_ok() {}
                on_scan(scan(&root));
            }
        });
        let (watcher, problem) = match watcher {
            Ok(watcher) => (Some(watcher), None),
            Err(e) => (None, Some(e.into())),
        };
        (Self { _watcher: watcher }, problem)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_come_from_the_file_name() {
        assert_eq!(split_icon("Mortar Dirt 4 - 💣"), ("💣", "Mortar Dirt 4"));
        assert_eq!(split_icon("AC130 Above! - ✈️"), ("✈️", "AC130 Above!"));
        assert_eq!(split_icon("Gay - 🏳️‍🌈"), ("🏳️‍🌈", "Gay"));
        assert_eq!(split_icon("Artist - Song"), ("", "Artist - Song"));
        assert_eq!(split_icon("Track - 2"), ("", "Track - 2"));
        assert_eq!(split_icon("Hey"), ("", "Hey"));
    }

    #[test]
    fn follows_new_files() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        std::fs::write(dir.path().join("a.mp3"), b"")?;
        let (tx, rx) = mpsc::channel();
        let (_watch, problem) = FolderWatch::start(dir.path().to_path_buf(), move |r| {
            let _ = tx.send(r.map(|g| g.iter().map(|g| g.buttons.len()).sum::<usize>()));
        });
        assert!(problem.is_none(), "{problem:?}");
        let wait = Duration::from_secs(10);
        assert_eq!(rx.recv_timeout(wait)??, 1);
        std::fs::create_dir(dir.path().join("More"))?;
        std::fs::write(dir.path().join("More").join("b - 💣.mp3"), b"")?;
        // The folder and the file may arrive as separate scans.
        while rx.recv_timeout(wait)?? != 2 {}
        Ok(())
    }
}
