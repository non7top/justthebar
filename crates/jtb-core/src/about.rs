/// Label shown in the bar context menu directly above Quit.
pub fn menu_label(version: &str) -> String {
    format!("About ({version})")
}

/// Multi-line text shown inside the About window (CRLF line endings for Win32 controls).
pub fn body(version: &str, exe_path: Option<&str>, config_path: Option<&str>) -> String {
    let mut lines = vec![
        "JustTheBar".to_string(),
        format!("Version: {version}"),
        String::new(),
        "Copyright 2026 Vladimir Berezhnoy".to_string(),
        "License: Apache-2.0".to_string(),
        "https://github.com/non7top/justthebar".to_string(),
        String::new(),
        "Includes system logic ported from ManagedShell (Apache-2.0) and button strip loading from Open-Shell (MIT).".to_string(),
    ];
    if exe_path.is_some() || config_path.is_some() {
        lines.push(String::new());
        if let Some(exe) = exe_path {
            lines.push(format!("Executable: {exe}"));
        }
        if let Some(cfg) = config_path {
            lines.push(format!("Config: {cfg}"));
        }
    }
    lines.join("\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_label_wraps_version() {
        assert_eq!(menu_label("0.4.0+abc1234"), "About (0.4.0+abc1234)");
    }

    #[test]
    fn body_includes_version_and_optional_paths() {
        let minimal = body("0.4.0", None, None);
        assert!(minimal.contains("JustTheBar\r\nVersion: 0.4.0"));
        assert!(!minimal.contains("Executable:"));

        let full = body(
            "0.4.0",
            Some(r"D:\jtb\jtb-app.exe"),
            Some(r"D:\jtb\jtb.json"),
        );
        assert!(full.contains(r"Executable: D:\jtb\jtb-app.exe"));
        assert!(full.contains(r"Config: D:\jtb\jtb.json"));
    }
}
