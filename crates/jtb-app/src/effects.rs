//! The effects on offer: the built-in ones and the DLLs in the `effects` folder beside the exe.
use std::cell::OnceCell;
use std::time::Instant;

use jtb_core::effect::{self, Frame};
use jtb_win::plugin::Effect;

thread_local! {
    static PLUGINS: OnceCell<Vec<(String, Effect)>> = const { OnceCell::new() };
    static SINCE: Instant = Instant::now();
}

fn load() -> Vec<(String, Effect)> {
    let folder = std::env::current_exe().map(|exe| exe.with_file_name("effects"));
    let Ok(Ok(entries)) = folder.map(std::fs::read_dir) else {
        return Vec::new();
    };
    let mut loaded: Vec<(String, Effect)> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            path.extension()?
                .eq_ignore_ascii_case("dll")
                .then_some(())?;
            let effect = Effect::load(&path)
                .inspect_err(|e| crate::log(&format!("effects: {}: {e}", path.display())))
                .ok()?;
            crate::log(&format!("effects: loaded {}", path.display()));
            Some((effect.name(), effect))
        })
        .filter(|(name, _)| name != "none" && !effect::BUILTIN.contains(&name.as_str()))
        .collect();
    loaded.sort_by(|a, b| a.0.cmp(&b.0));
    loaded
}

/// Milliseconds the effects have been running.
pub fn elapsed_ms() -> f32 {
    SINCE.with(|since| since.elapsed().as_secs_f32() * 1000.0)
}

pub fn names() -> Vec<String> {
    let builtin = effect::BUILTIN.iter().map(|name| name.to_string());
    PLUGINS.with(|plugins| {
        let own = plugins
            .get_or_init(load)
            .iter()
            .map(|(name, _)| name.clone());
        builtin.chain(own).collect()
    })
}

pub fn frame(name: &str, elapsed: f32, index: usize, count: usize) -> Option<Frame> {
    effect::builtin(name, elapsed, index, count).or_else(|| {
        PLUGINS.with(|plugins| {
            let all = plugins.get_or_init(load);
            let (_, own) = all.iter().find(|(known, _)| known == name)?;
            own.frame(elapsed, index, count)
        })
    })
}
