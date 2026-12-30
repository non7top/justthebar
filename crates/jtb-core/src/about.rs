/// Label shown in the bar context menu directly above Quit.
pub fn menu_label(version: &str) -> String {
    format!("About ({version})")
}

/// Copyright, license, and attribution text shown inside the About window.
pub fn summary() -> &'static str {
    "Copyright 2026 Vladimir Berezhnoy\r\n\
     Apache-2.0 License\r\n\
     https://github.com/non7top/justthebar\r\n\r\n\
     Includes system logic ported from ManagedShell (Apache-2.0) and button strip loading from Open-Shell (MIT)."
}

/// Optional runtime paths block (executable and active config file).
pub fn paths(exe_path: Option<&str>, config_path: Option<&str>) -> String {
    let mut lines = Vec::new();
    if let Some(exe) = exe_path {
        lines.push(format!("Executable: {exe}"));
    }
    if let Some(cfg) = config_path {
        lines.push(format!("Config: {cfg}"));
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
    fn summary_mentions_license_and_credits() {
        let text = summary();
        assert!(text.contains("Apache-2.0"));
        assert!(text.contains("ManagedShell"));
        assert!(text.contains("Open-Shell"));
    }

    #[test]
    fn paths_formats_present_entries() {
        assert_eq!(paths(None, None), "");
        assert_eq!(
            paths(Some(r"D:\jtb\prybar.exe"), Some(r"D:\jtb\prybar.json")),
            "Executable: D:\\jtb\\prybar.exe\r\nConfig: D:\\jtb\\prybar.json"
        );
    }
}
