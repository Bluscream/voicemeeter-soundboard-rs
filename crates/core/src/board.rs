//! The button model shared by both apps.

use serde::{Deserialize, Serialize};

/// The eight `MacroButtons` colors, in the order of the ids its map files use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ButtonColor {
    #[default]
    Sky,
    Brown,
    Olive,
    Green,
    Teal,
    Navy,
    Purple,
    Magenta,
}

impl ButtonColor {
    pub const ALL: [Self; 8] = [
        Self::Sky,
        Self::Brown,
        Self::Olive,
        Self::Green,
        Self::Teal,
        Self::Navy,
        Self::Purple,
        Self::Magenta,
    ];

    /// The color with this `MacroButtons` id.
    #[must_use]
    pub fn from_id(id: usize) -> Option<Self> {
        Self::ALL.get(id).copied()
    }

    /// A color derived from `text`, so a sound keeps its color when the folder changes.
    #[must_use]
    pub fn for_text(text: &str) -> Self {
        // FNV-1a: std's hasher gives no stability guarantee between Rust versions.
        let hash = text.bytes().fold(0x811c_9dc5_u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
        });
        Self::ALL[(hash >> 16) as usize % Self::ALL.len()]
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Sky => "Sky",
            Self::Brown => "Brown",
            Self::Olive => "Olive",
            Self::Green => "Green",
            Self::Teal => "Teal",
            Self::Navy => "Navy",
            Self::Purple => "Purple",
            Self::Magenta => "Magenta",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ButtonKind {
    /// Runs the "on" script when pressed and the "off" script when released.
    #[default]
    Push,
    /// Each press switches between on and off ("2 Positions" in `MacroButtons`).
    Toggle,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Button {
    /// The large first line, often an emoji.
    pub name: String,
    pub subname: String,
    pub color: ButtonColor,
    pub kind: ButtonKind,
    /// Script run when the button map loads.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub init: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub on: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub off: String,
    /// System-wide shortcut such as `Ctrl+Shift+F1`; empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hotkey: String,
}

impl Button {
    /// Both lines of text in one, for places without room for the button.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{} {}", self.subname, self.name).trim().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_colors_are_stable_and_varied() {
        assert_eq!(ButtonColor::for_text("Nice"), ButtonColor::for_text("Nice"));
        let used: std::collections::HashSet<_> = (0..200)
            .map(|i| ButtonColor::for_text(&format!("sound {i}")))
            .collect();
        assert_eq!(used.len(), ButtonColor::ALL.len());
    }
}
