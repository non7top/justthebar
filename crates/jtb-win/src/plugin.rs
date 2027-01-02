//! Loads widget plugin DLLs and calls them through the ABI of `jtb_core::plugin`.
use std::ffi::{c_char, c_void, CStr};
use std::path::Path;

use jtb_core::effect::{self, Frame};
use jtb_core::plugin::{self, Api, Entry, State};
use windows::core::{HSTRING, PCSTR};
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH,
};

/// A loaded plugin. The DLL is never unloaded, as it may have threads of its own.
#[derive(Clone, Copy)]
pub struct Library {
    api: &'static Api,
}

fn string(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

fn api(module: HMODULE) -> Result<&'static Api, String> {
    let name = format!("{}\0", plugin::ENTRY);
    let entry = unsafe { GetProcAddress(module, PCSTR(name.as_ptr())) }
        .ok_or_else(|| format!("no export {}", plugin::ENTRY))?;
    let entry: Entry = unsafe { std::mem::transmute(entry) };
    let api = unsafe { entry(plugin::ABI_VERSION).as_ref() }
        .ok_or_else(|| format!("does not serve ABI {}", plugin::ABI_VERSION))?;
    if api.abi_version != plugin::ABI_VERSION || (api.size as usize) < size_of::<Api>() {
        return Err(format!(
            "made for ABI {} with {} bytes, not ABI {} with {}",
            api.abi_version,
            api.size,
            plugin::ABI_VERSION,
            size_of::<Api>()
        ));
    }
    if api.state.is_none() {
        return Err("has no state function".to_string());
    }
    Ok(api)
}

impl Library {
    pub fn load(path: &Path) -> Result<Library, String> {
        let wide = HSTRING::from(path.as_os_str());
        let module = unsafe { LoadLibraryExW(&wide, None, LOAD_WITH_ALTERED_SEARCH_PATH) }
            .map_err(|e| e.to_string())?;
        match api(module) {
            Ok(api) => Ok(Library { api }),
            Err(e) => {
                let _ = unsafe { FreeLibrary(module) };
                Err(e)
            }
        }
    }

    pub fn title(&self) -> String {
        string(self.api.title)
    }

    pub fn description(&self) -> String {
        string(self.api.description)
    }

    pub fn instance(&self) -> Instance {
        let data = self
            .api
            .create
            .map_or(std::ptr::null_mut(), |create| unsafe { create() });
        Instance {
            api: self.api,
            data,
        }
    }
}

/// A loaded effect plugin, never unloaded.
#[derive(Clone, Copy)]
pub struct Effect {
    api: &'static effect::Api,
}

impl Effect {
    pub fn load(path: &Path) -> Result<Effect, String> {
        let wide = HSTRING::from(path.as_os_str());
        let module = unsafe { LoadLibraryExW(&wide, None, LOAD_WITH_ALTERED_SEARCH_PATH) }
            .map_err(|e| e.to_string())?;
        match effect_api(module) {
            Ok(api) => Ok(Effect { api }),
            Err(e) => {
                let _ = unsafe { FreeLibrary(module) };
                Err(e)
            }
        }
    }

    pub fn name(&self) -> String {
        string(self.api.name)
    }

    /// How the `index`th of `count` buttons looks; none leaves it alone.
    pub fn frame(&self, elapsed: f32, index: usize, count: usize) -> Option<Frame> {
        let mut frame = Frame::default();
        let draw = self.api.frame?;
        let shown = unsafe { draw(elapsed, index as u32, count as u32, &mut frame) };
        (shown != 0).then(|| frame.bounded())
    }
}

fn effect_api(module: HMODULE) -> Result<&'static effect::Api, String> {
    let name = format!("{}\0", effect::ENTRY);
    let entry = unsafe { GetProcAddress(module, PCSTR(name.as_ptr())) }
        .ok_or_else(|| format!("no export {}", effect::ENTRY))?;
    let entry: effect::Entry = unsafe { std::mem::transmute(entry) };
    let api = unsafe { entry(plugin::ABI_VERSION).as_ref() }
        .ok_or_else(|| format!("does not serve ABI {}", plugin::ABI_VERSION))?;
    let size = size_of::<effect::Api>();
    if api.abi_version != plugin::ABI_VERSION || (api.size as usize) < size {
        return Err(format!("made for ABI {}", api.abi_version));
    }
    if api.frame.is_none() {
        return Err("has no frame function".to_string());
    }
    Ok(api)
}

/// What the mouse did to a widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Left,
    Middle,
    Right,
    /// Notches, away from the user being positive.
    Wheel(f32),
    /// Whether the pointer is now on the widget.
    Hover(bool),
}

/// One placed widget of a plugin.
pub struct Instance {
    api: &'static Api,
    data: *mut c_void,
}

impl Instance {
    /// What the plugin shows now; none hides the widget.
    pub fn state(&self) -> Option<State> {
        let mut state = State::default();
        let show = self.api.state?;
        (unsafe { show(self.data, &mut state) } != 0).then_some(state)
    }

    /// Whether the plugin has a function for `input`.
    pub fn takes(&self, input: Input) -> bool {
        match input {
            Input::Left => self.api.click.is_some(),
            Input::Middle => self.api.middle_click.is_some(),
            Input::Right => self.api.right_click.is_some(),
            Input::Wheel(_) => self.api.wheel.is_some(),
            Input::Hover(_) => self.api.hover.is_some(),
        }
    }

    pub fn send(&self, input: Input) {
        let click = match input {
            Input::Left => self.api.click,
            Input::Middle => self.api.middle_click,
            Input::Right => self.api.right_click,
            Input::Wheel(notches) => {
                if let Some(wheel) = self.api.wheel {
                    unsafe { wheel(self.data, notches) }
                }
                return;
            }
            Input::Hover(over) => {
                if let Some(hover) = self.api.hover {
                    unsafe { hover(self.data, i32::from(over)) }
                }
                return;
            }
        };
        if let Some(click) = click {
            unsafe { click(self.data) }
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        if let Some(destroy) = self.api.destroy {
            unsafe { destroy(self.data) }
        }
    }
}
