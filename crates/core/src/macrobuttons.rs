//! Reading the XML button maps saved by Voicemeeter's `MacroButtons`.

use std::path::Path;

use roxmltree::{Document, Node};

use crate::board::{Button, ButtonColor, ButtonKind};

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum MapError {
    #[error("the button map could not be read")]
    Io(#[from] std::io::Error),
    #[error("the button map is not valid XML")]
    Xml(#[from] roxmltree::Error),
    #[error("this file is not a MacroButtons map")]
    NotAMap,
}

/// The buttons of a map, plus what could not be carried over.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Import {
    pub buttons: Vec<Button>,
    pub warnings: Vec<String>,
}

/// Reads a `MacroButtons` map file.
///
/// # Errors
/// Returns an error when the file cannot be read or is not a `MacroButtons` map.
pub fn load(path: &Path) -> Result<Import, MapError> {
    parse(&std::fs::read_to_string(path)?)
}

/// Parses the text of a `MacroButtons` map.
///
/// # Errors
/// Returns an error when the text is not XML or not a `MacroButtons` map.
pub fn parse(xml: &str) -> Result<Import, MapError> {
    let doc = Document::parse(xml.trim_start_matches('\u{feff}'))?;
    if !doc
        .root_element()
        .has_tag_name("VBAudioVoicemeeterMacroButtonMap")
    {
        return Err(MapError::NotAMap);
    }
    let mut import = Import::default();
    for node in doc.descendants().filter(|n| n.has_tag_name("MacroButton")) {
        let button = button(node, &mut import.warnings);
        import.buttons.push(button);
    }
    Ok(import)
}

fn button(node: Node, warnings: &mut Vec<String>) -> Button {
    let text = |tag: &str| {
        node.children()
            .find(|c| c.has_tag_name(tag))
            .and_then(|c| c.text())
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let number = |name: &str| -> usize {
        node.attribute(name)
            .and_then(|v| v.parse().ok())
            .unwrap_or_default()
    };
    let label = format!("Button {} ({})", number("index"), text("MB_Subname"));

    let kind = match number("type") {
        0 => ButtonKind::Push,
        1 => ButtonKind::Toggle,
        other => {
            warnings.push(format!(
                "{label}: button type {other} became a push button."
            ));
            ButtonKind::Push
        }
    };
    for (attribute, feature) in [("trigger", "audio trigger"), ("xinput", "gamepad button")] {
        if number(attribute) != 0 {
            warnings.push(format!("{label}: the {feature} is not supported."));
        }
    }
    let hotkey = match number("key") {
        0 => String::new(),
        key => key_name(key).map_or_else(
            || {
                warnings.push(format!(
                    "{label}: shortcut key code {key} is not supported."
                ));
                String::new()
            },
            |name| {
                let mut keys: Vec<&str> = [("ctrl", "Ctrl"), ("shift", "Shift"), ("alt", "Alt")]
                    .into_iter()
                    .filter(|(attribute, _)| number(attribute) != 0)
                    .map(|(_, name)| name)
                    .collect();
                keys.push(&name);
                keys.join("+")
            },
        ),
    };
    Button {
        name: text("MB_Name"),
        subname: text("MB_Subname"),
        color: ButtonColor::from_id(number("color")).unwrap_or_default(),
        kind,
        init: text("MB_InitRequest"),
        on: text("MB_OnRequest"),
        off: text("MB_OffRequest"),
        hotkey,
    }
}

/// The name of a Windows virtual key code, limited to keys that make sense as shortcuts.
fn key_name(code: usize) -> Option<String> {
    match code {
        0x30..=0x39 => Some((code - 0x30).to_string()),
        0x41..=0x5A => u8::try_from(code).ok().map(|c| char::from(c).to_string()),
        0x60..=0x69 => Some(format!("Num{}", code - 0x60)),
        0x70..=0x87 => Some(format!("F{}", code - 0x6F)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<VBAudioVoicemeeterMacroButtonMap>
<MacroButtonConfiguration x0='843' y0='111' dx='1850' dy='1250' >
  <MacroButton index='1' type='0' color='1' key='0' ctrl='0' shift='0' alt='0' trigger='0' xinput='0' >
    <MB_Name>Stop</MB_Name><MB_Subname>Unload</MB_Subname>
    <MB_OnRequest>Recorder.stop=1;Command.Eject=1;</MB_OnRequest><MB_OffRequest></MB_OffRequest>
  </MacroButton>
  <MacroButton index='2' type='1' color='4' key='112' ctrl='1' shift='1' alt='0' trigger='1' xinput='0' >
    <MB_Name>💣</MB_Name><MB_Subname>Mortar &amp; Dirt</MB_Subname>
    <MB_OnRequest>Recorder.load="D:\Quarkbällchen\💣.mp3";Recorder.play=1;</MB_OnRequest>
  </MacroButton>
</MacroButtonConfiguration>
</VBAudioVoicemeeterMacroButtonMap>"#;

    #[test]
    fn imports_buttons() -> Result<(), MapError> {
        let import = parse(MAP)?;
        assert_eq!(import.buttons.len(), 2);
        assert_eq!(import.buttons[0].color, ButtonColor::Brown);
        let second = &import.buttons[1];
        assert_eq!(second.name, "💣");
        assert_eq!(second.subname, "Mortar & Dirt");
        assert_eq!(second.kind, ButtonKind::Toggle);
        assert_eq!(second.hotkey, "Ctrl+Shift+F1");
        assert!(second.on.contains(r"D:\Quarkbällchen\💣.mp3"));
        Ok(())
    }

    #[test]
    fn unsupported_features_are_reported() -> Result<(), MapError> {
        let import = parse(MAP)?;
        assert_eq!(import.warnings.len(), 1);
        assert!(import.warnings[0].contains("audio trigger"));
        Ok(())
    }

    #[test]
    fn rejects_other_xml() {
        assert!(matches!(parse("<a/>"), Err(MapError::NotAMap)));
        assert!(matches!(parse("nope"), Err(MapError::Xml(_))));
    }
}
