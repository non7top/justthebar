//! The C ABI of widget plugins, as declared in `include/prybar_plugin.h`.
use std::ffi::{c_char, c_void};

use crate::widget::{self, WidgetState};

pub const ABI_VERSION: u32 = 1;
/// The export of a plugin DLL.
pub const ENTRY: &str = "prybar_plugin";
/// A widget name in `prybar.json` with this prefix names a plugin.
pub const PREFIX: &str = "plugin:";

/// `PrybarState` of the header.
#[repr(C)]
pub struct State {
    pub size: u32,
    pub tint: u32,
    pub symbol: [u8; 16],
    pub label: [u8; 32],
    pub detail: [u8; 64],
    pub tooltip: [u8; 512],
}

impl Default for State {
    fn default() -> Self {
        State {
            size: size_of::<State>() as u32,
            tint: 0,
            symbol: [0; 16],
            label: [0; 32],
            detail: [0; 64],
            tooltip: [0; 512],
        }
    }
}

/// `PrybarPlugin` of the header.
#[repr(C)]
pub struct Api {
    pub abi_version: u32,
    pub size: u32,
    pub title: *const c_char,
    pub description: *const c_char,
    pub create: Option<unsafe extern "C" fn() -> *mut c_void>,
    pub state: Option<unsafe extern "C" fn(*mut c_void, *mut State) -> i32>,
    pub click: Option<unsafe extern "C" fn(*mut c_void)>,
    pub middle_click: Option<unsafe extern "C" fn(*mut c_void)>,
    pub right_click: Option<unsafe extern "C" fn(*mut c_void)>,
    pub wheel: Option<unsafe extern "C" fn(*mut c_void, f32)>,
    pub hover: Option<unsafe extern "C" fn(*mut c_void, i32)>,
    pub destroy: Option<unsafe extern "C" fn(*mut c_void)>,
}

pub type Entry = unsafe extern "C" fn(u32) -> *const Api;

/// The DLL's name without `.dll`, when `name` is a plugin widget. Only letters, digits, `-` and
/// `_` are taken, so that a name cannot reach outside the plugins folder.
pub fn stem(name: &str) -> Option<&str> {
    let stem = name.strip_prefix(PREFIX)?;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    (!stem.is_empty() && stem.chars().all(plain)).then_some(stem)
}

fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// What the bar shows for a filled `state`.
pub fn widget_state(state: &State) -> WidgetState {
    let tint = (state.tint != 0).then(|| {
        let [_, r, g, b] = state.tint.to_be_bytes();
        [r, g, b]
    });
    WidgetState {
        symbol: text(&state.symbol),
        label: text(&state.label),
        detail: text(&state.detail),
        tooltip: text(&state.tooltip),
        tint,
        ..widget::start_state()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_matches_the_header() {
        assert_eq!(size_of::<State>(), 632);
        assert_eq!(State::default().size, 632);
    }

    #[test]
    fn only_a_plain_file_name_is_a_plugin() {
        assert_eq!(stem("plugin:up-time_2"), Some("up-time_2"));
        for name in [
            "clock",
            "plugin:",
            "plugin:..",
            r"plugin:..\x",
            "plugin:a/b",
            "plugin:c:x",
            "plugin:a.dll",
        ] {
            assert_eq!(stem(name), None, "{name}");
        }
    }

    #[test]
    fn a_filled_state_is_read_up_to_the_nul_or_the_end() {
        let mut state = State {
            tint: 0x01FF_8000,
            label: [b'x'; 32],
            ..Default::default()
        };
        state.tooltip[..4].copy_from_slice(b"hi\0z");
        let shown = widget_state(&state);
        assert_eq!(shown.label, "x".repeat(32));
        assert_eq!(shown.tooltip, "hi");
        assert_eq!(shown.tint, Some([0xFF, 0x80, 0]));
        assert_eq!(widget_state(&State::default()).tint, None);
    }
}
