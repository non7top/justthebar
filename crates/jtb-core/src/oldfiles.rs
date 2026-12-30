//! Settings and state written under the names the files had before the program was PryBar.

use std::path::Path;

const RENAMED: [(&str, &str); 3] = [
    ("jtb.json", "prybar.json"),
    ("jtb.state.json", "prybar.state.json"),
    ("jtb.windows.json", "prybar.windows.json"),
];

/// Gives the old files beside `exe` their new names, never over a file that is already there.
/// Returns what could not be renamed.
pub fn rename(exe: &Path) -> Vec<String> {
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    RENAMED
        .iter()
        .filter_map(|(old, new)| {
            let (from, to) = (dir.join(old), dir.join(new));
            if !from.exists() || to.exists() {
                return None;
            }
            std::fs::rename(from, to)
                .err()
                .map(|e| format!("cannot rename {old} to {new}: {e}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_files_get_new_names_without_overwriting() {
        let dir = std::env::temp_dir().join(format!("jtb-test-oldfiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        std::fs::write(dir.join("jtb.json"), "mine").unwrap();
        std::fs::write(dir.join("jtb.state.json"), "old").unwrap();
        std::fs::write(dir.join("prybar.state.json"), "new").unwrap();

        assert!(rename(&dir.join("prybar.exe")).is_empty());

        assert_eq!(read("prybar.json").as_deref(), Some("mine"));
        assert_eq!(read("jtb.json"), None);
        assert_eq!(read("prybar.state.json").as_deref(), Some("new"));
        assert_eq!(read("jtb.state.json").as_deref(), Some("old"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
