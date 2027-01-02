use std::collections::BTreeMap;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::activity::NotificationRule;
use crate::buttons::Tiling;
use crate::config::{GroupConfig, PinConfig};
use crate::grouping::{entry_matches, file_name, file_stem};

/// What the app itself changes while running, kept apart from the user's `prybar.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Keys of groups folded by the user: a bare key on every bar, `bar|key` on one.
    pub folded: Vec<String>,
    /// Group keys in the order the user dragged them.
    pub order: Vec<String>,
    /// Pins added from the bar.
    pub pins: Vec<PinConfig>,
    /// Paths of config pins the user removed from the bar.
    pub unpinned: Vec<String>,
    /// User-created notification/activity rules.
    pub rules: Vec<NotificationRule>,
    /// Custom executable groups paired from the bar.
    pub groups: Vec<GroupConfig>,
    /// Executable entries unpaired from config-defined groups.
    pub ungrouped: Vec<String>,
    /// Custom display names for group headers, keyed by group key.
    pub names: BTreeMap<String, String>,
    /// Keys of groups whose windows show their own icons under the header's.
    pub own_icons: Vec<String>,
    /// Keys of groups whose title stays off their tiles.
    pub own_titles: Vec<String>,
    /// `Tiling::after` of the groups that have one, by group key.
    pub tile_after: BTreeMap<String, u16>,
    /// The effect chosen for a group's title, by group key; `none` for no effect.
    pub effects: BTreeMap<String, String>,
}

impl State {
    pub fn parse(text: &str) -> Result<State, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// The groups folded on bar `bar`.
    pub fn folded_on(&self, bar: usize) -> HashSet<String> {
        let own = format!("{bar}|");
        self.folded
            .iter()
            .filter_map(|entry| match entry.split_once('|') {
                Some(_) => entry.strip_prefix(&own),
                None => Some(entry.as_str()),
            })
            .map(str::to_string)
            .collect()
    }

    /// Folds or unfolds group `key` on bar `bar` of `bars` only.
    pub fn toggle_fold(&mut self, key: &str, bar: usize, bars: usize) {
        let own = format!("{bar}|{key}");
        if let Some(index) = self.folded.iter().position(|k| k == key) {
            // Folded everywhere: the other bars keep it.
            self.folded.remove(index);
            let others = (0..bars).filter(|&other| other != bar);
            self.folded
                .extend(others.map(|other| format!("{other}|{key}")));
        } else if let Some(index) = self.folded.iter().position(|k| *k == own) {
            self.folded.remove(index);
        } else {
            self.folded.push(own);
        }
    }

    pub fn tiling(&self, key: &str) -> Tiling {
        Tiling {
            after: self.tile_after.get(key).copied(),
            own_title: self.own_titles.iter().any(|k| k == key),
        }
    }

    pub fn toggle_own_title(&mut self, key: &str) {
        match self.own_titles.iter().position(|k| k == key) {
            Some(index) => {
                self.own_titles.remove(index);
            }
            None => self.own_titles.push(key.to_string()),
        }
    }

    pub fn set_tile_after(&mut self, key: &str, after: Option<u16>) {
        match after {
            Some(after) => self.tile_after.insert(key.to_string(), after),
            None => self.tile_after.remove(key),
        };
    }

    /// `None` leaves it to the theme.
    pub fn set_effect(&mut self, key: &str, effect: Option<String>) {
        match effect {
            Some(effect) => self.effects.insert(key.to_string(), effect),
            None => self.effects.remove(key),
        };
    }

    pub fn toggle_own_icons(&mut self, key: &str) {
        match self.own_icons.iter().position(|k| k == key) {
            Some(index) => {
                self.own_icons.remove(index);
            }
            None => self.own_icons.push(key.to_string()),
        }
    }

    /// Moves `from` to where `to` is within `sequence` (the keys on screen, in order). Keys of
    /// other bars that are not in `sequence` keep their relative order, after it.
    pub fn move_key(&mut self, sequence: &[String], from: &str, to: &str) {
        let mut moved = sequence.to_vec();
        let (Some(from_at), Some(to_at)) = (
            moved.iter().position(|k| k == from),
            moved.iter().position(|k| k == to),
        ) else {
            return;
        };
        let key = moved.remove(from_at);
        moved.insert(to_at, key);
        let rest: Vec<String> = self
            .order
            .iter()
            .filter(|k| !moved.contains(k))
            .cloned()
            .collect();
        self.order = moved;
        self.order.extend(rest);
    }

    /// Adds a pin unless its bar already has one with the same path; a pin that was on every bar
    /// moves to the new one's. Returns whether anything changed.
    pub fn add_pin(&mut self, pin: PinConfig, config_pins: &[PinConfig]) -> bool {
        let same = |p: &PinConfig| p.path.eq_ignore_ascii_case(&pin.path);
        let hidden = self
            .unpinned
            .iter()
            .any(|u| u.eq_ignore_ascii_case(&pin.path));
        let narrowed_config =
            pin.bar.is_some() && !hidden && config_pins.iter().any(|p| same(p) && p.bar.is_none());
        let narrowed = narrowed_config
            || (pin.bar.is_some() && self.pins.iter().any(|p| same(p) && p.bar.is_none()));
        if !narrowed && self.pins.iter().any(|p| same(p) && p.bar == pin.bar) {
            return false;
        }
        if narrowed_config {
            self.unpinned.push(pin.path.clone());
        } else if pin.bar.is_none() {
            self.unpinned.retain(|p| !p.eq_ignore_ascii_case(&pin.path));
        }
        self.pins
            .retain(|p| !(same(p) && (p.bar.is_none() || p.bar == pin.bar)));
        self.pins.push(pin);
        true
    }

    /// Removes a pin from bar `bar` of `bars`, whether it came from the config or from the bar.
    pub fn remove_pin(&mut self, path: &str, bar: usize, bars: usize) {
        self.pins
            .retain(|p| !(p.path.eq_ignore_ascii_case(path) && p.shows_on(bar, bars)));
        if !self.unpinned.iter().any(|p| p.eq_ignore_ascii_case(path)) {
            self.unpinned.push(path.to_string());
        }
    }

    /// The pins of bar `bar` of `bars`: config pins that were not removed, then those added from
    /// the bar, one per path.
    pub fn effective_pins(
        &self,
        config_pins: &[PinConfig],
        bar: usize,
        bars: usize,
    ) -> Vec<PinConfig> {
        let mut pins: Vec<PinConfig> = config_pins
            .iter()
            .filter(|p| {
                p.shows_on(bar, bars)
                    && !self
                        .unpinned
                        .iter()
                        .any(|u| u.eq_ignore_ascii_case(&p.path))
            })
            .cloned()
            .collect();
        for pin in self.pins.iter().filter(|p| p.shows_on(bar, bars)) {
            if !pins.iter().any(|p| p.path.eq_ignore_ascii_case(&pin.path)) {
                pins.push(pin.clone());
            }
        }
        pins
    }

    /// Adds a notification rule for an executable, replacing an existing rule for that executable.
    pub fn add_rule(&mut self, rule: NotificationRule) {
        self.rules
            .retain(|r| !r.exe.eq_ignore_ascii_case(&rule.exe));
        self.rules.push(rule);
    }

    /// Returns the active rules: config rules plus user-created rules from state.
    /// Falls back to default coding-agent rules if none are configured.
    pub fn effective_rules(&self, config_rules: &[NotificationRule]) -> Vec<NotificationRule> {
        let mut rules = config_rules.to_vec();
        for rule in &self.rules {
            if !rules.iter().any(|r| r.exe.eq_ignore_ascii_case(&rule.exe)) {
                rules.push(rule.clone());
            }
        }
        if rules.is_empty() {
            crate::activity::default_rules()
        } else {
            rules
        }
    }

    /// Active custom groups: `config_groups` minus `ungrouped` exclusions, merged with user-paired
    /// `self.groups`. Groups with fewer than two executables are omitted.
    pub fn effective_groups(&self, config_groups: &[GroupConfig]) -> Vec<GroupConfig> {
        let mut out = Vec::new();
        for cg in config_groups {
            let mut exes: Vec<String> = cg
                .exes
                .iter()
                .filter(|e| {
                    !entry_in_list(&self.ungrouped, e) && !self.claimed_elsewhere(&cg.name, e)
                })
                .cloned()
                .collect();
            if let Some(sg) = self
                .groups
                .iter()
                .find(|sg| sg.name.eq_ignore_ascii_case(&cg.name))
            {
                for e in &sg.exes {
                    if !entry_in_list(&exes, e) {
                        exes.push(e.clone());
                    }
                }
            }
            if exes.len() >= 2 {
                out.push(GroupConfig {
                    name: cg.name.clone(),
                    exes,
                });
            }
        }
        for sg in &self.groups {
            if config_groups
                .iter()
                .any(|cg| cg.name.eq_ignore_ascii_case(&sg.name))
            {
                continue;
            }
            let mut exes = Vec::new();
            for e in &sg.exes {
                if !entry_in_list(&exes, e) {
                    exes.push(e.clone());
                }
            }
            if exes.len() >= 2 {
                out.push(GroupConfig {
                    name: sg.name.clone(),
                    exes,
                });
            }
        }
        out
    }

    fn claimed_elsewhere(&self, group_name: &str, entry: &str) -> bool {
        self.groups
            .iter()
            .any(|sg| !sg.name.eq_ignore_ascii_case(group_name) && entry_in_list(&sg.exes, entry))
    }

    /// Pairs `source_exes` into `target_exe`'s group (creating one named `target_name` if needed).
    /// Returns the resulting group name if state changed.
    pub fn pair_exes(
        &mut self,
        config_groups: &[GroupConfig],
        source_exes: &[String],
        target_exe: &str,
        target_name: &str,
    ) -> Option<String> {
        if !is_linkable_exe(target_exe) {
            return None;
        }
        let target_entry = exe_entry(target_exe);
        let mut sources = Vec::new();
        for exe in source_exes {
            if !is_linkable_exe(exe) {
                continue;
            }
            let entry = exe_entry(exe);
            if entry != target_entry && !sources.iter().any(|s| s == &entry) {
                sources.push(entry);
            }
        }
        if sources.is_empty() {
            return None;
        }
        let effective = self.effective_groups(config_groups);
        let target_group = effective
            .iter()
            .find(|g| g.exes.iter().any(|e| entry_matches(e, target_exe)))
            .cloned();
        if let Some(tg) = &target_group {
            if sources
                .iter()
                .all(|s| tg.exes.iter().any(|e| entry_matches(e, s)))
            {
                return None;
            }
        }

        for s in &sources {
            self.unpair_exe(config_groups, s);
        }

        let effective_after = self.effective_groups(config_groups);
        let target_group = effective_after
            .iter()
            .find(|g| g.exes.iter().any(|e| entry_matches(e, target_exe)))
            .cloned();
        let group_name = match &target_group {
            Some(tg) => tg.name.clone(),
            None => unique_group_name(target_name, target_exe, config_groups, &self.groups),
        };

        if let Some(sg) = self
            .groups
            .iter_mut()
            .find(|g| g.name.eq_ignore_ascii_case(&group_name))
        {
            if !entry_in_list(&sg.exes, &target_entry) {
                sg.exes.push(target_entry);
            }
            for s in sources {
                if !entry_in_list(&sg.exes, &s) {
                    sg.exes.push(s);
                }
            }
        } else {
            let mut exes = vec![target_entry];
            exes.extend(sources);
            self.groups.push(GroupConfig {
                name: group_name.clone(),
                exes,
            });
        }
        Some(group_name)
    }

    /// Removes `exe` from any paired group (both user-paired and config-defined).
    pub fn unpair_exe(&mut self, config_groups: &[GroupConfig], exe: &str) -> bool {
        let mut changed = false;
        let before_groups = self.groups.clone();
        for g in &mut self.groups {
            g.exes.retain(|e| !entry_matches(e, exe));
        }
        self.groups.retain(|g| g.exes.len() >= 2);
        if self.groups != before_groups {
            changed = true;
        }
        for cg in config_groups {
            for e in &cg.exes {
                if entry_matches(e, exe) && !entry_in_list(&self.ungrouped, e) {
                    self.ungrouped.push(e.clone());
                    changed = true;
                }
            }
        }
        changed
    }

    /// Dissolves a paired group by name without modifying `prybar.json`.
    pub fn unpair_group(&mut self, config_groups: &[GroupConfig], group_name: &str) -> bool {
        let before_len = self.groups.len();
        self.groups
            .retain(|g| !g.name.eq_ignore_ascii_case(group_name));
        let mut changed = self.groups.len() != before_len;
        for cg in config_groups {
            if cg.name.eq_ignore_ascii_case(group_name) {
                for e in &cg.exes {
                    if !entry_in_list(&self.ungrouped, e) {
                        self.ungrouped.push(e.clone());
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// Sets or clears (when blank) a custom display name for a group key.
    pub fn rename_group(&mut self, key: &str, name: &str) -> bool {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            self.names.remove(key).is_some()
        } else if self.names.get(key).is_some_and(|cur| cur == trimmed) {
            false
        } else {
            self.names.insert(key.to_string(), trimmed.to_string());
            true
        }
    }

    /// Updates `order`, `folded`, and `names` when a button's group key changes.
    pub fn replace_key(&mut self, old_key: &str, new_key: &str) {
        if old_key == new_key {
            return;
        }
        replace_vec_key(&mut self.order, old_key, new_key);
        replace_vec_key(&mut self.folded, old_key, new_key);
        for entry in &mut self.folded {
            if let Some((bar, key)) = entry.split_once('|') {
                if key == old_key {
                    *entry = format!("{bar}|{new_key}");
                }
            }
        }
        replace_vec_key(&mut self.own_titles, old_key, new_key);
        if let Some(after) = self.tile_after.remove(old_key) {
            self.tile_after.entry(new_key.to_string()).or_insert(after);
        }
        if let Some(effect) = self.effects.remove(old_key) {
            self.effects.entry(new_key.to_string()).or_insert(effect);
        }
        if let Some(name) = self.names.remove(old_key) {
            self.names.entry(new_key.to_string()).or_insert(name);
        }
    }
}

pub fn is_linkable_exe(exe: &str) -> bool {
    !exe.trim().is_empty() && !file_name(exe).eq_ignore_ascii_case("applicationframehost.exe")
}

fn exe_entry(exe: &str) -> String {
    file_name(exe).to_ascii_lowercase()
}

fn entry_in_list(list: &[String], entry: &str) -> bool {
    list.iter()
        .any(|item| item.eq_ignore_ascii_case(entry) || entry_matches(item, entry))
}

fn unique_group_name(
    preferred: &str,
    target_exe: &str,
    config_groups: &[GroupConfig],
    state_groups: &[GroupConfig],
) -> String {
    let base = if preferred.trim().is_empty() {
        file_stem(target_exe).trim().to_string()
    } else {
        preferred.trim().to_string()
    };
    let taken = |candidate: &str| {
        config_groups
            .iter()
            .chain(state_groups.iter())
            .any(|g| g.name.eq_ignore_ascii_case(candidate))
    };
    if !taken(&base) {
        return base;
    }
    for n in 2.. {
        let candidate = format!("{base} {n}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    base
}

fn replace_vec_key(list: &mut Vec<String>, old_key: &str, new_key: &str) {
    let has_new = list.iter().any(|k| k == new_key);
    if has_new {
        list.retain(|k| k != old_key);
    } else if let Some(slot) = list.iter_mut().find(|k| *k == old_key) {
        *slot = new_key.to_string();
    }
}

/// Splits a command line the way a shortcut stores it: spaces separate, double quotes group.
pub fn split_args(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(current);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|k| k.to_string()).collect()
    }

    #[test]
    fn window_icons_toggle_per_group_and_are_saved() {
        let mut state = State::default();
        state.toggle_own_icons("a");
        assert_eq!(State::parse(&state.to_json()).unwrap().own_icons, ["a"]);
        state.toggle_own_icons("a");
        assert!(state.own_icons.is_empty());
    }

    #[test]
    fn folding_toggles() {
        let mut state = State::default();
        state.toggle_fold("a", 0, 1);
        assert_eq!(state.folded, keys(&["0|a"]));
        state.toggle_fold("a", 0, 1);
        assert!(state.folded.is_empty());
    }

    #[test]
    fn moving_a_key_down_and_up() {
        let mut state = State::default();
        let seq = keys(&["a", "b", "c"]);
        state.move_key(&seq, "a", "c");
        assert_eq!(state.order, keys(&["b", "c", "a"]));
        state.move_key(&seq, "c", "a");
        assert_eq!(state.order, keys(&["c", "a", "b"]));
    }

    #[test]
    fn keys_of_other_bars_stay_after_the_moved_ones() {
        let mut state = State {
            order: keys(&["x", "a", "y"]),
            ..State::default()
        };
        state.move_key(&keys(&["a", "b"]), "b", "a");
        assert_eq!(state.order, keys(&["b", "a", "x", "y"]));
    }

    #[test]
    fn unknown_keys_do_nothing() {
        let mut state = State::default();
        state.move_key(&keys(&["a"]), "a", "zzz");
        assert!(state.order.is_empty());
    }

    #[test]
    fn pins_are_unique_by_path() {
        let mut state = State::default();
        let pin = PinConfig {
            name: "n".into(),
            path: r"C:\a.exe".into(),
            args: vec![],
            ..PinConfig::default()
        };
        assert!(state.add_pin(pin.clone(), &[]));
        assert!(!state.add_pin(
            PinConfig {
                path: r"c:\A.EXE".into(),
                ..pin
            },
            &[]
        ));
        state.remove_pin(r"C:\A.exe", 0, 1);
        assert!(state.pins.is_empty());
    }

    #[test]
    fn a_pin_stays_on_the_bar_it_was_dropped_on() {
        let on = |path: &str, bar| PinConfig {
            path: path.to_string(),
            bar,
            ..PinConfig::default()
        };
        let config_pins = [on("a", None)];
        let mut state = State::default();
        assert!(state.add_pin(on("b", None), &config_pins));

        assert!(state.add_pin(on("b", Some(1)), &config_pins));
        assert!(state.add_pin(on("a", Some(1)), &config_pins));
        assert!(state.effective_pins(&config_pins, 0, 2).is_empty());
        assert_eq!(state.effective_pins(&config_pins, 1, 2).len(), 2);
        assert!(!state.add_pin(on("a", Some(1)), &config_pins));

        assert!(state.add_pin(on("a", Some(0)), &config_pins));
        state.remove_pin("a", 1, 2);
        assert_eq!(state.effective_pins(&config_pins, 0, 2), [on("a", Some(0))]);
        assert_eq!(state.effective_pins(&config_pins, 1, 2), [on("b", Some(1))]);
        // With the second bar gone its pin is not lost.
        assert_eq!(state.effective_pins(&config_pins, 0, 1).len(), 2);
    }

    #[test]
    fn a_config_pin_can_be_hidden_and_pinned_again() {
        let config_pin = PinConfig {
            name: "n".into(),
            path: r"C:\a.exe".into(),
            args: vec![],
            ..PinConfig::default()
        };
        let config_pins = [config_pin.clone()];
        let mut state = State::default();
        assert_eq!(
            state.effective_pins(&config_pins, 0, 1),
            vec![config_pin.clone()]
        );
        state.remove_pin(r"c:\A.EXE", 0, 1);
        assert!(state.effective_pins(&config_pins, 0, 1).is_empty());
        assert!(state.add_pin(config_pin.clone(), &config_pins));
        assert!(state.unpinned.is_empty());
        assert_eq!(state.effective_pins(&config_pins, 0, 1), vec![config_pin]);
    }

    #[test]
    fn state_round_trips_and_tolerates_missing_keys() {
        let mut state = State::default();
        state.toggle_fold("a", 0, 1);
        assert_eq!(State::parse(&state.to_json()), Ok(state));
        assert_eq!(State::parse("{}"), Ok(State::default()));
    }

    #[test]
    fn args_split_on_spaces_outside_quotes() {
        assert_eq!(
            split_args(r#"-load "my session" -x"#),
            keys(&["-load", "my session", "-x"])
        );
        assert!(split_args("   ").is_empty());
        assert_eq!(split_args(r#""""#), keys(&[""]));
    }

    #[test]
    fn pairing_and_unpairing_state_groups() {
        let mut state = State::default();
        let name = state.pair_exes(
            &[],
            &[r"D:\FirefoxPortable\App\Firefox64\firefox.exe".into()],
            r"D:\FirefoxPortable\FirefoxPortable.exe",
            "FirefoxPortable",
        );
        assert_eq!(name.as_deref(), Some("FirefoxPortable"));
        let groups = state.effective_groups(&[]);
        assert_eq!(groups.len(), 1);
        assert_eq!(
            groups[0].exes,
            keys(&["firefoxportable.exe", "firefox.exe"])
        );
        // Pairing again into the same group is a no-op.
        assert_eq!(
            state.pair_exes(
                &[],
                &[r"C:\other\firefox.exe".into()],
                r"D:\FirefoxPortable\FirefoxPortable.exe",
                "FirefoxPortable",
            ),
            None
        );
        assert!(state.unpair_exe(&[], r"C:\x\firefox.exe"));
        assert!(state.effective_groups(&[]).is_empty());
        assert!(state.groups.is_empty());
    }

    #[test]
    fn unpairing_config_group_keeps_config_untouched() {
        let cfg = vec![GroupConfig {
            name: "PuTTY".into(),
            exes: keys(&["putty.exe", "puttyportable.exe"]),
        }];
        let mut state = State::default();
        assert_eq!(state.effective_groups(&cfg).len(), 1);
        assert!(state.unpair_exe(&cfg, r"C:\p\putty.exe"));
        assert!(state.effective_groups(&cfg).is_empty());
        // Pairing putty back onto puttyportable recreates a state group cleanly.
        assert!(state
            .pair_exes(
                &cfg,
                &[r"C:\p\putty.exe".into()],
                r"C:\p\PuTTYPortable.exe",
                "PuTTYPortable",
            )
            .is_some());
        assert_eq!(state.effective_groups(&cfg).len(), 1);
        assert!(state.unpair_group(&cfg, "PuTTYPortable"));
        assert!(state.effective_groups(&cfg).is_empty());
    }

    #[test]
    fn uwp_and_empty_exes_cannot_be_paired() {
        let mut state = State::default();
        assert_eq!(
            state.pair_exes(
                &[],
                &[r"C:\Windows\System32\ApplicationFrameHost.exe".into()],
                r"C:\Windows\notepad.exe",
                "notepad",
            ),
            None
        );
        assert_eq!(
            state.pair_exes(&[], &["".into()], r"C:\Windows\notepad.exe", "notepad"),
            None
        );
    }

    #[test]
    fn a_group_is_folded_on_one_bar_only() {
        let mut state = State::default();
        state.toggle_fold("a", 1, 2);
        assert!(state.folded_on(1).contains("a"));
        assert!(state.folded_on(0).is_empty());
        state.replace_key("a", "b");
        assert!(state.folded_on(1).contains("b"));
        // A key saved before folds were per bar counts for all of them.
        state.folded = keys(&["c"]);
        state.toggle_fold("c", 0, 3);
        assert!(state.folded_on(0).is_empty());
        assert!(state.folded_on(2).contains("c"));
    }

    #[test]
    fn a_groups_tiling_is_saved_and_follows_its_key() {
        let mut state = State::default();
        state.set_tile_after("a", Some(5));
        state.toggle_own_title("a");
        state.replace_key("a", "b");
        let back = State::parse(&state.to_json()).unwrap();
        assert_eq!(back.tiling("b").after, Some(5));
        assert!(back.tiling("b").own_title);
        assert_eq!(back.tiling("a"), Tiling::default());
        state.set_tile_after("b", None);
        assert_eq!(state.tiling("b").after, None);
    }

    #[test]
    fn replace_key_preserves_order_and_fold() {
        let mut state = State {
            order: keys(&["start", "exe:a", "exe:b"]),
            folded: keys(&["exe:a"]),
            ..State::default()
        };
        assert!(state.rename_group("exe:a", "Custom A"));
        assert!(!state.rename_group("exe:a", "  Custom A "));
        state.replace_key("exe:a", "group:g");
        assert_eq!(state.order, keys(&["start", "group:g", "exe:b"]));
        assert_eq!(state.folded, keys(&["group:g"]));
        assert_eq!(
            state.names.get("group:g").map(String::as_str),
            Some("Custom A")
        );
        assert!(state.rename_group("group:g", "   "));
        assert!(state.names.is_empty());
    }
}
