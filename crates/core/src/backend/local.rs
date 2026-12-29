//! A stand-in for Voicemeeter's recorder that plays files itself: once into a virtual
//! microphone ("send") and once to your own speakers ("listen").

use std::path::{Path, PathBuf};

use rodio::cpal::traits::HostTrait;
use rodio::{Decoder, Device, DeviceSinkBuilder, DeviceTrait, MixerDeviceSink, Player};
use serde::{Deserialize, Serialize};

use super::BackendError;
use crate::script::{RecorderCommand, statements};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalSettings {
    /// Device other people hear, such as a virtual cable. Empty for none.
    pub send_device: String,
    pub send_volume: f32,
    /// Device you hear. Empty for the system default.
    pub listen_device: String,
    pub listen_volume: f32,
    /// Let sounds overlap. Off, a new sound replaces the last one, as in Voicemeeter.
    pub overlap: bool,
}

impl Default for LocalSettings {
    fn default() -> Self {
        Self {
            send_device: String::new(),
            send_volume: 1.0,
            listen_device: String::new(),
            listen_volume: 1.0,
            overlap: false,
        }
    }
}

/// Names of the audio outputs. Asking the system can take a moment, so do not call this for
/// every frame.
#[must_use]
pub fn output_devices() -> Vec<String> {
    match rodio::cpal::default_host().output_devices() {
        Ok(devices) => devices.filter_map(|d| device_name(&d)).collect(),
        Err(e) => {
            log::warn!("listing audio devices: {e}");
            Vec::new()
        }
    }
}

fn device_name(device: &Device) -> Option<String> {
    device.description().ok().map(|d| d.to_string())
}

struct Output {
    sink: MixerDeviceSink,
    volume: f32,
    playing: Vec<Player>,
}

impl Output {
    /// Opens the named device, or the system default for an empty name. A missing device is an
    /// error: falling back would play sounds somewhere the user did not choose.
    fn open(name: &str, volume: f32) -> Result<Self, BackendError> {
        let builder = if name.is_empty() {
            DeviceSinkBuilder::from_default_device()
        } else {
            let device = rodio::cpal::default_host()
                .output_devices()
                .map_err(|e| BackendError::Device(e.to_string()))?
                .find(|d| device_name(d).as_deref() == Some(name))
                .ok_or_else(|| BackendError::DeviceNotFound(name.to_owned()))?;
            DeviceSinkBuilder::from_device(device)
        };
        let mut sink = builder
            .and_then(DeviceSinkBuilder::open_stream)
            .map_err(|e| BackendError::Device(e.to_string()))?;
        sink.log_on_drop(false);
        Ok(Self {
            sink,
            volume,
            playing: Vec::new(),
        })
    }

    fn play(&mut self, path: &Path, overlap: bool) -> Result<(), BackendError> {
        let failed = |reason: String| BackendError::Playback {
            path: path.to_path_buf(),
            reason,
        };
        let file = std::fs::File::open(path).map_err(|e| failed(e.to_string()))?;
        let sound = Decoder::try_from(file).map_err(|e| failed(e.to_string()))?;
        if overlap {
            self.playing.retain(|p| !p.empty());
        } else {
            self.playing.clear();
        }
        let player = Player::connect_new(self.sink.mixer());
        player.set_volume(self.volume);
        player.append(sound);
        self.playing.push(player);
        Ok(())
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
        for player in &self.playing {
            player.set_volume(volume);
        }
    }
}

pub(super) struct Local {
    settings: LocalSettings,
    listen: Output,
    send: Option<Output>,
    loaded: Option<PathBuf>,
}

impl Local {
    pub(super) fn open(settings: LocalSettings) -> Result<Self, BackendError> {
        let send = if settings.send_device.is_empty() {
            None
        } else {
            Some(Output::open(&settings.send_device, settings.send_volume)?)
        };
        Ok(Self {
            listen: Output::open(&settings.listen_device, settings.listen_volume)?,
            send,
            loaded: None,
            settings,
        })
    }

    /// Applies volume changes without interrupting playback. `false` means the devices changed
    /// and must be reopened.
    pub(super) fn update(&mut self, settings: &LocalSettings) -> bool {
        if settings.send_device != self.settings.send_device
            || settings.listen_device != self.settings.listen_device
        {
            return false;
        }
        self.listen.set_volume(settings.listen_volume);
        if let Some(send) = &mut self.send {
            send.set_volume(settings.send_volume);
        }
        self.settings = settings.clone();
        true
    }

    pub(super) fn run(&mut self, script: &str) -> Result<String, BackendError> {
        for statement in statements(script) {
            match RecorderCommand::parse(statement) {
                Some(RecorderCommand::Load(path)) => self.loaded = Some(path),
                Some(RecorderCommand::Play) => {
                    if let Some(path) = &self.loaded {
                        for output in self.send.iter_mut().chain([&mut self.listen]) {
                            output.play(path, self.settings.overlap)?;
                        }
                    }
                }
                Some(RecorderCommand::Stop) => {
                    for output in self.send.iter_mut().chain([&mut self.listen]) {
                        output.playing.clear();
                    }
                }
                None => return Err(BackendError::NeedsVoicemeeter(statement.to_owned())),
            }
        }
        Ok(if self.send.is_some() {
            format!("Built-in player, sending to {}", self.settings.send_device)
        } else {
            "Built-in player, only you can hear it".into()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_device_is_an_error() {
        // Regression guard: falling back to the default device would play sounds to the user.
        assert!(matches!(
            Output::open("macro-deck test: no such device", 1.0),
            Err(BackendError::DeviceNotFound(_) | BackendError::Device(_))
        ));
    }
}
