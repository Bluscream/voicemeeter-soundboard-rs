//! Runs button scripts on a worker thread, so slow devices never stall the window.

use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use rodio::{Decoder, Source};

use crate::backend::{Backends, OutputSettings};
use crate::script;

/// What the engine last reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// The output works; the text names it.
    Ready(String),
    Failed(String),
}

/// Reported after every command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// The script this is about; `None` for a change of the settings.
    pub id: Option<ScriptId>,
    pub status: Status,
    /// How long the sound takes that the script started, if it started one.
    pub length: Option<Duration>,
}

/// Tells the scripts given to one [`Engine`] apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptId(u64);

enum Command {
    Configure(OutputSettings),
    Run(ScriptId, String),
}

/// Handle to the worker thread. Dropping it stops playback and signs out of Voicemeeter.
#[derive(Debug)]
pub struct Engine {
    commands: Option<Sender<Command>>,
    worker: Option<JoinHandle<()>>,
    next_id: u64,
}

impl Engine {
    /// Starts the worker. `on_event` is called on the worker thread after every command.
    pub fn start(settings: OutputSettings, on_event: impl Fn(Event) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let mut backends = Backends::new(settings);
            let changed = |result| Event {
                id: None,
                status: status(result),
                length: None,
            };
            on_event(changed(backends.connect()));
            for command in rx {
                on_event(match command {
                    Command::Configure(settings) => {
                        backends.configure(settings);
                        changed(backends.connect())
                    }
                    Command::Run(id, script) => {
                        let result = backends.run(&script);
                        // Read afterwards, so that it does not delay the sound.
                        let length = result.as_ref().ok().and_then(|_| sound_length(&script));
                        Event {
                            id: Some(id),
                            status: status(result),
                            length,
                        }
                    }
                });
            }
        });
        Self {
            commands: Some(tx),
            worker: Some(worker),
            next_id: 0,
        }
    }

    pub fn configure(&self, settings: OutputSettings) {
        self.send(Command::Configure(settings));
    }

    /// Queues a script. `None` for an empty one, which is ignored.
    pub fn run(&mut self, script: &str) -> Option<ScriptId> {
        if script.trim().is_empty() {
            return None;
        }
        let id = ScriptId(self.next_id);
        self.next_id += 1;
        self.send(Command::Run(id, script.to_owned()));
        Some(id)
    }

    fn send(&self, command: Command) {
        if let Some(tx) = &self.commands
            && tx.send(command).is_err()
        {
            log::error!("the playback thread has stopped");
        }
    }
}

/// Length of the sound that `script` starts. Voicemeeter does not tell when a sound ends, so
/// this is the only way to know for every output.
fn sound_length(script: &str) -> Option<Duration> {
    if !script::plays(script) {
        return None;
    }
    let path = script::sound_file(script)?;
    let file = std::fs::File::open(&path)
        .inspect_err(|e| log::warn!("{}: {e}", path.display()))
        .ok()?;
    Decoder::try_from(file).ok()?.total_duration()
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.commands = None;
        if self.worker.take().is_some_and(|w| w.join().is_err()) {
            log::error!("the playback thread crashed");
        }
    }
}

fn status(result: Result<String, crate::backend::BackendError>) -> Status {
    match result {
        Ok(text) => Status::Ready(text),
        Err(e) => {
            log::warn!("{e}");
            Status::Failed(e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{BackendKind, VbanSettings};
    use std::net::UdpSocket;

    #[test]
    fn scripts_reach_the_backend_in_order() -> Result<(), Box<dyn std::error::Error>> {
        let receiver = UdpSocket::bind("127.0.0.1:0")?;
        receiver.set_read_timeout(Some(Duration::from_secs(5)))?;
        let (tx, rx) = mpsc::channel();
        let mut engine = Engine::start(
            OutputSettings {
                kind: BackendKind::Vban,
                vban: VbanSettings {
                    host: "127.0.0.1".into(),
                    port: receiver.local_addr()?.port(),
                    ..VbanSettings::default()
                },
                ..OutputSettings::default()
            },
            move |s| {
                let _ = tx.send(s);
            },
        );
        engine.run("a=1");
        engine.run("  ");
        engine.run("b=1");
        let mut buffer = [0; 1500];
        for expected in ["a=1", "b=1"] {
            let n = receiver.recv(&mut buffer)?;
            assert_eq!(std::str::from_utf8(&buffer[28..n])?, expected);
        }
        // Only now: Windows can discard datagrams in flight when the sending socket closes.
        drop(engine);
        let events: Vec<Event> = rx.iter().collect();
        assert_eq!(events.len(), 3, "connect plus two scripts");
        assert!(
            events.iter().all(|e| matches!(e.status, Status::Ready(_))),
            "{events:?}"
        );
        assert_eq!(events[0].id, None);
        assert_ne!(events[1].id, events[2].id);
        Ok(())
    }

    #[test]
    fn reads_the_length_of_a_sound() -> Result<(), Box<dyn std::error::Error>> {
        // Half a second of silence: 8000 mono samples per second, 16 bits each.
        let samples = [0_u8; 8000];
        let mut wav = b"RIFF".to_vec();
        wav.extend(36_u32.wrapping_add(8000).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(8000_u32.to_le_bytes());
        wav.extend(16000_u32.to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend(8000_u32.to_le_bytes());
        wav.extend(samples);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("ä 💣.wav");
        std::fs::write(&path, wav)?;

        let script = crate::script::play(&path).ok_or("unusable path")?;
        assert_eq!(sound_length(&script), Some(Duration::from_millis(500)));
        assert_eq!(sound_length(crate::script::STOP), None);
        assert_eq!(
            sound_length("Recorder.load=\"/missing\";Recorder.play=1"),
            None
        );
        Ok(())
    }
}
