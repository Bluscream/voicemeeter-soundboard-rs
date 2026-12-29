//! Clippy has no lint for file length, so this covers every crate and app in the workspace.

use std::path::{Path, PathBuf};

const LIMIT: usize = 1000;

fn sources(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            sources(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

#[test]
fn no_source_file_exceeds_the_limit() -> std::io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in ["crates", "apps"] {
        sources(&root.join(dir), &mut files)?;
    }
    assert!(files.len() > 10, "the source files were not found");
    for file in files {
        let lines = std::fs::read_to_string(&file)?.lines().count();
        assert!(lines <= LIMIT, "{} has {lines} lines", file.display());
    }
    Ok(())
}
