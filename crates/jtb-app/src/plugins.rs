//! Widgets from the DLLs in the `plugins` folder beside the exe.
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use jtb_core::plugin;
use jtb_core::widget::WidgetState;
use jtb_win::plugin::{Input, Instance, Library};

use crate::widgets::{Action, Widget};

/// What `Widget` hands out for the life of the program.
#[derive(Clone, Copy)]
struct Loaded {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    library: Library,
}

thread_local! {
    static LOADED: RefCell<HashMap<String, Loaded>> = RefCell::new(HashMap::new());
}

fn folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("plugins"))
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// Loads the plugin of the widget `name` once; a failure is tried again the next time.
fn load(name: &str) -> Option<Loaded> {
    if let Some(known) = LOADED.with_borrow(|loaded| loaded.get(name).copied()) {
        return Some(known);
    }
    let path = folder()?.join(format!("{}.dll", plugin::stem(name)?));
    let library = Library::load(&path)
        .inspect_err(|e| crate::log(&format!("plugins: {}: {e}", path.display())))
        .ok()?;
    let loaded = Loaded {
        name: leak(name.to_string()),
        title: leak(library.title()),
        description: leak(library.description()),
        library,
    };
    LOADED.with_borrow_mut(|all| all.insert(name.to_string(), loaded));
    crate::log(&format!("plugins: loaded {}", path.display()));
    Some(loaded)
}

pub fn create(name: &str) -> Option<Box<dyn Widget>> {
    let loaded = load(name)?;
    Some(Box::new(PluginWidget {
        loaded,
        instance: None,
    }))
}

/// The widget names of the DLLs in the plugins folder that load, in name order.
pub fn installed() -> Vec<&'static str> {
    let Some(Ok(entries)) = folder().map(std::fs::read_dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            path.extension()?
                .eq_ignore_ascii_case("dll")
                .then_some(())?;
            Some(format!("{}{}", plugin::PREFIX, path.file_stem()?.to_str()?))
        })
        .collect();
    names.sort();
    names
        .iter()
        .filter_map(|name| Some(load(name)?.name))
        .collect()
}

struct PluginWidget {
    loaded: Loaded,
    /// Made on the first reading, so that asking for a title runs no instance.
    instance: Option<Rc<Instance>>,
}

impl Widget for PluginWidget {
    fn name(&self) -> &'static str {
        self.loaded.name
    }

    fn title(&self) -> &'static str {
        self.loaded.title
    }

    fn description(&self) -> &'static str {
        self.loaded.description
    }

    fn state(&mut self) -> Option<WidgetState> {
        let instance = self
            .instance
            .get_or_insert_with(|| Rc::new(self.loaded.library.instance()));
        instance.state().map(|state| plugin::widget_state(&state))
    }

    fn click(&mut self) -> Option<Action> {
        self.input(Input::Left)
    }

    fn input(&mut self, input: Input) -> Option<Action> {
        let instance = self.instance.as_ref().filter(|i| i.takes(input))?;
        Some(Action::Plugin(Rc::clone(instance), input))
    }
}
