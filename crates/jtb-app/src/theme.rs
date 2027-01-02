//! The theme file in use, read again when it changes.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::SystemTime;

use jtb_core::theme::Theme;

#[derive(Default)]
struct Loaded {
    name: String,
    modified: Option<SystemTime>,
    theme: Rc<Theme>,
}

thread_local! {
    static LOADED: RefCell<Loaded> = RefCell::default();
}

pub fn current() -> Rc<Theme> {
    LOADED.with_borrow(|l| Rc::clone(&l.theme))
}

/// Takes the theme `name`, built in or from `themes/` next to the config file, if it is not the one
/// read last; a file with an error keeps the theme in use. Returns whether the theme changed.
pub fn refresh(config: Option<&Path>, name: &str) -> bool {
    let folder = config.and_then(Path::parent);
    let builtin = Theme::builtin(name);
    let path = builtin.is_none().then(|| {
        let file = format!("{}.css", name.trim_end_matches(".css"));
        folder.unwrap_or(Path::new("")).join("themes").join(file)
    });
    let modified = path
        .as_ref()
        .and_then(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    LOADED.with_borrow_mut(|loaded| {
        if loaded.name == name && loaded.modified == modified {
            return false;
        }
        loaded.name = name.to_string();
        loaded.modified = modified;
        let read = match (builtin, &path) {
            (Some(theme), _) => Ok(theme),
            (None, Some(path)) => std::fs::read_to_string(path)
                .map_err(|e| e.to_string())
                .and_then(|text| Theme::parse(&text)),
            (None, None) => Ok(Theme::default()),
        };
        match read {
            Ok(theme) => {
                let changed = *loaded.theme != theme;
                loaded.theme = Rc::new(theme);
                changed
            }
            Err(e) => {
                crate::log(&format!("theme error, keeping the previous one: {e}"));
                false
            }
        }
    })
}
