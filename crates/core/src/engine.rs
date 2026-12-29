//! Runs button scripts on a worker thread, so slow devices never stall the window.

use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;

use crate::backend::{Backends, OutputSettings};

/// What the engine last reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// The output works; the text names it.
    Ready(String),
    Failed(String),
}

enum Command {
    Configure(OutputSettings),
    Run(String),
}

/// Handle to the worker thread. Dropping it stops playback and signs out of Voicemeeter.
#[derive(Debug)]
pub struct Engine {
    commands: Option<Sender<Command>>,
    worker: Option<JoinHandle<()>>,
}

impl Engine {
    /// Starts the worker. `on_status` is called on the worker thread after every command.
    pub fn start(settings: OutputSettings, on_status: impl Fn(Status) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let mut backends = Backends::new(settings);
            on_status(status(backends.connect()));
            for command in rx {
                let result = match command {
                    Command::Configure(settings) => {
                        backends.configure(settings);
                        backends.connect()
                    }
                    Command::Run(script) => backends.run(&script),
                };
                on_status(status(result));
            }
        });
        Self {
            commands: Some(tx),
            worker: Some(worker),
        }
    }

    pub fn configure(&self, settings: OutputSettings) {
        self.send(Command::Configure(settings));
    }

    /// Queues a script; does nothing for an empty one.
    pub fn run(&self, script: &str) {
        if !script.trim().is_empty() {
            self.send(Command::Run(script.to_owned()));
        }
    }

    fn send(&self, command: Command) {
        if let Some(tx) = &self.commands
            && tx.send(command).is_err()
        {
            log::error!("the playback thread has stopped");
        }
    }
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
    use std::time::Duration;

    #[test]
    fn scripts_reach_the_backend_in_order() -> Result<(), Box<dyn std::error::Error>> {
        let receiver = UdpSocket::bind("127.0.0.1:0")?;
        receiver.set_read_timeout(Some(Duration::from_secs(5)))?;
        let (tx, rx) = mpsc::channel();
        let engine = Engine::start(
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
        let statuses: Vec<Status> = rx.iter().collect();
        assert_eq!(statuses.len(), 3, "connect plus two scripts");
        assert!(
            statuses.iter().all(|s| matches!(s, Status::Ready(_))),
            "{statuses:?}"
        );
        Ok(())
    }
}
