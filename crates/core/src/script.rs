//! Voicemeeter remote scripts: building, splitting, and the recorder commands that the
//! local backend understands.

use std::path::{Path, PathBuf};

/// Stops the recorder and unloads its file, as the usual `MacroButtons` "Stop" button does.
pub const STOP: &str = "Recorder.stop=1;Command.Eject=1;";

/// The script `MacroButtons` uses to play a file. `None` when the path cannot be written in a
/// script (it is not Unicode, or contains a quote or line break).
#[must_use]
pub fn play(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    if text.contains(['"', '\n', '\r', '\0']) {
        return None;
    }
    Some(format!("Recorder.load=\"{text}\";Recorder.play=1;"))
}

/// Splits a script at `;`, `,` and line breaks, except inside quotes and parentheses.
#[must_use]
pub fn statements(script: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut quoted, mut depth) = (0, false, 0_u32);
    for (i, c) in script.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth = depth.saturating_sub(1),
            ';' | ',' | '\n' | '\r' if !quoted && depth == 0 => {
                out.push(&script[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&script[start..]);
    out.retain(|s| !s.trim().is_empty());
    out.iter().map(|s| s.trim()).collect()
}

/// A statement that makes sense without Voicemeeter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecorderCommand {
    Load(PathBuf),
    Play,
    Stop,
}

impl RecorderCommand {
    /// Parses one statement; `None` when it is not a recorder command.
    #[must_use]
    pub fn parse(statement: &str) -> Option<Self> {
        let (key, value) = statement.split_once('=')?;
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "recorder.load" => Some(Self::Load(value.trim_matches('"').into())),
            "recorder.play" if is_on(value) => Some(Self::Play),
            "recorder.play" => Some(Self::Stop),
            "recorder.stop" | "command.eject" if is_on(value) => Some(Self::Stop),
            _ => None,
        }
    }
}

fn is_on(value: &str) -> bool {
    value.parse::<f32>().is_ok_and(|v| v != 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_script_matches_macrobuttons() {
        assert_eq!(
            play(Path::new(r"D:\Audio\Mortar Dirt 4 - 💣.mp3")).as_deref(),
            Some(r#"Recorder.load="D:\Audio\Mortar Dirt 4 - 💣.mp3";Recorder.play=1;"#)
        );
    }

    #[test]
    fn a_file_name_cannot_inject_commands() {
        assert_eq!(play(Path::new("a\";Command.Shutdown=1;\".mp3")), None);
    }

    #[test]
    fn separators_inside_quotes_do_not_split() {
        assert_eq!(
            statements("Recorder.load=\"C:\\a, b; c.mp3\"; Recorder.play=1;\n"),
            ["Recorder.load=\"C:\\a, b; c.mp3\"", "Recorder.play=1"]
        );
        assert_eq!(statements("Foo(1, 2);x=1"), ["Foo(1, 2)", "x=1"]);
    }

    #[test]
    fn recorder_commands() {
        assert_eq!(
            RecorderCommand::parse("recorder.Load = \"/a b.mp3\""),
            Some(RecorderCommand::Load("/a b.mp3".into()))
        );
        assert_eq!(
            RecorderCommand::parse("Recorder.play=1"),
            Some(RecorderCommand::Play)
        );
        let stop: Vec<_> = statements(STOP)
            .into_iter()
            .map(RecorderCommand::parse)
            .collect();
        assert_eq!(stop, vec![Some(RecorderCommand::Stop); 2]);
        assert_eq!(RecorderCommand::parse("Strip[0].mute=1"), None);
    }
}
