//! Running recorder scripts on players that are not Voicemeeter.

use std::path::{Path, PathBuf};

use super::BackendError;
use crate::script::{RecorderCommand, statements};

pub(super) trait Recorder {
    /// Starts a sound without touching the ones that are playing. A looped one repeats until
    /// [`Recorder::stop`].
    fn play(&mut self, path: &Path, looped: bool) -> Result<(), BackendError>;
    /// Stops every sound.
    fn stop(&mut self);
}

/// What stays set between scripts, as in Voicemeeter's recorder.
#[derive(Debug, Default)]
pub(super) struct Tape {
    loaded: Option<PathBuf>,
    looped: bool,
}

/// Runs the recorder commands of a script.
pub(super) fn run(
    recorder: &mut impl Recorder,
    tape: &mut Tape,
    script: &str,
    stop_others: bool,
) -> Result<(), BackendError> {
    for statement in statements(script) {
        match RecorderCommand::parse(statement) {
            Some(RecorderCommand::Load(path)) => tape.loaded = Some(path),
            Some(RecorderCommand::Loop(on)) => tape.looped = on,
            Some(RecorderCommand::Play) => {
                if let Some(path) = &tape.loaded {
                    if stop_others {
                        recorder.stop();
                    }
                    recorder.play(path, tape.looped)?;
                }
            }
            Some(RecorderCommand::Stop) => recorder.stop(),
            None => return Err(BackendError::NeedsVoicemeeter(statement.to_owned())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{self, LOOP_OFF, LOOP_ON};

    #[derive(Default)]
    struct Log(Vec<String>);

    impl Recorder for Log {
        fn play(&mut self, path: &Path, looped: bool) -> Result<(), BackendError> {
            let mode = if looped { " looped" } else { "" };
            self.0.push(format!("{}{mode}", path.display()));
            Ok(())
        }
        fn stop(&mut self) {
            self.0.push("stop".into());
        }
    }

    fn log(scripts: &[&str], stop_others: bool) -> Result<Vec<String>, BackendError> {
        let (mut log, mut tape) = (Log::default(), Tape::default());
        for script in scripts {
            run(&mut log, &mut tape, script, stop_others)?;
        }
        Ok(log.0)
    }

    #[test]
    fn plays_what_was_loaded() -> Result<(), BackendError> {
        let play = script::play(Path::new("/a - 💣.mp3")).unwrap_or_default();
        assert!(
            log(&["Recorder.play=1"], false)?.is_empty(),
            "nothing is loaded yet"
        );
        assert_eq!(
            log(&[&play, "Recorder.stop=1;Recorder.play=1"], false)?,
            ["/a - 💣.mp3", "stop", "/a - 💣.mp3"]
        );
        assert!(matches!(
            log(&["Strip[0].mute=1"], false),
            Err(BackendError::NeedsVoicemeeter(_))
        ));
        Ok(())
    }

    #[test]
    fn a_new_sound_stops_the_others_only_when_wanted() -> Result<(), BackendError> {
        let two = "Recorder.load=\"/a\";Recorder.play=1;Recorder.load=\"/b\";Recorder.play=1;";
        assert_eq!(log(&[two], true)?, ["stop", "/a", "stop", "/b"]);
        assert_eq!(log(&[two], false)?, ["/a", "/b"]);
        Ok(())
    }

    #[test]
    fn looping_lasts_until_switched_off() -> Result<(), BackendError> {
        let play = "Recorder.load=\"/a\";Recorder.play=1;";
        assert_eq!(
            log(&[LOOP_ON, play, LOOP_OFF, play], false)?,
            ["/a looped", "/a"]
        );
        Ok(())
    }
}
