//! Playing a single file from the command line, without a window.

use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail, ensure};
use macro_deck_core::{BackendKind, Engine, Event, OutputSettings, ScriptId, Status, script};

/// Sound that is still in the buffers of the audio device when a file has been read.
const TAIL: Duration = Duration::from_millis(250);
/// Windows can discard packets that were just sent when the program ends.
const NETWORK_DELAY: Duration = Duration::from_millis(150);

enum Message {
    Engine(Event),
    /// Ctrl+C, or the system asks the program to end.
    Quit,
}

/// What came of a script.
enum Outcome {
    /// It ran; the length of its sound, if it is known.
    Done(Option<Duration>),
    /// The program is asked to end.
    Quit,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Mode {
    /// Repeat until the program is ended.
    pub(crate) looped: bool,
    /// End the program at once and let Voicemeeter play on.
    pub(crate) detach: bool,
}

struct Session {
    engine: Engine,
    messages: Receiver<Message>,
    sender: Sender<Message>,
    kind: BackendKind,
}

/// Plays `file` to its end, or until Ctrl+C.
pub(crate) fn file(output: OutputSettings, file: &Path, mode: Mode) -> anyhow::Result<()> {
    let mut session = Session::start(output);
    let sender = session.sender.clone();
    ctrlc::set_handler(move || {
        // Fails only when the program is ending anyway.
        let _ = sender.send(Message::Quit);
    })
    .context("Ctrl+C cannot be handled")?;
    session.play(file, mode)
}

/// Stops what Voicemeeter's recorder plays, and its loop.
pub(crate) fn stop(output: OutputSettings) -> anyhow::Result<()> {
    let mut session = Session::start(output);
    session.needs_voicemeeter("--stop")?;
    session.stop()
}

impl Session {
    fn start(output: OutputSettings) -> Self {
        let (sender, messages) = mpsc::channel();
        let kind = output.kind;
        let engine = Engine::start(output, {
            let sender = sender.clone();
            move |event| {
                let _ = sender.send(Message::Engine(event));
            }
        });
        Self {
            engine,
            messages,
            sender,
            kind,
        }
    }

    fn needs_voicemeeter(&self, option: &str) -> anyhow::Result<()> {
        ensure!(
            matches!(self.kind, BackendKind::Voicemeeter | BackendKind::Vban),
            "{option} only works with Voicemeeter, because other sounds end with this program"
        );
        Ok(())
    }

    fn play(&mut self, file: &Path, mode: Mode) -> anyhow::Result<()> {
        if mode.detach {
            self.needs_voicemeeter("--detach")?;
        }
        ensure!(file.is_file(), "{} does not exist", file.display());
        // Voicemeeter does not know the current folder of this program.
        let path = std::path::absolute(file).context("the path cannot be resolved")?;
        let play = script::play(&path)
            .with_context(|| format!("{} has an unusable name", path.display()))?;
        // Always set: Voicemeeter remembers it from the last sound.
        let looping = if mode.looped {
            script::LOOP_ON
        } else {
            script::LOOP_OFF
        };
        let id = self.run(&format!("{looping}{play}"))?;
        let Outcome::Done(length) = self.wait_for(id)? else {
            return self.stop();
        };
        if mode.detach {
            self.flush();
            return Ok(());
        }
        let end = match length {
            _ if mode.looped => None,
            Some(length) => Some(Instant::now() + length + TAIL),
            None => {
                // Only Voicemeeter gets here, with a format that this program cannot read.
                log::warn!("the length is unknown; Voicemeeter plays on by itself");
                self.flush();
                return Ok(());
            }
        };
        if self.quit_before(end) {
            self.stop()?;
        }
        Ok(())
    }

    fn stop(&mut self) -> anyhow::Result<()> {
        let id = self.run(&format!("{}{}", script::STOP, script::LOOP_OFF))?;
        // A second Ctrl+C must not keep the sound from being stopped.
        while matches!(self.wait_for(id)?, Outcome::Quit) {}
        self.flush();
        Ok(())
    }

    fn run(&mut self, script: &str) -> anyhow::Result<ScriptId> {
        self.engine.run(script).context("there is nothing to play")
    }

    /// Waits until a script has run.
    fn wait_for(&self, id: ScriptId) -> anyhow::Result<Outcome> {
        loop {
            match self.messages.recv().context("the player has stopped")? {
                Message::Quit => return Ok(Outcome::Quit),
                Message::Engine(event) if event.id == Some(id) => match event.status {
                    Status::Ready(_) => return Ok(Outcome::Done(event.length)),
                    Status::Failed(e) => bail!("{e}"),
                },
                Message::Engine(_) => {}
            }
        }
    }

    /// Waits until `end`, or forever for `None`. `true` when the program is asked to end first.
    fn quit_before(&self, end: Option<Instant>) -> bool {
        loop {
            let message = match end {
                Some(end) => self
                    .messages
                    .recv_timeout(end.saturating_duration_since(Instant::now())),
                None => self
                    .messages
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected),
            };
            match message {
                Ok(Message::Quit) => return true,
                Ok(Message::Engine(_)) => {}
                Err(_) => return false,
            }
        }
    }

    fn flush(&self) {
        if self.kind == BackendKind::Vban {
            std::thread::sleep(NETWORK_DELAY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macro_deck_core::VbanSettings;
    use std::net::UdpSocket;

    type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    /// A plain socket instead of Voicemeeter, and 0.3 seconds of silence to "play".
    fn setup() -> Result<(UdpSocket, OutputSettings, tempfile::TempDir)> {
        let receiver = UdpSocket::bind("127.0.0.1:0")?;
        receiver.set_read_timeout(Some(Duration::from_secs(5)))?;
        let output = OutputSettings {
            kind: BackendKind::Vban,
            vban: VbanSettings {
                port: receiver.local_addr()?.port(),
                ..VbanSettings::default()
            },
            ..OutputSettings::default()
        };
        let mut wav = b"RIFF".to_vec();
        wav.extend(4836_u32.to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(8000_u32.to_le_bytes());
        wav.extend(16000_u32.to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend(4800_u32.to_le_bytes());
        wav.extend([0; 4800]);
        let dir = tempfile::tempdir()?;
        std::fs::write(dir.path().join("a.wav"), wav)?;
        Ok((receiver, output, dir))
    }

    fn received(socket: &UdpSocket) -> Result<String> {
        let mut buffer = [0; 1500];
        let n = socket.recv(&mut buffer)?;
        Ok(String::from_utf8_lossy(&buffer[28..n]).into_owned())
    }

    #[test]
    fn plays_to_the_end() -> Result {
        let (socket, output, dir) = setup()?;
        let start = Instant::now();
        Session::start(output).play(&dir.path().join("a.wav"), Mode::default())?;
        let took = start.elapsed();
        assert!(took >= Duration::from_millis(300), "{took:?}");
        assert!(took < Duration::from_secs(3), "{took:?}");
        let script = received(&socket)?;
        assert!(script.starts_with("Recorder.mode.Loop=0;Recorder.load="));
        assert!(script.ends_with("Recorder.play=1"));
        Ok(())
    }

    #[test]
    fn a_loop_ends_with_the_program() -> Result {
        let (socket, output, dir) = setup()?;
        let mut session = Session::start(output);
        let sender = session.sender.clone();
        let quit = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            sender.send(Message::Quit).is_ok()
        });
        let start = Instant::now();
        let mode = Mode {
            looped: true,
            detach: false,
        };
        session.play(&dir.path().join("a.wav"), mode)?;
        assert!(start.elapsed() >= Duration::from_millis(800), "ended early");
        assert_eq!(quit.join().ok(), Some(true));
        assert!(received(&socket)?.starts_with("Recorder.mode.Loop=1;"));
        assert_eq!(
            received(&socket)?,
            "Recorder.stop=1;Command.Eject=1;Recorder.mode.Loop=0"
        );
        Ok(())
    }

    #[test]
    fn detaching_leaves_voicemeeter_playing() -> Result {
        let (socket, output, dir) = setup()?;
        let mode = Mode {
            looped: true,
            detach: true,
        };
        Session::start(output).play(&dir.path().join("a.wav"), mode)?;
        assert!(received(&socket)?.starts_with("Recorder.mode.Loop=1;"));
        socket.set_read_timeout(Some(Duration::from_millis(200)))?;
        assert!(received(&socket).is_err(), "nothing may stop it");
        Ok(())
    }

    #[test]
    fn a_missing_file_is_an_error() -> Result {
        let (_socket, output, dir) = setup()?;
        let result = Session::start(output).play(&dir.path().join("b.wav"), Mode::default());
        assert!(result.is_err_and(|e| e.to_string().contains("does not exist")));
        Ok(())
    }
}
