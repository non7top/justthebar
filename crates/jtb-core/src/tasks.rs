use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::activity::ActivityState;

/// A window's place in the saved order. The handle alone is not trusted: handles are reused
/// after a reboot, so the executable has to match as well.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWindow {
    pub id: isize,
    pub exe: String,
}

/// Reads a saved order. Entries that are not a window are skipped; text that is not a JSON list
/// (empty, truncated, another shape) is an error.
pub fn parse_order(text: &str) -> Result<Vec<SavedWindow>, String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let serde_json::Value::Array(entries) = value else {
        return Err("not a list".to_string());
    };
    Ok(entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value(entry).ok())
        .collect())
}

pub fn order_to_json(order: &[SavedWindow]) -> String {
    serde_json::to_string(order).unwrap_or_default()
}

const MAX_ORDER_BYTES: u64 = 1 << 20;

/// The saved order in `path`; empty when the file does not exist. A file that cannot be used
/// (unreadable, too large, not a list) is deleted so it is not read again, and reported as `Err`.
pub fn load_order_file(path: &Path) -> Result<Vec<SavedWindow>, String> {
    let read = std::fs::metadata(path).and_then(|meta| {
        if meta.len() > MAX_ORDER_BYTES {
            Err(std::io::Error::other("file is too large"))
        } else {
            std::fs::read_to_string(path)
        }
    });
    let parsed = match read {
        Ok(text) => parse_order(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    };
    if parsed.is_err() {
        let _ = std::fs::remove_file(path);
    }
    parsed
}

/// Writes through a temp file so a crash mid-write cannot leave a torn file at `path`.
pub fn write_order_file(path: &Path, json: &str) -> std::io::Result<()> {
    let temp = path.with_extension("json.tmp");
    let result = std::fs::write(&temp, json).and_then(|()| std::fs::rename(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// One window shown on the bar. `id` is the window handle value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: isize,
    pub title: String,
    /// Full path of the window's executable; empty when it could not be read.
    pub exe: String,
    pub activity: ActivityState,
}

/// The windows on the taskbar in creation order, and which one is active.
#[derive(Debug, Default)]
pub struct Tasks {
    items: Vec<Task>,
    active: Option<isize>,
    flashing: Vec<isize>,
    title_changed: Vec<isize>,
    status_changed: Vec<isize>,
}

impl Tasks {
    pub fn items(&self) -> &[Task] {
        &self.items
    }

    pub fn active(&self) -> Option<isize> {
        self.active
    }

    /// Adds the window, or updates its title if it is already listed. A new title on a window
    /// that is not active is remembered until the window is activated.
    pub fn upsert(&mut self, id: isize, title: String) {
        match self.items.iter_mut().find(|t| t.id == id) {
            Some(task) => {
                if task.title != title
                    && self.active != Some(id)
                    && !self.title_changed.contains(&id)
                    && task.activity != ActivityState::Working
                {
                    self.title_changed.push(id);
                }
                task.title = title;
            }
            None => self.items.push(Task {
                id,
                title,
                exe: String::new(),
                activity: ActivityState::default(),
            }),
        }
    }

    pub fn has_new_title(&self, id: isize) -> bool {
        self.title_changed.contains(&id)
    }

    pub fn has_status_changed(&self, id: isize) -> bool {
        self.status_changed.contains(&id)
    }

    pub fn set_status_changed(&mut self, id: isize, changed: bool) {
        self.status_changed.retain(|f| *f != id);
        if changed && self.active != Some(id) {
            self.status_changed.push(id);
        }
    }

    pub fn activity_state(&self, id: isize) -> ActivityState {
        self.items
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.activity)
            .unwrap_or_default()
    }

    pub fn set_activity_state(&mut self, id: isize, state: ActivityState) {
        if let Some(task) = self.items.iter_mut().find(|t| t.id == id) {
            task.activity = state;
        }
    }

    pub fn is_flashing(&self, id: isize) -> bool {
        self.flashing.contains(&id)
    }

    /// Marks the window as asking for attention. The active window never flashes.
    pub fn set_flashing(&mut self, id: isize, flashing: bool) {
        self.flashing.retain(|f| *f != id);
        if flashing && self.active != Some(id) {
            self.flashing.push(id);
        }
    }

    pub fn remove(&mut self, id: isize) {
        self.flashing.retain(|f| *f != id);
        self.title_changed.retain(|f| *f != id);
        self.status_changed.retain(|f| *f != id);
        self.items.retain(|t| t.id != id);
        if self.active == Some(id) {
            self.active = None;
        }
    }

    pub fn get(&self, id: isize) -> Option<&Task> {
        self.items.iter().find(|t| t.id == id)
    }

    pub fn set_exe(&mut self, id: isize, exe: String) {
        if let Some(task) = self.items.iter_mut().find(|t| t.id == id) {
            task.exe = exe;
        }
    }

    /// Moves task `from` to where task `to` is. The order lasts until the window closes.
    pub fn move_to(&mut self, from: isize, to: isize) {
        let (Some(from_at), Some(to_at)) = (
            self.items.iter().position(|t| t.id == from),
            self.items.iter().position(|t| t.id == to),
        ) else {
            return;
        };
        let task = self.items.remove(from_at);
        self.items.insert(to_at, task);
    }

    /// The windows in their current order, for saving.
    pub fn order(&self) -> Vec<SavedWindow> {
        self.items
            .iter()
            .map(|t| SavedWindow {
                id: t.id,
                exe: t.exe.clone(),
            })
            .collect()
    }

    /// Puts the windows found in `saved` first, in that order. Others keep their order after them.
    pub fn apply_order(&mut self, saved: &[SavedWindow]) {
        let rank = |t: &Task| {
            saved
                .iter()
                .position(|s| s.id == t.id && s.exe == t.exe)
                .unwrap_or(saved.len())
        };
        self.items.sort_by_key(rank);
    }

    pub fn contains(&self, id: isize) -> bool {
        self.items.iter().any(|t| t.id == id)
    }

    pub fn set_active(&mut self, id: Option<isize>) {
        self.active = id;
        if let Some(id) = id {
            self.flashing.retain(|f| *f != id);
            self.title_changed.retain(|f| *f != id);
            self.status_changed.retain(|f| *f != id);
        }
    }

    /// Replaces the list, keeping the order of windows that were already listed. Returns whether
    /// the visible list or active window changed.
    pub fn replace_all(&mut self, tasks: Vec<Task>) -> bool {
        let before_items = self.items.clone();
        let before_active = self.active;
        self.items.retain(|t| tasks.iter().any(|n| n.id == t.id));
        self.flashing.retain(|f| tasks.iter().any(|n| n.id == *f));
        self.title_changed
            .retain(|f| tasks.iter().any(|n| n.id == *f));
        self.status_changed
            .retain(|f| tasks.iter().any(|n| n.id == *f));
        for task in tasks {
            self.upsert(task.id, task.title);
            self.set_exe(task.id, task.exe);
            if task.activity != ActivityState::default() {
                self.set_activity_state(task.id, task.activity);
            }
        }
        if self.active.is_some_and(|id| !self.contains(id)) {
            self.active = None;
        }
        self.items != before_items || self.active != before_active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: isize, title: &str) -> Task {
        Task {
            id,
            title: title.to_string(),
            exe: String::new(),
            activity: ActivityState::default(),
        }
    }

    #[test]
    fn upsert_keeps_creation_order_and_updates_titles() {
        let mut tasks = Tasks::default();
        tasks.upsert(1, "one".into());
        tasks.upsert(2, "two".into());
        tasks.upsert(1, "uno".into());
        assert_eq!(tasks.items(), &[task(1, "uno"), task(2, "two")]);
    }

    #[test]
    fn removing_the_active_window_clears_it() {
        let mut tasks = Tasks::default();
        tasks.upsert(1, "one".into());
        tasks.set_active(Some(1));
        tasks.remove(1);
        assert!(tasks.items().is_empty());
        assert_eq!(tasks.active(), None);
    }

    #[test]
    fn activating_a_flashing_window_stops_the_flash() {
        let mut tasks = Tasks::default();
        tasks.upsert(1, "one".into());
        tasks.set_flashing(1, true);
        assert!(tasks.is_flashing(1));
        tasks.set_active(Some(1));
        assert!(!tasks.is_flashing(1));
        tasks.set_flashing(1, true);
        assert!(!tasks.is_flashing(1));
    }

    #[test]
    fn a_new_title_on_an_inactive_window_is_flagged_until_activated() {
        let mut tasks = Tasks::default();
        tasks.upsert(1, "one".into());
        tasks.upsert(2, "two".into());
        tasks.set_active(Some(2));
        tasks.upsert(1, "one".into());
        assert!(!tasks.has_new_title(1));
        tasks.upsert(1, "one (3)".into());
        tasks.upsert(2, "two!".into());
        assert!(tasks.has_new_title(1));
        assert!(!tasks.has_new_title(2));
        tasks.set_active(Some(1));
        assert!(!tasks.has_new_title(1));
    }

    #[test]
    fn status_change_is_cleared_on_activate() {
        let mut tasks = Tasks::default();
        tasks.upsert(1, "one".into());
        tasks.set_status_changed(1, true);
        assert!(tasks.has_status_changed(1));
        tasks.set_active(Some(1));
        assert!(!tasks.has_status_changed(1));
    }

    #[test]
    fn working_task_title_update_does_not_set_title_changed() {
        let mut tasks = Tasks::default();
        tasks.upsert(1, "step 1".into());
        tasks.set_activity_state(1, ActivityState::Working);
        tasks.upsert(1, "step 2".into());
        assert!(!tasks.has_new_title(1));
    }

    #[test]
    fn move_to_puts_a_task_where_the_other_is() {
        let mut tasks = Tasks::default();
        for id in 1..=3 {
            tasks.upsert(id, format!("w{id}"));
        }
        tasks.move_to(1, 3);
        let ids: Vec<isize> = tasks.items().iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![2, 3, 1]);
        tasks.move_to(1, 99);
        assert_eq!(tasks.items().len(), 3);
    }

    fn ids(tasks: &Tasks) -> Vec<isize> {
        tasks.items().iter().map(|t| t.id).collect()
    }

    #[test]
    fn saved_order_is_applied_to_matching_windows_first() {
        let mut tasks = Tasks::default();
        for id in 1..=4 {
            tasks.upsert(id, format!("w{id}"));
            tasks.set_exe(id, format!("c:\\app{id}.exe"));
        }
        let saved = vec![
            SavedWindow {
                id: 3,
                exe: "c:\\app3.exe".into(),
            },
            SavedWindow {
                id: 99,
                exe: "c:\\gone.exe".into(),
            },
            SavedWindow {
                id: 1,
                exe: "c:\\app1.exe".into(),
            },
        ];
        tasks.apply_order(&saved);
        assert_eq!(ids(&tasks), vec![3, 1, 2, 4]);
    }

    #[test]
    fn a_reused_handle_with_another_exe_is_not_reordered() {
        let mut tasks = Tasks::default();
        tasks.upsert(1, "one".into());
        tasks.set_exe(1, "c:\\a.exe".into());
        tasks.upsert(2, "two".into());
        tasks.set_exe(2, "c:\\b.exe".into());
        tasks.apply_order(&[SavedWindow {
            id: 2,
            exe: "c:\\other.exe".into(),
        }]);
        assert_eq!(ids(&tasks), vec![1, 2]);
    }

    #[test]
    fn order_round_trips_and_bad_text_is_an_error() {
        let mut tasks = Tasks::default();
        tasks.upsert(7, "seven".into());
        tasks.set_exe(7, "c:\\a.exe".into());
        let order = tasks.order();
        assert_eq!(parse_order(&order_to_json(&order)), Ok(order));
        assert!(parse_order("not json").is_err());
    }

    #[test]
    fn bad_entries_are_skipped_and_bad_files_are_errors() {
        let good = r#"{"id":5,"exe":"c:\\a.exe"}"#;
        let mixed = format!(r#"[{good}, 3, {{"id":"x"}}, null, {{"exe":"c:\\b.exe"}}]"#);
        assert_eq!(
            parse_order(&mixed),
            Ok(vec![SavedWindow {
                id: 5,
                exe: "c:\\a.exe".into()
            }])
        );
        assert_eq!(parse_order("[]"), Ok(vec![]));
        for bad in ["", "   ", "{}", "null", "42", &format!("[{good}")] {
            assert!(parse_order(bad).is_err(), "{bad:?}");
        }
    }

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("jtb-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn file(&self) -> std::path::PathBuf {
            self.0.join("prybar.windows.json")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn saved(id: isize, exe: &str) -> SavedWindow {
        SavedWindow {
            id,
            exe: exe.into(),
        }
    }

    #[test]
    fn a_missing_order_file_is_an_empty_order() {
        let dir = TempDir::new("missing");
        assert_eq!(load_order_file(&dir.file()), Ok(vec![]));
    }

    #[test]
    fn a_written_order_file_loads_back_and_leaves_no_temp_file() {
        let dir = TempDir::new("roundtrip");
        let order = vec![saved(2, "c:\\b.exe"), saved(1, "c:\\a.exe")];
        write_order_file(&dir.file(), &order_to_json(&order)).unwrap();
        write_order_file(&dir.file(), &order_to_json(&order[..1])).unwrap();
        assert_eq!(load_order_file(&dir.file()), Ok(order[..1].to_vec()));
        let names: Vec<_> = std::fs::read_dir(&dir.0).unwrap().collect();
        assert_eq!(names.len(), 1);
    }

    #[test]
    fn unusable_order_files_are_reported_and_deleted() {
        let dir = TempDir::new("corrupt");
        let oversized = format!("[{}]", " ".repeat(MAX_ORDER_BYTES as usize));
        let cases: [(&str, &[u8]); 6] = [
            ("empty", b""),
            ("truncated", br#"[{"id":1,"exe":"c:\\a.exe"}"#),
            ("not a list", br#"{"id":1}"#),
            ("garbage", b"\x00\x01\x02 not json"),
            ("not utf-8", b"[\xff\xfe]"),
            ("too large", oversized.as_bytes()),
        ];
        for (name, bytes) in cases {
            std::fs::write(dir.file(), bytes).unwrap();
            assert!(load_order_file(&dir.file()).is_err(), "{name}");
            assert!(!dir.file().exists(), "{name} was not deleted");
        }
    }

    #[test]
    fn an_order_file_with_some_bad_entries_keeps_the_good_ones() {
        let dir = TempDir::new("partial");
        std::fs::write(dir.file(), r#"[{"id":1,"exe":"a"}, 7, {"id":2}]"#).unwrap();
        assert_eq!(load_order_file(&dir.file()), Ok(vec![saved(1, "a")]));
        assert!(dir.file().exists());
    }

    #[test]
    fn a_directory_where_the_file_should_be_is_reported() {
        let dir = TempDir::new("directory");
        std::fs::create_dir(dir.file()).unwrap();
        assert!(load_order_file(&dir.file()).is_err());
        assert!(write_order_file(&dir.file(), "[]").is_err());
        assert!(!dir.file().with_extension("json.tmp").exists());
    }

    #[test]
    fn duplicate_saved_entries_do_not_break_the_order() {
        let mut tasks = Tasks::default();
        for id in 1..=2 {
            tasks.upsert(id, format!("w{id}"));
            tasks.set_exe(id, "c:\\a.exe".into());
        }
        let entry = |id| SavedWindow {
            id,
            exe: "c:\\a.exe".into(),
        };
        tasks.apply_order(&[entry(2), entry(2), entry(1)]);
        assert_eq!(ids(&tasks), vec![2, 1]);
    }

    #[test]
    fn replace_all_drops_missing_and_keeps_order() {
        let mut tasks = Tasks::default();
        tasks.upsert(1, "one".into());
        tasks.upsert(2, "two".into());
        tasks.set_active(Some(2));
        assert!(tasks.replace_all(vec![task(3, "three"), task(1, "one!")]));
        assert_eq!(tasks.items(), &[task(1, "one!"), task(3, "three")]);
        assert_eq!(tasks.active(), None);
        assert!(!tasks.replace_all(vec![task(1, "one!"), task(3, "three")]));
    }
}
