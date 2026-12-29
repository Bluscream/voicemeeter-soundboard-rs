//! Voicemeeter on another PC, through VBAN-TEXT packets. Voicemeeter must have an incoming
//! VBAN text stream with the same name enabled.

use std::net::UdpSocket;

use serde::{Deserialize, Serialize};

use super::BackendError;
use crate::script;

const HEADER: usize = 28;
/// Largest VBAN payload; a statement must not be split across packets.
const MAX_PAYLOAD: usize = 1436;
/// Sub-protocol TEXT (0x40) with bit rate index 0x12 (256000 bps).
const TEXT_256K: u8 = 0x40 | 0x12;
const FORMAT_UTF8: u8 = 0x10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VbanSettings {
    pub host: String,
    pub port: u16,
    pub stream: String,
    /// Folder on this system, replaced with `remote_folder` in the paths that are sent.
    pub local_folder: String,
    /// The same folder as the Voicemeeter PC sees it.
    pub remote_folder: String,
}

impl Default for VbanSettings {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 6980,
            stream: "Command1".into(),
            local_folder: String::new(),
            remote_folder: String::new(),
        }
    }
}

pub(super) struct Vban {
    settings: VbanSettings,
    socket: UdpSocket,
    frame: u32,
}

impl Vban {
    pub(super) fn connect(settings: VbanSettings) -> Result<Self, BackendError> {
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.connect((settings.host.as_str(), settings.port))?;
        Ok(Self {
            settings,
            socket,
            frame: 0,
        })
    }

    pub(super) fn run(&mut self, script: &str) -> Result<String, BackendError> {
        for payload in payloads(script, &self.settings)? {
            self.socket
                .send(&packet(&self.settings.stream, self.frame, &payload))?;
            self.frame = self.frame.wrapping_add(1);
        }
        // UDP gives no answer, so this cannot promise that Voicemeeter is listening.
        Ok(format!(
            "Sending to {}:{}",
            self.settings.host, self.settings.port
        ))
    }
}

/// Packs as many whole statements as fit into each packet.
fn payloads(script: &str, settings: &VbanSettings) -> Result<Vec<String>, BackendError> {
    let mut out: Vec<String> = Vec::new();
    for statement in script::statements(script) {
        let statement = translate(statement, settings);
        if statement.len() > MAX_PAYLOAD {
            return Err(BackendError::ScriptTooLong);
        }
        match out.last_mut() {
            Some(last) if last.len() + 1 + statement.len() <= MAX_PAYLOAD => {
                last.push(';');
                last.push_str(&statement);
            }
            _ => out.push(statement),
        }
    }
    Ok(out)
}

/// Rewrites `"/mnt/sounds/a/b.mp3"` to `"D:\Sounds\a\b.mp3"`.
fn translate(statement: &str, settings: &VbanSettings) -> String {
    let local = settings.local_folder.trim_end_matches(['/', '\\']);
    let remote = settings.remote_folder.trim_end_matches(['/', '\\']);
    if local.is_empty() || remote.is_empty() {
        return statement.to_owned();
    }
    match statement.split_once(&format!("\"{local}")) {
        Some((before, rest)) if rest.starts_with(['/', '\\']) => {
            format!("{before}\"{remote}{}", rest.replace('/', "\\"))
        }
        _ => statement.to_owned(),
    }
}

fn packet(stream: &str, frame: u32, payload: &str) -> Vec<u8> {
    let mut name = [0_u8; 16];
    for (slot, byte) in name.iter_mut().zip(stream.bytes()) {
        *slot = byte;
    }
    let mut out = Vec::with_capacity(HEADER + payload.len());
    out.extend_from_slice(b"VBAN");
    out.extend_from_slice(&[TEXT_256K, 0, 0, FORMAT_UTF8]);
    out.extend_from_slice(&name);
    out.extend_from_slice(&frame.to_le_bytes());
    out.extend_from_slice(payload.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_layout() {
        let p = packet("Command1", 0x0102, "a=1");
        assert_eq!(&p[..8], b"VBAN\x52\x00\x00\x10");
        assert_eq!(&p[8..24], b"Command1\0\0\0\0\0\0\0\0");
        assert_eq!(&p[24..28], [2, 1, 0, 0]);
        assert_eq!(&p[HEADER..], b"a=1");
    }

    #[test]
    fn paths_are_translated_for_the_other_pc() {
        let settings = VbanSettings {
            local_folder: "/mnt/Sounds/".into(),
            remote_folder: "D:\\Audio\\Sounds".into(),
            ..VbanSettings::default()
        };
        assert_eq!(
            translate("Recorder.load=\"/mnt/Sounds/a b/💣.mp3\"", &settings),
            "Recorder.load=\"D:\\Audio\\Sounds\\a b\\💣.mp3\""
        );
        let other = "Recorder.load=\"/mnt/Sounds2/x.mp3\"";
        assert_eq!(translate(other, &settings), other);
    }

    #[test]
    fn statements_are_never_split() -> Result<(), BackendError> {
        let settings = VbanSettings::default();
        let script = format!("a={};b={};c=1", "x".repeat(1000), "y".repeat(1000));
        let parts = payloads(&script, &settings)?;
        assert_eq!(parts.len(), 2);
        assert!(parts[1].ends_with(";c=1"));
        assert!(matches!(
            payloads(&"z".repeat(1437), &settings),
            Err(BackendError::ScriptTooLong)
        ));
        Ok(())
    }
}
