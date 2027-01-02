#![windows_subsystem = "windows"]

mod about;
mod animate;
mod bar;
mod calendar;
mod dialog;
mod editor;
mod effects;
mod exitip;
mod hardware;
mod plugins;
mod popup;
mod preview;
mod reveal;
mod settings;
mod syspoll;
mod theme;
mod throne;
mod weather;
mod widgetconfig;
mod widgets;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{mpsc, Arc, OnceLock};
use std::time::SystemTime;

use jtb_core::activity::{self, ActivityState, NotificationRule};
use jtb_core::config::{
    Action, Button, Config, GlassKind, GroupConfig, OnBars, PinConfig, StartConfig, StartMenu,
    Target,
};
use jtb_core::containers::Placing;
use jtb_core::grouping::{build_rows, Row, Rules};
use jtb_core::icon::Icon;
use jtb_core::scene::{ButtonView, Drag, StartView, TrayView, WidgetView};
use jtb_core::startart;
use jtb_core::state::{is_linkable_exe, State as UiState};
use jtb_core::tasks::{load_order_file, order_to_json, write_order_file, SavedWindow, Task, Tasks};
use jtb_core::tray::{Mouse, Side, TrayIcon, TrayIcons, TrayKey};
use jtb_core::traypacket;
use jtb_core::Edge;
use jtb_win::shell::MenuItem;
use jtb_win::{explorer, menuhost, monitors, shell, startmenu, stockmenu, tasks, tray};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW,
    KillTimer, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer, TranslateMessage, MSG,
    WM_DISPLAYCHANGE, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};

const TIMER_HIDE_EXPLORER: usize = 1;
const TIMER_QUIT: usize = 2;
const TIMER_CLOCK: usize = 3;
const TIMER_WIDGETS: usize = 9;
const TIMER_CONFIG: usize = 4;
const TIMER_ZORDER: usize = 7;
const TIMER_DISPLAY: usize = 8;
const RESTART_AFTER: std::time::Duration = std::time::Duration::from_secs(600);
/// How long the displays must stay quiet before the bars are laid out again.
const DISPLAY_SETTLE_MS: u32 = 1000;

const WM_APP_RESTART: u32 = 0x8001;
const WM_APP_QUIT: u32 = 0x8002;
const WM_APP_WINKEY: u32 = 0x8003;

struct State {
    config: Config,
    /// Config file to watch; `None` when the layout was fixed on the command line.
    config_path: Option<PathBuf>,
    config_mtime: Option<SystemTime>,
    /// `--hide-explorer` forces hiding regardless of the config.
    force_hide_explorer: bool,
}

/// Normal, hot and pressed frames of the Start button.
type StartFrames = [Arc<Icon>; 3];

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static CONTROL: Cell<Option<HWND>> = const { Cell::new(None) };
    static EXPLORER_HIDDEN: Cell<bool> = const { Cell::new(false) };
    static TASKS: RefCell<Tasks> = RefCell::new(Tasks::default());
    static ICONS: RefCell<HashMap<isize, Option<Arc<Icon>>>> = RefCell::new(HashMap::new());
    static EXE_ICONS: RefCell<HashMap<String, Option<Arc<Icon>>>> = RefCell::new(HashMap::new());
    static UI_STATE: RefCell<UiState> = RefCell::new(UiState::default());
    static QUEUED_ORDER: RefCell<Vec<SavedWindow>> = const { RefCell::new(Vec::new()) };
    static TRAY_ICONS: RefCell<TrayIcons> = RefCell::new(TrayIcons::default());
    /// Program and icon id of icons an app deleted, until it adds one with that id again. A new
    /// instance of the app has a new window, so the model's own record of deletions misses it.
    static APP_DELETED: RefCell<HashSet<(String, u32)>> =
        RefCell::new(HashSet::new());
    static START_ART: RefCell<Option<(String, Option<StartFrames>)>> = const { RefCell::new(None) };
    static LAST_PRESS: Cell<[Option<std::time::Instant>; 3]> = const { Cell::new([None; 3]) };
    /// Where the Start button was clicked, in screen coordinates, until the menu is toggled.
    static START_RECT: Cell<Option<RECT>> = const { Cell::new(None) };
    /// The edge (`ABE_*`) and screen rectangle of the bar whose Start button was clicked last.
    static START_BAR: Cell<Option<(u32, RECT)>> = const { Cell::new(None) };
    static START_BAR_WINDOW: Cell<isize> = const { Cell::new(0) };
    /// Whether Open-Shell's menu was showing when the Start button was pressed.
    static START_MENU_OPEN_AT_PRESS: Cell<bool> = const { Cell::new(false) };
    static NEXT_ICON_ID: Cell<u64> = const { Cell::new(1) };
    static SHELLHOOK_MESSAGE: Cell<u32> = const { Cell::new(0) };
    static LAST_SNAPSHOT: RefCell<String> = const { RefCell::new(String::new()) };
    static STARTUP_ARGS: RefCell<Vec<std::ffi::OsString>> = const { RefCell::new(Vec::new()) };
    static RESTARTING: Cell<bool> = const { Cell::new(false) };
    static MIC_IDLE_SECONDS: Cell<u32> = const { Cell::new(0) };
    static BLINK_PHASE: Cell<bool> = const { Cell::new(false) };
    static BLINK_COUNTER: Cell<u8> = const { Cell::new(0) };
    static LAST_CLOCK: RefCell<Option<Vec<jtb_core::clock::Line>>> = const { RefCell::new(None) };
    /// Monitor rectangles (left, top, right, bottom) the bars were last laid out for.
    static LAID_OUT_FOR: RefCell<Vec<(i32, i32, i32, i32)>> = const { RefCell::new(Vec::new()) };
}

fn monitor_rects() -> Vec<(i32, i32, i32, i32)> {
    monitors::list()
        .iter()
        .map(|m| (m.rect.left, m.rect.top, m.rect.right, m.rect.bottom))
        .collect()
}

fn exe_sibling(name: &str) -> Option<PathBuf> {
    std::env::current_exe().ok().map(|p| p.with_file_name(name))
}

/// Time since the first call, which the first log line makes.
fn uptime() -> std::time::Duration {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed()
}

/// Appends a line, prefixed with milliseconds since start and the process id, to `prybar.log` next to the exe;
/// failures are ignored.
/// Runs `work`, and says so in the log when it held up the thread long enough to see.
fn timed<T>(what: &str, work: impl FnOnce() -> T) -> T {
    /// Animations step every 30 ms.
    const SEEN_MS: u128 = 20;
    /// The log need not fill up with the same news.
    const MOST: u32 = 40;
    use std::sync::atomic::{AtomicU32, Ordering};
    static SAID: AtomicU32 = AtomicU32::new(0);
    let from = std::time::Instant::now();
    let result = work();
    let took = from.elapsed().as_millis();
    if took >= SEEN_MS && SAID.fetch_add(1, Ordering::Relaxed) < MOST {
        log(&format!("slow: {what} took {took} ms"));
    }
    result
}

fn log(line: &str) {
    use std::io::Write;
    let ms = uptime().as_millis();
    let Some(path) = exe_sibling("prybar.log") else {
        return;
    };
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{ms:>7} [{}] {line}", std::process::id());
    }
}

struct Args {
    edge: Option<Edge>,
    hide_explorer: bool,
    restore_explorer: bool,
    quit_after_secs: Option<u32>,
    restart: bool,
    quit: bool,
}

impl Args {
    fn parse() -> Args {
        let mut args = Args {
            edge: None,
            hide_explorer: false,
            restore_explorer: false,
            quit_after_secs: None,
            restart: false,
            quit: false,
        };
        let mut iter = std::env::args().skip(1);
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--restart" => args.restart = true,
                "--quit" => args.quit = true,
                "--hide-explorer" => args.hide_explorer = true,
                "--restore-explorer" => args.restore_explorer = true,
                "--edge" => args.edge = iter.next().and_then(|v| Edge::parse(&v)),
                "--quit-after" => {
                    args.quit_after_secs = iter.next().and_then(|v| v.parse().ok());
                }
                _ => {}
            }
        }
        args
    }
}

/// Puts Explorer's taskbar back when the app exits, including on panic unwinding.
struct ExplorerGuard;

impl Drop for ExplorerGuard {
    fn drop(&mut self) {
        menuhost::close();
        if RESTARTING.get() {
            return;
        }
        if EXPLORER_HIDDEN.get() {
            let state = explorer::restore();
            log(&format!("explorer restored, state={state}"));
        }
        if tray::give_back(false) {
            log("tray: role given back on exit");
        }
    }
}

fn mtime(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Loads `prybar.json`; a missing file means defaults, a broken one is an error.
fn load_config(path: &PathBuf) -> std::result::Result<Config, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Config::parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e.to_string()),
    }
}

/// Applies `config`: explorer visibility first, then every bar is rebuilt.
fn apply(config: &Config, force_hide_explorer: bool) {
    throne::configure(&config.throne);
    widgets::rebuild(&config.widgets, &config.containers, &config.removed_parts);
    theme::refresh(config_file().as_deref(), &config.appearance.theme);
    let hide = config.hide_explorer_taskbar || force_hide_explorer;
    let control = CONTROL.get();
    if hide != EXPLORER_HIDDEN.get() {
        EXPLORER_HIDDEN.set(hide);
        if hide {
            explorer::hide();
            log(&format!(
                "explorer hidden, startup state={:?}",
                explorer::startup_state()
            ));
            log(&explorer::hide_minimized_windows());
        } else {
            explorer::restore();
        }
    }
    if let Some(control) = control {
        unsafe {
            if hide {
                SetTimer(Some(control), TIMER_HIDE_EXPLORER, 100, None);
            } else {
                let _ = KillTimer(Some(control), TIMER_HIDE_EXPLORER);
            }
        }
    }

    bar::destroy_all();
    LAID_OUT_FOR.set(monitor_rects());
    let monitors = monitors::list();
    let mut planned = Vec::new();
    for (index, bar_config) in config.bars.iter().enumerate().filter(|(_, b)| b.enabled) {
        match monitors::resolve(&monitors, bar_config.monitor) {
            Some((monitor_index, monitor_rect)) => planned.push(bar::Planned {
                index,
                config: bar_config.clone(),
                monitor_index,
                monitor_rect,
            }),
            None => log(&format!(
                "skipped bar: monitor {:?} not found ({} monitors)",
                bar_config.monitor,
                monitors.len()
            )),
        }
    }
    bar::build(planned, hide && !explorer::startup_autohide(), config);
    sync_tray(config.tray.enabled);
    sync_win_key(config);
}

/// Starts or stops the Windows key hook to match the config.
fn sync_win_key(config: &Config) {
    let (Some(control), true) = (CONTROL.get(), config.start.enabled && config.start.win_key)
    else {
        jtb_win::winkey::uninstall();
        return;
    };
    match jtb_win::winkey::install(control, WM_APP_WINKEY) {
        Ok(()) => {}
        Err(error) => log(&format!("start: the Windows key hook failed: {error}")),
    }
}

/// Takes or gives back the tray role to match the config.
fn sync_tray(enabled: bool) {
    if enabled == tray::is_active() {
        return;
    }
    if enabled {
        match tray::create(on_tray_packet, on_icon_query, on_taskbar_pos) {
            Ok(()) => log("tray: role taken, Explorer's Shell_TrayWnd sent to the bottom"),
            Err(e) => log(&format!("tray: could not take the role: {e}")),
        }
    } else {
        tray::give_back(false);
        TRAY_ICONS.with_borrow_mut(|icons| *icons = TrayIcons::default());
        log("tray: role given back");
    }
}

/// A notify icon packet from the tray window. Returns whether it was taken.
/// Apps that crash never delete their icon; forget the icons whose owner window is gone.
fn drop_dead_tray_icons() -> bool {
    if TRAY_ICONS.with_borrow_mut(|icons| icons.drop_dead(tray::owner_alive)) {
        log("tray: dropped icons of exited apps");
        true
    } else {
        false
    }
}

/// Windows removes the microphone indicator when the last app lets go of the mic, but that delete
/// has been seen not to arrive; the icon is then dropped once the privacy store shows no user.
fn drop_stale_microphone_icon() {
    const MIC_ICON_ID: u32 = 101;
    const IDLE_SECONDS: u32 = 5;
    let key = TRAY_ICONS.with_borrow(|icons| icons.find_by_id(MIC_ICON_ID).map(|i| i.key));
    let from_explorer = key.is_some_and(|key| {
        tasks::process_path(key.owner)
            .is_some_and(|path| path.to_lowercase().ends_with("explorer.exe"))
    });
    let Some(key) = key.filter(|_| from_explorer) else {
        MIC_IDLE_SECONDS.set(0);
        return;
    };
    if jtb_win::privacy::microphone_in_use() != Some(false) {
        MIC_IDLE_SECONDS.set(0);
        return;
    }
    MIC_IDLE_SECONDS.set(MIC_IDLE_SECONDS.get() + 1);
    if MIC_IDLE_SECONDS.get() >= IDLE_SECONDS {
        MIC_IDLE_SECONDS.set(0);
        if TRAY_ICONS.with_borrow_mut(|icons| icons.forget(key)) {
            log("tray: microphone icon dropped, no app is using the microphone");
            bar::invalidate_all();
        }
    }
}

fn on_tray_packet(data: &[u8]) -> bool {
    let Some(packet) = traypacket::parse_notify(data) else {
        log(&format!("tray: packet of {} bytes ignored", data.len()));
        return false;
    };
    let owner = tasks::process_path(packet.hwnd)
        .and_then(|path| path.rsplit('\\').next().map(str::to_string))
        .unwrap_or_default();
    let valid = packet.is_valid();
    if packet.is_shell_status_icon() {
        return false;
    }
    // Explorer ignores a modify of an icon it does not hold. An app that deleted its icon may keep
    // modifying it, also from a new instance; a modify for any other unknown icon is taken as an
    // add, since some apps never add an icon again after the bar took the tray.
    let app_deleted = (owner.clone(), packet.id);
    if packet.message == traypacket::NIM_DELETE {
        APP_DELETED.with_borrow_mut(|set| set.insert(app_deleted.clone()));
    } else if packet.message == traypacket::NIM_ADD {
        APP_DELETED.with_borrow_mut(|set| set.remove(&app_deleted));
    }
    if packet.is_modify() {
        let key = packet.key();
        let (deleted, known) =
            TRAY_ICONS.with_borrow(|icons| (icons.was_deleted(key), icons.knows(key)));
        let by_app = !known && APP_DELETED.with_borrow(|set| set.contains(&app_deleted));
        if deleted || by_app {
            log(&format!(
                "tray: modify of a deleted icon refused owner={owner} id={}",
                packet.id
            ));
            return false;
        }
    }
    let icon = if valid && packet.wants_icon() {
        let id = next_icon_id();
        tasks::icon_from_handle(packet.icon_handle, id).map(Arc::new)
    } else {
        None
    };
    let drawn = icon.is_some();
    let changes = packet.changes(icon);
    let (total, redraw) = TRAY_ICONS.with_borrow_mut(|icons| {
        let mut redraw = false;
        for change in changes {
            redraw |= icons.apply(change);
        }
        (icons.len(), redraw)
    });
    log(&format!(
        "tray: message={} owner={owner} id={} flags={:#x} tip={:?} valid={valid} icon={drawn} icons={total}",
        packet.message, packet.id, packet.flags, packet.tip
    ));
    if redraw {
        bar::invalidate_all();
    }
    valid
}

/// Answers where an icon is on screen; none when it is not one of the bar's, so Explorer answers.
fn on_icon_query(data: &[u8]) -> Option<isize> {
    let query = traypacket::parse_icon_query(data)?;
    let key = TrayKey {
        owner: query.hwnd,
        id: query.id,
    };
    let at = TRAY_ICONS.with_borrow(|icons| {
        icons
            .visible()
            .filter(|i| i.icon.is_some())
            .position(|i| i.key == key)
    })?;
    let rect = bar::tray_icon_screen_rect(icons_bar(), at)?;
    let (x, y) = match query.message {
        1 => (rect.left, rect.top),
        2 => (rect.right, rect.bottom),
        _ => return None,
    };
    log(&format!(
        "tray: icon rect asked message={} hwnd={:#x} id={} -> ({x}, {y})",
        query.message, query.hwnd, query.id
    ));
    Some(traypacket::pack_point(x, y))
}

fn next_icon_id() -> u64 {
    let id = NEXT_ICON_ID.get();
    NEXT_ICON_ID.set(id + 1);
    id
}

/// The icons the bar with this config index shows in its notification area (the tray icons, then
/// the widgets); none for other bars.
pub fn tray_views(bar_index: usize, hovered: Option<usize>) -> Vec<TrayView> {
    let config = current_config();
    if icons_bar() != bar_index {
        return Vec::new();
    }
    let mut icons: Vec<Arc<Icon>> = Vec::new();
    if config.tray.enabled && tray::is_active() && !widgets::tray_removed() {
        TRAY_ICONS.with_borrow(|list| icons.extend(list.visible().filter_map(|i| i.icon.clone())));
    }
    icons.extend(widgets::tray_icons());
    icons
        .into_iter()
        .enumerate()
        .map(|(at, icon)| TrayView {
            icon,
            hovered: hovered == Some(at),
        })
        .collect()
}

/// The bar with the notification area: where its widget is, else as configured.
pub fn icons_bar() -> usize {
    let tray = current_config().tray.bar;
    widgets::tray_row_bar(tray).unwrap_or(tray)
}

/// The widgets the bar with this config index shows on the bar itself; `hovered` is the cell the
/// pointer is on, counted from the first tray icon (the widgets' cells come last).
pub fn widget_views(
    bar_index: usize,
    tray_cells: usize,
    hovered: Option<usize>,
) -> Vec<WidgetView> {
    let cells = bar_cells(bar_index);
    let first = first_slot_cell();
    let shown: Vec<usize> = cells
        .iter()
        .filter_map(|&at| at.checked_sub(first))
        .collect();
    let hovered = hovered
        .and_then(|at| cells.iter().position(|&c| c == at))
        .and_then(|local| local.checked_sub(tray_cells));
    widgets::bar_views(bar_index, &shown, hovered)
}

/// The cells bar `index` shows in its notification area, in layout order. A cell is numbered
/// across all bars: tray icons, then the widgets in the tray, then the widgets on the bars.
pub fn bar_cells(index: usize) -> Vec<usize> {
    let tray = current_config().tray.bar;
    let first = first_slot_cell();
    let mut cells: Vec<usize> = if index == icons_bar() {
        (0..first).collect()
    } else {
        Vec::new()
    };
    if widgets::has_slots() {
        let slots = widgets::bar_slots(index, tray);
        cells.extend(slots.into_iter().map(|slot| first + slot));
    } else if index == tray {
        cells.extend(first..first + widgets::on_bars());
    }
    cells
}

/// How many cells of the notification area belong to tray icons; the widgets follow them.
fn tray_cell_count() -> usize {
    if widgets::tray_removed() {
        return 0;
    }
    TRAY_ICONS.with_borrow(|icons| icons.visible().filter(|i| i.icon.is_some()).count())
}

/// Whether cell `at` of the notification area or the bar is a widget.
pub fn is_widget_cell(at: usize) -> bool {
    at >= tray_cell_count()
}

/// Turns the volume that the widget in cell `at` stands for.
pub fn wheel_widget(at: usize, notches: f32) {
    if let Some(at) = at.checked_sub(tray_cell_count()) {
        widgets::wheel(at, notches);
    }
}

/// Hands a middle or right click to the widget in cell `at`; false when it does not take it.
pub fn widget_input(at: usize, input: jtb_win::plugin::Input) -> bool {
    let Some(at) = at.checked_sub(tray_cell_count()) else {
        return false;
    };
    !editing() && widgets::input(at, input)
}

/// The name of the widget in cell `at`; none for a tray icon or an empty cell.
pub fn widget_at(at: usize) -> Option<&'static str> {
    at.checked_sub(tray_cell_count())
        .and_then(widgets::name)
        .filter(|name| !name.is_empty())
}

pub fn editing() -> bool {
    widgets::editing()
}

/// Edit mode: turns a flat widget list into rows first, so that there are cells to drop into.
pub fn start_editing() {
    let config = current_config();
    if config.containers.is_empty() {
        let names = config
            .widgets
            .iter()
            .filter(|w| {
                w.place == jtb_core::config::WidgetPlace::Bar
                    || jtb_core::containers::is_fixed_part(&w.name)
            })
            .map(|w| w.name.as_str());
        let mut rows = jtb_core::containers::from_names(names);
        if rows.is_empty() {
            rows.push(jtb_core::containers::Container::new(3));
        }
        save_containers(&rows);
    }
    widgets::set_editing(true);
    bar::invalidate_all();
}

pub fn stop_editing() {
    widgets::set_editing(false);
    bar::invalidate_all();
}

pub fn widget_rows() -> Vec<jtb_core::containers::Container> {
    current_config().containers
}

/// The container slot of widget cell `at`; none for a tray cell.
fn slot_of(at: usize) -> Option<usize> {
    at.checked_sub(tray_cell_count())?
        .checked_sub(widgets::in_tray())
}

/// What is being dragged onto the widget cells.
#[derive(Clone, Copy)]
pub enum Dragged {
    /// The widget in this cell of the bar.
    Cell(usize),
    /// A widget or a new row from the widgets window.
    Widget(&'static str),
    Row(usize),
}

struct CellDrag {
    /// The bar the drag is over, and its cells by slot.
    bar: usize,
    /// The rows and where their cells were when the drag reached them: aiming at the previewed
    /// ones would move the target from under the pointer.
    base: Vec<jtb_core::containers::Container>,
    cells: Vec<(usize, jtb_core::scene::Rect)>,
    across: bool,
    preview: Option<(Vec<jtb_core::containers::Container>, Vec<usize>)>,
}

thread_local! {
    static DRAG: RefCell<Option<CellDrag>> = const { RefCell::new(None) };
}

pub fn has_containers() -> bool {
    !current_config().containers.is_empty()
}

/// What `dragged` would do at `point`; the outer none means it stays as it was.
fn placing(drag: &CellDrag, dragged: Dragged, point: POINT) -> Option<Option<Placing<'static>>> {
    let (x, y) = (point.x as f32, point.y as f32);
    if !bar::over_bar(point) {
        return Some(None);
    }
    let tray = current_config().tray.bar;
    let bar = (drag.bar != tray).then_some(drag.bar);
    // Where among all rows a new one goes if dropped here.
    let new_row_at = || {
        let spans: Vec<(f32, f32)> = drag
            .cells
            .iter()
            .map(|(_, c)| {
                if drag.across {
                    (c.left, c.right)
                } else {
                    (c.top, c.bottom)
                }
            })
            .collect();
        let along = if drag.across { x } else { y };
        let on_bar: Vec<_> = drag.base.iter().filter(|r| r.bar == bar).cloned().collect();
        let nth = jtb_core::containers::row_boundary(&on_bar, &spans, along);
        jtb_core::containers::insert_index(&drag.base, bar, nth)
    };
    if let Dragged::Row(cells) = dragged {
        let at = new_row_at();
        return Some(Some(Placing::Row { cells, at, bar }));
    }
    let slot = drag
        .cells
        .iter()
        .find(|(_, c)| x >= c.left && x < c.right && y >= c.top && y < c.bottom)
        .map(|&(slot, _)| slot);
    let Some(to) = slot else {
        // In a gap between cells the last target stands.
        let inside = |low: fn(&jtb_core::scene::Rect) -> f32,
                      high: fn(&jtb_core::scene::Rect) -> f32,
                      at: f32| {
            drag.cells.iter().any(|(_, c)| low(c) <= at)
                && drag.cells.iter().any(|(_, c)| high(c) > at)
        };
        let gap = inside(|c| c.left, |c| c.right, x) && inside(|c| c.top, |c| c.bottom, y);
        if gap {
            return None;
        }
        return Some(match dragged {
            Dragged::Widget(name) => Some(Placing::NewRow {
                name,
                at: new_row_at(),
                bar,
            }),
            // Off the cells of its own bar a widget is being removed instead.
            Dragged::Cell(at) => slot_of(at)
                .filter(|&from| {
                    jtb_core::containers::row_of(&drag.base, from)
                        .is_some_and(|row| drag.base[row].bar != bar)
                })
                .map(|from| Placing::Split {
                    from,
                    at: new_row_at(),
                    bar,
                }),
            Dragged::Row(_) => None,
        });
    };
    // The task list covers most of its bar, so a drop on it makes a row above or below it.
    let under = drag.base.iter().flat_map(|r| r.slots()).nth(to).flatten();
    if under == Some(jtb_core::containers::TASKS) {
        let row = jtb_core::containers::row_of(&drag.base, to)?;
        let after = drag.cells.iter().any(|&(slot, c)| {
            slot == to
                && match drag.across {
                    true => x > (c.left + c.right) / 2.0,
                    false => y > (c.top + c.bottom) / 2.0,
                }
        });
        let at = row + usize::from(after);
        match dragged {
            Dragged::Widget(name) if name != jtb_core::containers::TASKS => {
                return Some(Some(Placing::NewRow { name, at, bar }));
            }
            Dragged::Cell(cell) => {
                if let Some(from) = slot_of(cell).filter(|&from| from != to) {
                    return Some(Some(Placing::Split { from, at, bar }));
                }
            }
            _ => {}
        }
    }
    Some(match dragged {
        Dragged::Cell(at) => slot_of(at).map(|from| Placing::Move { from, to }),
        Dragged::Widget(name) => Some(Placing::Widget { name, slot: to }),
        Dragged::Row(_) => None,
    })
}

/// Shows the rows as they would be if `dragged` were let go at `point`; true when it can be.
pub fn drag_over(dragged: Dragged, point: POINT) -> bool {
    let over = bar::bar_at(point);
    let stale = DRAG.with_borrow(|drag| {
        drag.as_ref()
            .is_none_or(|d| over.is_some_and(|b| b != d.bar))
    });
    if stale {
        // The cells are read with the rows as saved.
        drag_cancel();
        let base = widget_rows();
        let Some((index, cells, across)) = bar::slot_rects(point) else {
            return false;
        };
        if base.is_empty() {
            return false;
        }
        let slots = widgets::bar_slots(index, current_config().tray.bar);
        DRAG.set(Some(CellDrag {
            bar: index,
            base,
            cells: slots.into_iter().zip(cells).collect(),
            across,
            preview: None,
        }));
    }
    let change = DRAG.with_borrow_mut(|drag| {
        let drag = drag.as_mut()?;
        let next = placing(drag, dragged, point)?
            .and_then(|p| jtb_core::containers::preview(&drag.base, p));
        (next != drag.preview).then(|| {
            drag.preview = next.clone();
            next.unwrap_or_else(|| (drag.base.clone(), Vec::new()))
        })
    });
    if let Some((rows, marked)) = change {
        show_rows(&rows, marked);
    }
    DRAG.with_borrow(|drag| drag.as_ref().is_some_and(|d| d.preview.is_some()))
}

fn show_rows(rows: &[jtb_core::containers::Container], marked: Vec<usize>) {
    widgets::set_targets(marked);
    let config = current_config();
    widgets::rebuild(&config.widgets, rows, &config.removed_parts);
    bar::invalidate_all();
}

/// Ends a drag, saving what its preview showed; false when it showed nothing.
pub fn drag_end() -> bool {
    let Some(drag) = DRAG.take() else {
        return false;
    };
    show_rows(&drag.base, Vec::new());
    let Some((rows, _)) = drag.preview else {
        return false;
    };
    save_containers(&rows);
    editor::fill();
    true
}

pub fn drag_cancel() {
    if let Some(drag) = DRAG.take() {
        show_rows(&drag.base, Vec::new());
    }
}

/// A cell was dragged off the widgets in edit mode: a widget goes alone, an empty cell takes its
/// row with it.
pub fn drag_off(at: usize) {
    let Some(slot) = slot_of(at) else {
        return;
    };
    let mut rows = widget_rows();
    let changed = jtb_core::containers::remove(&mut rows, slot)
        || jtb_core::containers::row_of(&rows, slot)
            .is_some_and(|row| jtb_core::containers::drop_row(&mut rows, row));
    if changed {
        save_containers(&rows);
        editor::fill();
    }
}

/// The first cell of the container slots in a bar's notification area cells.
pub fn first_slot_cell() -> usize {
    tray_cell_count() + widgets::in_tray()
}

/// Outlines the container cells while a widget is being dragged.
pub fn arrange_widgets(on: bool) {
    if widgets::outline(on) {
        bar::invalidate_all();
    }
}

/// A widget was dragged from cell `from` onto cell `to`: saves the new order in the config file.
pub fn drop_widget(from: usize, to: usize) {
    let (Some(from), Some(to)) = (widget_at(from), widget_at(to)) else {
        return;
    };
    let config = current_config();
    edit_config(|root| {
        jtb_core::widget::move_widget(root, &config.widgets, from, to);
    });
}

/// A right click on widget cell `at`: the widget's settings.
pub fn widget_menu(hwnd: HWND, at: usize) {
    if editing() {
        return;
    }
    if widget_input(at, jtb_win::plugin::Input::Right) {
        return;
    }
    if is_start_cell(at) {
        start_context_menu(hwnd);
        return;
    }
    use jtb_core::containers::{CLOCK, TASKS, TRAY};
    if matches!(widget_at(at), Some(CLOCK | TASKS | TRAY)) {
        bar_menu(hwnd);
        return;
    }
    if widget_at(at) == Some("media") {
        media_menu(hwnd);
        return;
    }
    let Some(path) = config_file() else {
        return;
    };
    let Some(widget) = widget_at(at).and_then(widgets::create) else {
        // An empty cell has no settings, only its place.
        if shell::popup_menu(hwnd, &[("Edit widgets", true)]) == Some(0) {
            editor::open();
        }
        return;
    };
    let root = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    if widgetconfig::open(widget, &root) {
        editor::open();
    }
}

fn media_menu(hwnd: HWND) {
    use jtb_win::media::Command;
    let items = [
        ("Previous", true),
        ("Play or pause", true),
        ("Next", true),
        ("-", false),
        ("Edit widgets", true),
    ];
    match shell::popup_menu(hwnd, &items) {
        Some(0) => jtb_win::media::send(Command::Previous),
        Some(1) => jtb_win::media::send(Command::Toggle),
        Some(2) => jtb_win::media::send(Command::Next),
        Some(4) => editor::open(),
        _ => {}
    }
}

/// Writes the containers to the config file.
pub fn save_containers(rows: &[jtb_core::containers::Container]) {
    let config = current_config();
    let removed =
        jtb_core::containers::removed_parts(&config.containers, rows, &config.removed_parts);
    edit_config(|root| {
        if let (Some(root), Ok(rows)) = (root.as_object_mut(), serde_json::to_value(rows)) {
            root.insert("containers".to_string(), rows);
            if removed.is_empty() {
                root.remove("removed_parts");
            } else {
                root.insert("removed_parts".to_string(), removed.into());
            }
        }
    });
}

/// Turns the switch `key` under `section` of the config file for the bar `bar` alone.
fn toggle_on_bar(section: &str, key: &str, now: &OnBars, bar: usize) {
    let value = now.toggled(bar, current_config().bars.len()).to_json();
    edit_config(|root| {
        if let Some(root) = root.as_object_mut() {
            let values = root.entry(section).or_insert_with(|| serde_json::json!({}));
            if let Some(values) = values.as_object_mut() {
                values.insert(key.to_string(), value);
            }
        }
    });
}

/// Whether the widget in cell `at` is expanded on bar `bar`.
pub fn panel_open(at: usize, bar: usize) -> bool {
    let config = current_config();
    match widget_at(at) {
        Some("media") => config.media.big_cover.on(bar),
        Some("weather") => !config.weather.collapsed.on(bar),
        Some("memory") => config.memory.expanded.on(bar),
        Some("ai-usage") => config.ai_usage.expanded.on(bar),
        _ => false,
    }
}

/// Shows or hides the big cover of the now playing widget on bar `bar`.
pub fn toggle_big_cover(bar: usize) {
    toggle_on_bar("media", "big_cover", &current_config().media.big_cover, bar);
}

/// Collapses or expands the weather widget's panel on bar `bar`.
pub fn toggle_weather_panel(bar: usize) {
    let now = current_config().weather.collapsed;
    toggle_on_bar("weather", "collapsed", &now, bar);
}

pub fn toggle_memory_panel(bar: usize) {
    let now = current_config().memory.expanded;
    toggle_on_bar("memory", "expanded", &now, bar);
}

pub fn toggle_usage_panel(bar: usize) {
    let now = current_config().ai_usage.expanded;
    toggle_on_bar("ai_usage", "expanded", &now, bar);
}

/// Changes the config file as JSON, keeping what the change does not touch, and applies it.
pub fn edit_config(change: impl FnOnce(&mut serde_json::Value)) {
    let Some(path) = STATE.with_borrow(|s| s.as_ref().and_then(|s| s.config_path.clone())) else {
        log("widgets: no config file to save to");
        return;
    };
    let saved = std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|text| {
            serde_json::from_str::<serde_json::Value>(&text).map_err(|e| e.to_string())
        })
        .and_then(|mut root| {
            let before = root.clone();
            change(&mut root);
            if root == before {
                return Ok(());
            }
            let text = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
            let temp = path.with_extension("json.tmp");
            std::fs::write(&temp, text + "\n")
                .and_then(|()| std::fs::rename(&temp, &path))
                .map_err(|e| e.to_string())
        });
    match saved {
        Ok(()) => poll_config(),
        Err(e) => log(&format!("widgets: the change is not saved: {e}")),
    }
}

/// Whether cell `at` holds a part of the bar that was made a widget.
pub fn is_part_cell(at: usize) -> bool {
    widget_at(at).is_some_and(jtb_core::containers::is_fixed_part)
}

/// A click on a part of the bar in a cell; unlike an icon's, a quick second one counts.
pub fn click_part(at: usize) {
    if let Some(at) = at.checked_sub(tray_cell_count()).filter(|_| !editing()) {
        widgets::click(at);
    }
}

/// The length of the clock at the end of a bar (pixels at 100% scale along it); none when the
/// clock was made a widget.
pub fn fixed_clock_extent(horizontal: bool) -> f32 {
    if widgets::clock_placed() {
        return 0.0;
    }
    jtb_core::clock::extent(&clock_format(), horizontal)
}

/// The icon drawn in cell `at` of the notification area (the cells follow `tray_views`).
fn tray_icon_at(at: usize) -> Option<TrayIcon> {
    TRAY_ICONS.with_borrow(|icons| {
        icons
            .visible()
            .filter(|i| i.icon.is_some())
            .nth(at)
            .cloned()
    })
}

/// The tooltip of the icon or widget in cell `at`; none when it has no text.
pub fn tray_tooltip(at: usize) -> Option<String> {
    let tray_cells = tray_cell_count();
    if at >= tray_cells {
        return widgets::tooltip(at - tray_cells);
    }
    tray_icon_at(at)
        .map(|i| i.tooltip)
        .filter(|tip| !tip.is_empty())
}

/// The cursor in screen coordinates as the callback messages carry it: x low, y high.
fn cursor_word() -> u32 {
    let mut at = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut at);
    }
    (at.x as u16 as u32) | ((at.y as u16 as u32) << 16)
}

/// Passes a mouse event on an icon to the app that owns it.
pub fn tray_mouse(at: usize, event: Mouse) {
    let tray_cells = tray_cell_count();
    if at >= tray_cells {
        if matches!(
            event,
            Mouse::Down {
                side: Side::Left,
                double: false
            }
        ) {
            widgets::click(at - tray_cells);
        }
        return;
    }
    let Some(icon) = tray_icon_at(at) else { return };
    let owner = icon.key.owner;
    if icon.callback_message == 0 || !tray::owner_alive(owner) {
        return;
    }
    if matches!(event, Mouse::Down { .. }) {
        tray::allow_foreground(owner);
    }
    let mouse = cursor_word();
    for message in icon.mouse_messages(event) {
        let (wparam, lparam) = icon.callback_params(message, mouse);
        if !tray::notify_owner(owner, icon.callback_message, wparam, lparam) {
            log(&format!(
                "tray: owner {owner:#x} did not take message {message:#x}"
            ));
        }
    }
}

/// A button press on an icon; two presses within the double click time make a double click.
pub fn tray_press(at: usize, side: Side) {
    // In edit mode widgets are only arranged.
    if editing() && is_widget_cell(at) {
        return;
    }
    let slot = side as usize;
    let now = std::time::Instant::now();
    let limit = std::time::Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }));
    let mut last = LAST_PRESS.get();
    let double = last[slot].is_some_and(|t| now.duration_since(t) <= limit);
    last[slot] = if double { None } else { Some(now) };
    LAST_PRESS.set(last);
    tray_mouse(at, Mouse::Down { side, double });
}

/// The pointer moved from icon `before` to icon `now` (either may be none) or within one.
pub fn tray_hover_events(before: Option<usize>, now: Option<usize>) {
    widgets::hover(now.and_then(|at| at.checked_sub(tray_cell_count())));
    if before == now {
        if let Some(at) = now {
            tray_mouse(at, Mouse::Move);
        }
        return;
    }
    if let Some(at) = before {
        tray_mouse(at, Mouse::Leave);
    }
    if let Some(at) = now {
        tray_mouse(at, Mouse::Enter);
    }
}

fn current_settings() -> Option<(Config, bool)> {
    STATE.with_borrow(|s| {
        s.as_ref()
            .map(|s| (s.config.clone(), s.force_hide_explorer))
    })
}

/// Reloads the config file when it changed; a bad file keeps the last good config.
fn poll_config() {
    let Some((path, seen)) = STATE.with_borrow(|s| {
        s.as_ref()
            .and_then(|s| s.config_path.clone().map(|p| (p, s.config_mtime)))
    }) else {
        return;
    };
    if theme::refresh(Some(&path), &current_config().appearance.theme) {
        bar::invalidate_all();
    }
    let now = mtime(&path);
    if now == seen {
        return;
    }
    let loaded = load_config(&path);
    let changed = STATE.with_borrow_mut(|s| {
        let state = s.as_mut()?;
        state.config_mtime = now;
        match loaded {
            Ok(config) if config != state.config => {
                let redraw_only = state.config.needs_no_new_bars(&config);
                state.config = config;
                Some(redraw_only)
            }
            Ok(_) => None,
            Err(e) => {
                log(&format!("config error, keeping the previous one: {e}"));
                None
            }
        }
    });
    let Some(redraw_only) = changed else {
        return;
    };
    log("config reloaded");
    if redraw_only {
        // `apply` would destroy and recreate every bar.
        let config = current_config();
        throne::configure(&config.throne);
        widgets::rebuild(&config.widgets, &config.containers, &config.removed_parts);
        theme::refresh(config_file().as_deref(), &config.appearance.theme);
        bar::restyle(&config.appearance);
    } else if let Some((config, force)) = current_settings() {
        apply(&config, force);
    }
}

/// The skies of the weather widget in cell `at`, when its pictures can move.
pub fn animation_at(at: usize) -> Vec<(jtb_core::widgeticon::Sky, bool)> {
    at.checked_sub(tray_cell_count())
        .map(widgets::animation)
        .unwrap_or_default()
}

/// What a bar button stands for.
enum Click {
    Window {
        id: isize,
        key: String,
    },
    Header {
        key: String,
        name: String,
        windows: Vec<isize>,
        pin: Option<usize>,
    },
    Start,
}

impl Click {
    fn kind(&self) -> &'static str {
        match self {
            Click::Window { .. } => "window",
            Click::Header { .. } => "group header",
            Click::Start => "start button",
        }
    }

    /// Key of the group the button belongs to.
    fn key(&self) -> &str {
        match self {
            Click::Window { key, .. } | Click::Header { key, .. } => key,
            Click::Start => "start",
        }
    }
}

fn current_config() -> Config {
    STATE.with_borrow(|s| s.as_ref().map(|s| s.config.clone()).unwrap_or_default())
}

pub(crate) fn clock_format() -> String {
    current_config().clock.format
}

pub(crate) fn clock_months() -> u32 {
    current_config().clock.months
}

fn state_file() -> Option<PathBuf> {
    exe_sibling("prybar.state.json")
}

fn load_state() {
    let Some(path) = state_file() else { return };
    match std::fs::read_to_string(&path) {
        Ok(text) => match UiState::parse(&text) {
            Ok(state) => UI_STATE.set(state),
            Err(e) => log(&format!("state file ignored: {e}")),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log(&format!("state file not read: {e}")),
    }
}

fn save_state() {
    let Some(path) = state_file() else { return };
    let json = UI_STATE.with_borrow(|s| s.to_json());
    if let Err(e) = std::fs::write(&path, json) {
        log(&format!("state file not written: {e}"));
    }
}

fn order_file() -> Option<PathBuf> {
    exe_sibling("prybar.windows.json")
}

fn load_order() -> Vec<SavedWindow> {
    let Some(path) = order_file() else {
        return Vec::new();
    };
    load_order_file(&path).unwrap_or_else(|e| {
        log(&format!("window order ignored and removed: {e}"));
        Vec::new()
    })
}

fn write_order(json: &str) {
    let Some(path) = order_file() else { return };
    if let Err(e) = write_order_file(&path, json) {
        log(&format!("window order not written: {e}"));
    }
}

/// `None` when the thread could not be started; saving is then skipped.
fn order_writer() -> Option<&'static mpsc::Sender<String>> {
    static WRITER: OnceLock<Option<mpsc::Sender<String>>> = OnceLock::new();
    WRITER
        .get_or_init(|| {
            let (sender, receiver) = mpsc::channel::<String>();
            let spawned = std::thread::Builder::new()
                .name("window-order-writer".into())
                .spawn(move || {
                    // Background mode also lowers this thread's disk I/O priority.
                    unsafe {
                        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
                    }
                    while let Ok(mut json) = receiver.recv() {
                        while let Ok(newer) = receiver.try_recv() {
                            json = newer;
                        }
                        let _ = std::panic::catch_unwind(|| write_order(&json));
                    }
                });
            match spawned {
                Ok(_) => Some(sender),
                Err(e) => {
                    log(&format!("window order writer not started: {e}"));
                    None
                }
            }
        })
        .as_ref()
}

/// Hands the window order to the writer thread when it changed since the last call. The UI thread
/// never waits for the disk, and a failed write only reaches the log.
fn queue_order_save() {
    let order = TASKS.with_borrow(|list| list.order());
    let changed = QUEUED_ORDER.with_borrow_mut(|queued| {
        let changed = *queued != order;
        if changed {
            queued.clone_from(&order);
        }
        changed
    });
    if let (true, Some(writer)) = (changed, order_writer()) {
        let _ = writer.send(order_to_json(&order));
    }
}

/// Which bar something is asked about: its place in `bars`, and the monitor whose windows it
/// shows (`None` shows every window).
#[derive(Clone, Copy)]
pub struct BarRef {
    pub index: usize,
    pub monitor: Option<RECT>,
}

fn effective_pins(config: &Config, at: BarRef) -> Vec<PinConfig> {
    UI_STATE.with_borrow(|s| s.effective_pins(&config.pins, at.index, config.bars.len()))
}

fn effective_groups(config: &Config) -> Vec<GroupConfig> {
    UI_STATE.with_borrow(|s| s.effective_groups(&config.groups))
}

/// The icon of an executable, loaded once.
fn exe_icon(path: &str) -> Option<Arc<Icon>> {
    EXE_ICONS.with_borrow_mut(|cache| {
        cache
            .entry(path.to_string())
            .or_insert_with(|| tasks::exe_icon(path, next_icon_id()).map(Arc::new))
            .clone()
    })
}

/// The Start button art, read once per configured file name; `None` gives the drawn button.
fn start_frames(image: &str) -> Option<StartFrames> {
    if image.trim().is_empty() {
        return None;
    }
    START_ART.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|(loaded, _)| loaded != image) {
            *cache = Some((image.to_string(), load_start_art(image)));
        }
        cache.as_ref().and_then(|(_, frames)| frames.clone())
    })
}

fn load_start_art(image: &str) -> Option<StartFrames> {
    let path = if std::path::Path::new(image).is_absolute() {
        PathBuf::from(image)
    } else {
        exe_sibling(image)?
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => {
            log(&format!("start art not read, drawing the button: {e}"));
            return None;
        }
    };
    let art = match startart::load(&bytes) {
        Ok(art) => art,
        Err(e) => {
            log(&format!("start art ignored, drawing the button: {e}"));
            return None;
        }
    };
    log(&format!(
        "start art loaded, frames {}x{}",
        art.normal.width, art.normal.height
    ));
    let icon = |frame: startart::Frame| {
        Arc::new(Icon {
            id: next_icon_id(),
            width: frame.width,
            height: frame.height,
            bgra: frame.bgra,
        })
    };
    Some([icon(art.normal), icon(art.hot), icon(art.pressed)])
}

/// The Start button at rest.
pub(crate) fn start_view(config: &StartConfig) -> StartView {
    StartView {
        frames: start_frames(&config.image),
        blend: 0.0,
        pressed: false,
        size: config.size as f32,
    }
}

/// Opens the menu for the Start widget, whose place was noted before the click.
pub(crate) fn open_start() {
    run_start(&current_config().start);
}

fn start_row(config: &StartConfig) -> (ButtonView, Click) {
    let view = ButtonView {
        title: config.label.clone(),
        active: false,
        hovered: false,
        minimized: false,
        flashing: false,
        attention: false,
        title_changed: false,
        status_changed: false,
        activity: ActivityState::default(),
        child: false,
        header: false,
        idle: false,
        closable: false,
        close_slide: 0.0,
        close_hot: false,
        drag: Drag::None,
        offset_x: 0.0,
        offset_y: 0.0,
        lifted: false,
        start: Some(start_view(config)),
        tiling: Default::default(),
        effect: None,
        icon: None,
    };
    (view, Click::Start)
}

/// Called when the Start button is pressed, before the menu can react to the click.
pub fn note_start_press(menu_may_be_open: bool) {
    START_MENU_OPEN_AT_PRESS.set(menu_may_be_open && menuhost::menu_visible());
}

/// Remembers where the Start button the user just clicked is, for `run_start`.
pub fn note_start_rect(rect: RECT) {
    START_RECT.set(Some(rect));
}

/// Remembers which bar the Start button was clicked on: Open-Shell asks where the taskbar is and
/// opens the menu on that side.
pub fn note_start_bar(edge: Edge, rect: RECT, window: HWND) {
    START_BAR_WINDOW.set(window.0 as isize);
    let abe = match edge {
        Edge::Left => 0,
        Edge::Top => 1,
        Edge::Right => 2,
        Edge::Bottom => 3,
    };
    START_BAR.set(Some((abe, rect)));
}

fn on_taskbar_pos(process: u32) -> Option<(u32, RECT)> {
    if bar::fullscreen_active() {
        return None;
    }
    let pos = START_BAR.get()?;
    log(&format!(
        "start: taskbar position asked by process {process} -> {pos:?}"
    ));
    Some(pos)
}

/// Whether the Start button opens the built-in menu: asked for, or `auto` without Open-Shell.
fn uses_stock_menu(config: &StartConfig) -> bool {
    match config.menu {
        StartMenu::Auto => !std::path::Path::new(&config.command).is_file(),
        menu => menu == StartMenu::Stock,
    }
}

/// Right click on the Start button: Open-Shell's own menu, when Open-Shell is the start menu.
fn start_context_menu(hwnd: HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
    let config = current_config().start;
    let shift = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
    if shift || uses_stock_menu(&config) {
        return;
    }
    let items = [
        ("Open-Shell Menu", false),
        ("-", true),
        ("Windows Explorer", true),
        ("Open", true),
        ("Open All Users", true),
        ("-", true),
        ("Settings", true),
        ("Exit", true),
    ];
    let folder = |path: &str| launch_app("explorer.exe", &[path.to_string()]);
    match logged_popup(hwnd, &items) {
        Some(2) => folder("shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"),
        Some(3) => folder("shell:Start Menu"),
        Some(4) => folder("shell:Common Start Menu"),
        Some(6) => launch_app(&config.command, &["-settings".to_string()]),
        Some(7) => launch_app(&config.command, &["-exit".to_string()]),
        _ => {}
    }
}

fn run_start(config: &StartConfig) {
    if uses_stock_menu(config) {
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        let (edge, bar) = match START_BAR.get() {
            Some((abe, r)) => {
                let e = match abe {
                    0 => Edge::Left,
                    1 => Edge::Top,
                    2 => Edge::Right,
                    _ => Edge::Bottom,
                };
                (e, r)
            }
            None => (Edge::Bottom, RECT::default()),
        };
        let button = START_RECT.take().unwrap_or(bar);
        let hwnd = HWND(START_BAR_WINDOW.get() as *mut _);
        let monitor = unsafe { MonitorFromRect(&button, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor_rect = if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            info.rcWork
        } else {
            button
        };
        log(&format!(
            "start: opening stock flat start menu at button {button:?}"
        ));
        stockmenu::toggle(hwnd, edge, bar, button, monitor_rect);
        return;
    }

    if START_MENU_OPEN_AT_PRESS.take() {
        // Pressing the button takes the menu's focus and closes it; opening it again would make
        // this click a no-op. A menu that is still up after the release is closed by the toggle.
        let mut open = menuhost::menu_visible();
        for _ in 0..12 {
            if !open {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            open = menuhost::menu_visible();
        }
        if !open {
            log("start: the menu was open at the press and closed by it, not opening it again");
            return;
        }
        log("start: the menu was open at the press and still is, closing it");
    }
    log(&format!(
        "start button: {} {:?}",
        config.command, config.args
    ));
    let held = START_RECT.take();
    if let Some(button) = held.filter(|_| config.in_process) {
        let started = std::time::Instant::now();
        let fallback = config.clone();
        let opened = open_in_process(config, button, move |result| match result {
            Ok(text) => log(&format!(
                "start: opened Open-Shell's menu in this process after {:?}: {text}",
                started.elapsed()
            )),
            Err(error) => {
                log(&format!("start: in-process menu failed: {error}"));
                open_through_explorer(&fallback, held);
            }
        });
        match opened {
            Ok(()) => return,
            Err(error) => log(&format!("start: in-process menu failed: {error}")),
        }
    }
    open_through_explorer(config, held);
}

/// Opens the menu with the command, through Explorer's taskbar when that is how the command works.
fn open_through_explorer(config: &StartConfig, held: Option<RECT>) {
    if let Some(rect) = held {
        let moved = startmenu::move_button(rect);
        log(&format!(
            "start: Open-Shell button asked to move to {rect:?}, now at {moved:?}"
        ));
    }
    let toggle = config
        .command
        .to_ascii_lowercase()
        .ends_with("startmenu.exe")
        && config.args.iter().any(|arg| arg == "-toggle");
    if toggle && startmenu::post_toggle() {
        log("start: posted the toggle message to Explorer's taskbar");
    } else {
        launch_app(&config.command, &config.args);
    }
    if let Some(rect) = held {
        std::thread::spawn(move || hold_start_button(rect));
    }
}

fn open_in_process(
    config: &StartConfig,
    button: RECT,
    done: impl FnOnce(std::result::Result<String, String>) + Send + 'static,
) -> std::result::Result<(), String> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    let (edge, bar) = START_BAR.get().ok_or("no bar was clicked")?;
    let monitor = unsafe { MonitorFromRect(&bar, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err("no monitor information".to_string());
    }
    let dll = std::path::Path::new(&config.command)
        .parent()
        .ok_or("the start command has no folder")?
        .join("StartMenuDLL.dll");
    menuhost::toggle(
        &dll.to_string_lossy(),
        menuhost::StartMenuParams {
            start_button: HWND::default(),
            taskbar: HWND(START_BAR_WINDOW.get() as *mut _),
            start_button_rect: button,
            taskbar_rect: bar,
            monitor_rect: info.rcWork,
            edge,
        },
        done,
    )
}

/// Open-Shell puts its button back about 200 ms after a click and reads it for the menu position
/// at about the same time, so the button is moved again until the menu has opened.
fn hold_start_button(rect: RECT) {
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_millis(700) {
        let at = startmenu::button_rect();
        if at != Some(rect) {
            log(&format!(
                "start: +{} ms Open-Shell button was moved to {at:?}",
                started.elapsed().as_millis()
            ));
            startmenu::move_button(rect);
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    log(&format!(
        "start: Open-Shell log {:?}",
        startmenu::menu_log_geometry()
    ));
}

/// The buttons of one bar, with what a click on each does.
/// What a group's "Turn into tiles" menu offers.
const TILE_CHOICES: [(&str, Option<u16>); 6] = [
    ("When lines get thin", None),
    ("After 3 lines", Some(3)),
    ("After 5 lines", Some(5)),
    ("After 8 lines", Some(8)),
    ("After 12 lines", Some(12)),
    ("Never", Some(jtb_core::buttons::NEVER_TILED)),
];

fn build_bar(at: BarRef, config: &Config, pins: &[PinConfig]) -> Vec<(ButtonView, Click)> {
    let groups = effective_groups(config);
    let (folded, order, names, own_icons, tilings) = UI_STATE.with_borrow(|s| {
        (
            s.folded_on(at.index),
            s.order.clone(),
            s.names.clone(),
            s.own_icons.clone(),
            s.clone(),
        )
    });
    let rules = Rules::with_names(&groups, &names);
    // Once the task list is put on a bar, only the bars it is on have one.
    let listing = bar::task_monitors(&widgets::task_bars(config.tray.bar));
    let listed = match listing.is_empty() {
        true => !config
            .removed_parts
            .iter()
            .any(|p| p == jtb_core::containers::TASKS),
        false => listing.iter().any(|&(index, _)| index == at.index),
    };
    let pins = if listed { pins } else { &[] };
    // A monitor none of them covers would otherwise have its windows nowhere.
    let covered = |window: RECT| listing.iter().any(|&(_, m)| m.is_none_or(|m| m == window));
    let mut bar = TASKS.with_borrow(|tasks| {
        let visible: Vec<Task> = tasks
            .items()
            .iter()
            .filter(|task| {
                listed
                    && at.monitor.is_none_or(|rect| {
                        monitors::rect_of_window(tasks::hwnd_of(task.id))
                            .is_none_or(|r| r == rect || (!listing.is_empty() && !covered(r)))
                    })
            })
            .cloned()
            .collect();
        let icon_of = |id: isize| ICONS.with_borrow(|icons| icons.get(&id).cloned().flatten());
        let blink_dimmed = BLINK_PHASE.get();
        let rows = build_rows(
            &visible,
            pins,
            &rules,
            &folded,
            &order,
            config.grouping.mode,
        );
        // The header shows the icon of a group whose windows all run one executable, so its
        // windows leave theirs out unless the group is set to show them.
        let mut group_shares_exe = false;
        rows.into_iter()
            .map(|row| match row {
                Row::Window { id, child } => {
                    let task = tasks.get(id).cloned().unwrap_or(Task {
                        id,
                        title: String::new(),
                        exe: String::new(),
                        activity: ActivityState::default(),
                    });
                    let key = rules.group_of(&task).key;
                    let flashing = tasks.is_flashing(id);
                    let view = ButtonView {
                        title: task.title.clone(),
                        active: tasks.active() == Some(id),
                        hovered: false,
                        minimized: tasks::is_minimized(id),
                        flashing: flashing && !blink_dimmed,
                        attention: flashing,
                        title_changed: tasks.has_new_title(id),
                        status_changed: tasks.has_status_changed(id),
                        activity: tasks.activity_state(id),
                        child,
                        header: false,
                        idle: false,
                        closable: true,
                        close_slide: 0.0,
                        close_hot: false,
                        drag: Drag::None,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        lifted: false,
                        start: None,
                        tiling: if child {
                            tilings.tiling(&key)
                        } else {
                            Default::default()
                        },
                        effect: tilings.effects.get(&key).map(|e| e.as_str().into()),
                        icon: if child && group_shares_exe && !own_icons.contains(&key) {
                            None
                        } else {
                            icon_of(id)
                        },
                    };
                    (view, Click::Window { id, key })
                }
                Row::Header {
                    key,
                    name,
                    pin,
                    windows,
                    folded,
                } => {
                    let active = windows.iter().any(|id| tasks.active() == Some(*id));
                    let window_exe = |id: &isize| tasks.get(*id).map(|t| t.exe.as_str());
                    group_shares_exe = windows.first().and_then(window_exe).is_some_and(|first| {
                        !first.is_empty()
                            && windows.iter().all(|id| {
                                window_exe(id).is_some_and(|e| e.eq_ignore_ascii_case(first))
                            })
                    });
                    let header_name = name.clone();
                    let title = if windows.is_empty() {
                        name
                    } else {
                        let marker = if folded { "\u{25B8}" } else { "\u{25BE}" };
                        format!("{marker} {name} ({})", windows.len())
                    };
                    let idle = windows.is_empty();
                    let group_flashing = windows.iter().any(|id| tasks.is_flashing(*id));
                    let view = ButtonView {
                        title,
                        active,
                        hovered: false,
                        minimized: windows.iter().all(|id| tasks::is_minimized(*id)),
                        flashing: group_flashing && !blink_dimmed,
                        attention: folded && group_flashing,
                        title_changed: !active && windows.iter().any(|id| tasks.has_new_title(*id)),
                        status_changed: !active
                            && windows.iter().any(|id| tasks.has_status_changed(*id)),
                        activity: windows
                            .first()
                            .map(|id| tasks.activity_state(*id))
                            .unwrap_or_default(),
                        child: false,
                        header: true,
                        idle,
                        closable: false,
                        close_slide: 0.0,
                        close_hot: false,
                        drag: Drag::None,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        lifted: false,
                        start: None,
                        tiling: Default::default(),
                        effect: tilings.effects.get(&key).map(|e| e.as_str().into()),
                        icon: pin
                            .and_then(|i| pins.get(i))
                            .and_then(|p| exe_icon(&p.path))
                            .or_else(|| windows.first().and_then(|id| icon_of(*id))),
                    };
                    (
                        view,
                        Click::Header {
                            key,
                            name: header_name,
                            windows,
                            pin,
                        },
                    )
                }
            })
            .collect::<Vec<_>>()
    });
    if config.start.enabled && !widgets::start_placed() {
        bar.insert(0, start_row(&config.start));
    }
    bar
}

/// Whether the bars have a Start button as their first button.
pub fn start_enabled() -> bool {
    current_config().start.enabled && !widgets::start_placed()
}

/// Whether cell `at` holds the Start widget.
pub fn is_start_cell(at: usize) -> bool {
    widget_at(at) == Some(jtb_core::containers::START)
}

/// What the bar on `monitor` shows, one entry per button.
pub fn bar_views(at: BarRef) -> Vec<ButtonView> {
    let config = current_config();
    let pins = effective_pins(&config, at);
    build_bar(at, &config, &pins)
        .into_iter()
        .map(|(view, _)| view)
        .collect()
}

/// Where the buttons under the header of group `key` are on the bar of `monitor`.
pub fn group_children(at: BarRef, key: &str) -> std::ops::Range<usize> {
    let config = current_config();
    let bar = build_bar(at, &config, &effective_pins(&config, at));
    let header = bar
        .iter()
        .position(|(view, click)| view.header && click.key() == key);
    let first = header.map_or(bar.len(), |at| at + 1);
    let count = bar[first..]
        .iter()
        .take_while(|(view, _)| view.child)
        .count();
    first..first + count
}

/// Unfolds at once and then ripples the buttons in; folds only after they have rippled out. A
/// group clicked while it moves turns back.
fn toggle_fold(key: &str, bar: usize) {
    if bar::reverse_group(key, bar) {
        return;
    }
    if UI_STATE.with_borrow(|s| s.folded_on(bar).contains(key)) {
        finish_fold(key, bar);
        bar::ripple_group(key, bar, false);
    } else if !bar::ripple_group(key, bar, true) {
        finish_fold(key, bar);
    }
}

/// Changes the fold of a group for good.
pub fn finish_fold(key: &str, bar: usize) {
    let bars = current_config().bars.len();
    UI_STATE.with_borrow_mut(|s| s.toggle_fold(key, bar, bars));
    save_state();
    bar::invalidate_all();
}

fn launch_app(path: &str, args: &[String]) {
    if path.is_empty() || !tasks::launch(path, args) {
        log(&format!("launch failed: {path}"));
    }
}

fn exe_of(id: isize) -> String {
    TASKS.with_borrow(|t| t.get(id).map(|t| t.exe.clone()).unwrap_or_default())
}

/// Starts the app a button stands for: the pin's program, else the window's executable.
fn launch_click(click: &Click, pins: &[PinConfig]) {
    match click {
        Click::Window { id, .. } => launch_app(&exe_of(*id), &[]),
        Click::Start => {}
        Click::Header { windows, pin, .. } => match pin.and_then(|i| pins.get(i)) {
            Some(pin) => launch_app(&pin.path, &pin.args),
            None => launch_app(
                &windows.first().map(|id| exe_of(*id)).unwrap_or_default(),
                &[],
            ),
        },
    }
}

/// A click of `button` on the `index`th button of the bar on `monitor`.
/// The windows a button stands for: its own, or all of a group's.
pub fn row_windows(at: BarRef, index: usize) -> Vec<isize> {
    let config = current_config();
    let pins = effective_pins(&config, at);
    match build_bar(at, &config, &pins).into_iter().nth(index) {
        Some((_, Click::Window { id, .. })) => vec![id],
        Some((_, Click::Header { windows, .. })) => windows,
        _ => Vec::new(),
    }
}

/// Brings up the window whose preview was clicked.
pub fn glass_behind(hwnd: HWND, kind: GlassKind) -> std::result::Result<(), String> {
    match kind {
        GlassKind::Clear => jtb_win::glass::clear_behind(hwnd),
        GlassKind::System => jtb_win::glass::system_behind(hwnd),
    }
}

pub fn pick_window(id: isize) {
    let note = tasks::activate_or_minimize(id, false);
    log(&format!("preview: window {id}: {note}"));
}

pub fn click_row(at: BarRef, index: usize, button: Button) {
    let config = current_config();
    let pins = effective_pins(&config, at);
    let Some((view, click)) = build_bar(at, &config, &pins).into_iter().nth(index) else {
        return;
    };
    let target = match click {
        Click::Window { .. } => Target::Window,
        Click::Header { .. } => Target::Header,
        Click::Start => {
            if button == Button::Left {
                run_start(&config.start);
            }
            return;
        }
    };
    match config.mouse.action(target, button) {
        Action::None => {}
        Action::Activate => match &click {
            Click::Window { id, .. } => {
                let foreground = tasks::foreground();
                let active = view.active || foreground == Some(*id);
                log(&format!(
                    "click: window {id} active={} foreground={foreground:?} gui_active={:?}",
                    view.active,
                    tasks::gui_active()
                ));
                let note = tasks::activate_or_minimize(*id, active);
                log(&format!("click: window {id}: {note}"));
            }
            Click::Header { windows, .. } => match windows.first() {
                Some(id) => {
                    tasks::activate_or_minimize(*id, false);
                }
                None => launch_click(&click, &pins),
            },
            Click::Start => {}
        },
        Action::Launch => launch_click(&click, &pins),
        Action::ToggleFold => match &click {
            Click::Header { windows, .. } if windows.is_empty() => launch_click(&click, &pins),
            _ => toggle_fold(click.key(), at.index),
        },
    }
}

/// The window a click on the `index`th button of the bar on `monitor` would activate, if any.
pub fn row_window(at: BarRef, index: usize) -> Option<isize> {
    let config = current_config();
    let pins = effective_pins(&config, at);
    match build_bar(at, &config, &pins).into_iter().nth(index)?.1 {
        Click::Window { id, .. } => Some(id),
        Click::Header { windows, .. } => windows.first().copied(),
        Click::Start => None,
    }
}

/// Closes the window the `index`th button of the bar on `monitor` stands for.
pub fn close_row(at: BarRef, index: usize) {
    let config = current_config();
    let pins = effective_pins(&config, at);
    if let Some((_, Click::Window { id, .. })) =
        build_bar(at, &config, &pins).into_iter().nth(index)
    {
        tasks::close(id);
    }
}

/// Drags the `from`th button of the bar on `monitor` to where the `to`th is.
pub fn reorder(at: BarRef, from: usize, to: usize) {
    let config = current_config();
    let pins = effective_pins(&config, at);
    let bar = build_bar(at, &config, &pins);
    let (Some(source), Some(target)) = (bar.get(from), bar.get(to)) else {
        return;
    };
    if matches!(source.1, Click::Start) || matches!(target.1, Click::Start) {
        return;
    }
    let (from_key, to_key) = (source.1.key().to_string(), target.1.key().to_string());
    if source.0.child {
        if let (Click::Window { id: from_id, .. }, Click::Window { id: to_id, .. }) =
            (&source.1, &target.1)
        {
            if from_key == to_key && from_id != to_id {
                log(&format!("window {from_id} moved to window {to_id}"));
                TASKS.with_borrow_mut(|t| t.move_to(*from_id, *to_id));
                queue_order_save();
                bar::invalidate_all();
            }
        }
        return;
    }
    if from_key == to_key {
        return;
    }
    log(&format!("group {from_key} moved to {to_key}"));
    let mut sequence: Vec<String> = Vec::new();
    for (_, click) in &bar {
        if !sequence.iter().any(|k| k == click.key()) {
            sequence.push(click.key().to_string());
        }
    }
    UI_STATE.with_borrow_mut(|s| s.move_key(&sequence, &from_key, &to_key));
    save_state();
    bar::invalidate_all();
}

struct LinkInfo {
    exes: Vec<String>,
    target_exe: String,
    target_name: String,
    key: String,
}

fn file_stem_of(path: &str) -> String {
    std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn link_info(click: &Click, pins: &[PinConfig], groups: &[GroupConfig]) -> Option<LinkInfo> {
    match click {
        Click::Start => None,
        Click::Window { id, key } => {
            let exe = exe_of(*id);
            is_linkable_exe(&exe).then(|| LinkInfo {
                target_name: file_stem_of(&exe),
                target_exe: exe.clone(),
                exes: vec![exe],
                key: key.clone(),
            })
        }
        Click::Header {
            key, windows, pin, ..
        } => {
            let pin_cfg = pin.and_then(|i| pins.get(i));
            let mut exes = Vec::new();
            let mut push_exe = |candidate: String| {
                if is_linkable_exe(&candidate)
                    && !exes
                        .iter()
                        .any(|e: &String| e.eq_ignore_ascii_case(&candidate))
                {
                    exes.push(candidate);
                }
            };
            if let Some(p) = pin_cfg {
                push_exe(p.path.clone());
            }
            for id in windows {
                push_exe(exe_of(*id));
            }
            let group = group_for_key(groups, key);
            if let Some(g) = group {
                for e in &g.exes {
                    push_exe(e.clone());
                }
            }
            let target_exe = exes.first()?.clone();
            let target_name = pin_cfg
                .map(|p| p.name.trim().to_string())
                .filter(|n| !n.is_empty())
                .or_else(|| group.map(|g| g.name.clone()))
                .unwrap_or_else(|| file_stem_of(&target_exe));
            Some(LinkInfo {
                exes,
                target_exe,
                target_name,
                key: key.clone(),
            })
        }
    }
}

fn group_for_key<'a>(groups: &'a [GroupConfig], key: &str) -> Option<&'a GroupConfig> {
    groups
        .iter()
        .find(|g| format!("group:{}", g.name.to_lowercase()) == key)
}

/// Whether Ctrl+dragging button `from` onto button `to` can pair their executables.
pub fn can_link(at: BarRef, from: usize, to: usize) -> bool {
    if from == to {
        return false;
    }
    let config = current_config();
    let pins = effective_pins(&config, at);
    let groups = effective_groups(&config);
    let bar = build_bar(at, &config, &pins);
    let src = bar
        .get(from)
        .and_then(|(_, c)| link_info(c, &pins, &groups));
    let dst = bar.get(to).and_then(|(_, c)| link_info(c, &pins, &groups));
    matches!((src, dst), (Some(s), Some(d)) if s.key != d.key)
}

/// Pairs the executable(s) of button `from` into button `to`'s group in `prybar.state.json`.
pub fn link(at: BarRef, from: usize, to: usize) {
    if from == to {
        return;
    }
    let config = current_config();
    let pins = effective_pins(&config, at);
    let groups = effective_groups(&config);
    let bar = build_bar(at, &config, &pins);
    let (Some(src), Some(dst)) = (
        bar.get(from)
            .and_then(|(_, c)| link_info(c, &pins, &groups)),
        bar.get(to).and_then(|(_, c)| link_info(c, &pins, &groups)),
    ) else {
        return;
    };
    if src.key == dst.key {
        return;
    }
    let changed = UI_STATE.with_borrow_mut(|s| {
        let Some(group_name) =
            s.pair_exes(&config.groups, &src.exes, &dst.target_exe, &dst.target_name)
        else {
            return false;
        };
        let new_key = format!("group:{}", group_name.to_lowercase());
        s.replace_key(&dst.key, &new_key);
        log(&format!(
            "link: paired {:?} with {:?} into group {group_name:?}",
            src.exes, dst.target_exe
        ));
        true
    });
    if changed {
        save_state();
        bar::invalidate_all();
    }
}

/// Files dropped on a bar become pins.
pub fn pin_files(bar: usize, paths: Vec<String>) {
    let mut added = false;
    for path in paths {
        let (program, args) = if path.to_lowercase().ends_with(".lnk") {
            match shell::resolve_shortcut(&path) {
                Some(resolved) => resolved,
                None => {
                    log(&format!("shortcut not resolved: {path}"));
                    continue;
                }
            }
        } else {
            (path, Vec::new())
        };
        added |= pin_program(bar, &program, args);
    }
    if added {
        save_state();
        bar::invalidate_all();
    }
}

fn pin_program(bar: usize, path: &str, args: Vec<String>) -> bool {
    let config = current_config();
    let name = std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let pin = PinConfig {
        name,
        path: path.to_string(),
        args,
        bar: (config.bars.len() > 1).then_some(bar),
    };
    UI_STATE.with_borrow_mut(|s| s.add_pin(pin, &config.pins))
}

fn logged_popup(hwnd: HWND, items: &[(&str, bool)]) -> Option<usize> {
    let started = std::time::Instant::now();
    let chosen = shell::popup_menu(hwnd, items);
    log(&format!(
        "context menu: choice {chosen:?} after {:?}",
        started.elapsed()
    ));
    chosen
}

fn logged_popup_tree(hwnd: HWND, items: &[MenuItem<'_>]) -> Option<usize> {
    let started = std::time::Instant::now();
    let chosen = shell::popup_menu_tree(hwnd, items);
    log(&format!(
        "context menu: choice {chosen:?} after {:?}",
        started.elapsed()
    ));
    chosen
}

fn unpair_exe_action(config: &Config, old_key: &str, keep_exe: Option<&str>, remove_exe: &str) {
    let changed = UI_STATE.with_borrow_mut(|s| {
        if !s.unpair_exe(&config.groups, remove_exe) {
            return false;
        }
        if let Some(anchor) = keep_exe {
            let next_groups = s.effective_groups(&config.groups);
            let next_key = Rules::new(&next_groups).group_of_exe(anchor).key;
            s.replace_key(old_key, &next_key);
        }
        log(&format!("unpair: removed {remove_exe:?} from {old_key}"));
        true
    });
    if changed {
        save_state();
        bar::invalidate_all();
    }
}

fn unpair_group_action(config: &Config, old_key: &str, group_name: &str, anchor_exe: Option<&str>) {
    let changed = UI_STATE.with_borrow_mut(|s| {
        if !s.unpair_group(&config.groups, group_name) {
            return false;
        }
        if let Some(anchor) = anchor_exe {
            let next_groups = s.effective_groups(&config.groups);
            let next_key = Rules::new(&next_groups).group_of_exe(anchor).key;
            s.replace_key(old_key, &next_key);
        }
        log(&format!("unpair: dissolved group {group_name:?}"));
        true
    });
    if changed {
        save_state();
        bar::invalidate_all();
    }
}

fn effect_menu_items(key: &str) -> (Vec<Option<String>>, Vec<String>) {
    let chosen = UI_STATE.with_borrow(|s| s.effects.get(key).cloned());
    let mut effects = vec![None, Some("none".to_string())];
    effects.extend(effects::names().into_iter().map(Some));
    let labels = effects
        .iter()
        .map(|effect| {
            let label = match effect.as_deref() {
                None => "As the theme says",
                Some("none") => "None",
                Some(name) => name,
            };
            let current = if *effect == chosen { " (current)" } else { "" };
            format!("{label}{current}")
        })
        .collect();
    (effects, labels)
}

/// The right-click menu of the `index`th button of the bar on `monitor`.
pub fn context_menu(at: BarRef, index: usize, hwnd: HWND) {
    let config = current_config();
    let pins = effective_pins(&config, at);
    let groups = effective_groups(&config);
    let Some((_, click)) = build_bar(at, &config, &pins).into_iter().nth(index) else {
        log(&format!("context menu: no button at index {index}"));
        return;
    };
    log(&format!(
        "context menu: button {index} is a {}",
        click.kind()
    ));
    match &click {
        Click::Window { id, key } => {
            let exe = exe_of(*id);
            let exe_label = std::path::Path::new(&exe)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or(&exe);
            let unpair_one = format!("Unpair {exe_label}");
            let group = group_for_key(&groups, key).cloned();
            let (mut effects, effect_labels) = effect_menu_items(key);
            let mut items = vec![
                MenuItem::Action {
                    label: "Pin this app",
                    enabled: !exe.is_empty(),
                    id: 0,
                },
                MenuItem::Action {
                    label: "Create notification rule...",
                    enabled: true,
                    id: 1,
                },
                MenuItem::Submenu {
                    label: "Attention effect",
                    enabled: true,
                    items: effect_labels
                        .iter()
                        .enumerate()
                        .map(|(i, label)| MenuItem::Action {
                            label,
                            enabled: true,
                            id: 20 + i,
                        })
                        .collect(),
                },
            ];
            if group.is_some() && !exe.is_empty() {
                items.push(MenuItem::Submenu {
                    label: "Unpair",
                    enabled: true,
                    items: vec![
                        MenuItem::Action {
                            label: &unpair_one,
                            enabled: true,
                            id: 100,
                        },
                        MenuItem::Action {
                            label: "Unpair all",
                            enabled: true,
                            id: 101,
                        },
                    ],
                });
            }
            items.push(MenuItem::Action {
                label: "Close window",
                enabled: true,
                id: 2,
            });
            match logged_popup_tree(hwnd, &items) {
                Some(0) => {
                    if pin_program(at.index, &exe, Vec::new()) {
                        save_state();
                        bar::invalidate_all();
                    }
                }
                Some(1) => {
                    create_notification_rule(hwnd, *id, &exe);
                }
                Some(2) => tasks::close(*id),
                Some(id) if (20..20 + effects.len()).contains(&id) => {
                    let effect = effects.swap_remove(id - 20);
                    UI_STATE.with_borrow_mut(|s| s.set_effect(key, effect));
                    save_state();
                    bar::invalidate_all();
                }
                Some(100) => unpair_exe_action(&config, key, None, &exe),
                Some(101) => {
                    if let Some(g) = group {
                        unpair_group_action(&config, key, &g.name, None);
                    }
                }
                _ => {}
            }
        }
        Click::Start => start_context_menu(hwnd),
        Click::Header {
            key,
            name,
            pin,
            windows,
        } => {
            let group = group_for_key(&groups, key).cloned();
            let anchor_exe = pin
                .and_then(|i| pins.get(i))
                .map(|p| p.path.clone())
                .or_else(|| windows.first().map(|id| exe_of(*id)));
            let labels: Vec<String> = group
                .as_ref()
                .map(|g| g.exes.iter().map(|e| format!("Unpair {e}")).collect())
                .unwrap_or_default();
            let shown = UI_STATE.with_borrow(|s| s.own_icons.contains(key));
            let first = windows.first().map(|id| exe_of(*id)).unwrap_or_default();
            let one_exe = !first.is_empty()
                && windows
                    .iter()
                    .all(|id| exe_of(*id).eq_ignore_ascii_case(&first));
            let tiling = UI_STATE.with_borrow(|s| s.tiling(key));
            let after: Vec<String> = TILE_CHOICES
                .iter()
                .map(|&(label, value)| {
                    let current = if value == tiling.after {
                        " (current)"
                    } else {
                        ""
                    };
                    format!("{label}{current}")
                })
                .collect();
            let (mut effects, effect_labels) = effect_menu_items(key);
            let mut items = vec![
                MenuItem::Action {
                    label: "Launch new",
                    enabled: true,
                    id: 0,
                },
                MenuItem::Action {
                    label: "Fold or unfold",
                    enabled: true,
                    id: 1,
                },
                MenuItem::Action {
                    label: "Rename...",
                    enabled: true,
                    id: 3,
                },
                // Windows of different programs show their icons anyway.
                MenuItem::Action {
                    label: if shown {
                        "Hide window icons"
                    } else {
                        "Show window icons"
                    },
                    enabled: one_exe,
                    id: 4,
                },
                MenuItem::Action {
                    label: "Unpin",
                    enabled: pin.is_some(),
                    id: 2,
                },
                MenuItem::Separator,
                MenuItem::Action {
                    label: if tiling.own_title {
                        "Put title with the tiles"
                    } else {
                        "Keep title on its own line"
                    },
                    enabled: true,
                    id: 5,
                },
                MenuItem::Submenu {
                    label: "Turn into tiles",
                    enabled: true,
                    items: after
                        .iter()
                        .enumerate()
                        .map(|(i, label)| MenuItem::Action {
                            label,
                            enabled: true,
                            id: 10 + i,
                        })
                        .collect(),
                },
                MenuItem::Submenu {
                    label: "Attention effect",
                    enabled: true,
                    items: effect_labels
                        .iter()
                        .enumerate()
                        .map(|(i, label)| MenuItem::Action {
                            label,
                            enabled: true,
                            id: 20 + i,
                        })
                        .collect(),
                },
            ];
            if !labels.is_empty() {
                let mut sub: Vec<MenuItem<'_>> = labels
                    .iter()
                    .enumerate()
                    .map(|(i, label)| MenuItem::Action {
                        label,
                        enabled: true,
                        id: 100 + i,
                    })
                    .collect();
                sub.push(MenuItem::Separator);
                sub.push(MenuItem::Action {
                    label: "Unpair all",
                    enabled: true,
                    id: 999,
                });
                items.push(MenuItem::Submenu {
                    label: "Unpair",
                    enabled: true,
                    items: sub,
                });
            }
            match logged_popup_tree(hwnd, &items) {
                Some(0) => launch_click(&click, &pins),
                Some(1) => toggle_fold(key, at.index),
                Some(2) => {
                    if let Some(pin) = pin.and_then(|i| pins.get(i)) {
                        UI_STATE.with_borrow_mut(|s| {
                            s.remove_pin(&pin.path, at.index, config.bars.len())
                        });
                        save_state();
                        bar::invalidate_all();
                    }
                }
                Some(3) => {
                    if let Some(new_name) =
                        settings::input_box(hwnd, "Rename group (blank restores default):", name)
                    {
                        let changed = UI_STATE.with_borrow_mut(|s| s.rename_group(key, &new_name));
                        if changed {
                            log(&format!("rename: {key} -> {:?}", new_name.trim()));
                            save_state();
                            bar::invalidate_all();
                        }
                    }
                }
                Some(4) => {
                    UI_STATE.with_borrow_mut(|s| s.toggle_own_icons(key));
                    save_state();
                    bar::invalidate_all();
                }
                Some(5) => {
                    UI_STATE.with_borrow_mut(|s| s.toggle_own_title(key));
                    save_state();
                    bar::invalidate_all();
                }
                Some(id) if (10..10 + TILE_CHOICES.len()).contains(&id) => {
                    let after = TILE_CHOICES[id - 10].1;
                    UI_STATE.with_borrow_mut(|s| s.set_tile_after(key, after));
                    save_state();
                    bar::invalidate_all();
                }
                Some(id) if (20..20 + effects.len()).contains(&id) => {
                    let effect = effects.swap_remove(id - 20);
                    UI_STATE.with_borrow_mut(|s| s.set_effect(key, effect));
                    save_state();
                    bar::invalidate_all();
                }
                Some(999) => {
                    if let Some(g) = group {
                        unpair_group_action(&config, key, &g.name, anchor_exe.as_deref());
                    }
                }
                Some(id) if id >= 100 => {
                    if let Some(entry) = group.as_ref().and_then(|g| g.exes.get(id - 100)) {
                        let keep = anchor_exe.as_deref().filter(|a| {
                            let name = std::path::Path::new(a)
                                .file_name()
                                .and_then(|f| f.to_str())
                                .unwrap_or(a);
                            !a.eq_ignore_ascii_case(entry) && !name.eq_ignore_ascii_case(entry)
                        });
                        unpair_exe_action(&config, key, keep, entry);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Re-reads the window list so windows the shell hook missed show up and closed ones go away.
fn sync_tasks() -> bool {
    let known: HashMap<isize, String> = TASKS.with_borrow(|list| {
        list.items()
            .iter()
            .filter(|t| !t.exe.is_empty())
            .map(|t| (t.id, t.exe.clone()))
            .collect()
    });
    let tasks_changed = TASKS.with_borrow_mut(|list| {
        list.replace_all(tasks::enumerate_with_exe(|id| known.get(&id).cloned()))
    });
    let icons_changed = refresh_icons();
    tasks_changed || icons_changed
}

/// Loads the icon of `id`, keeping the old image (and its cached upload) if the pixels match.
fn load_icon(id: isize) {
    // Asking the window for its icon lets other windows' messages run, which hand out ids too.
    let next = next_icon_id();
    let loaded = tasks::icon(id, next);
    let source = loaded.as_ref().map(|(_, source)| *source);
    let fresh = loaded.map(|(icon, _)| icon);
    ICONS.with_borrow_mut(|icons| {
        let kept = icons
            .get(&id)
            .cloned()
            .flatten()
            .filter(|old| fresh.as_ref().is_some_and(|new| old.same_pixels(new)));
        if kept.is_none() {
            let exe = TASKS.with_borrow(|list| list.get(id).map(|t| t.exe.clone()));
            log(&format!(
                "icon: window {id:#x} exe {:?} icon id {} from {}",
                exe.unwrap_or_default(),
                if fresh.is_some() { next } else { 0 },
                source.unwrap_or("none")
            ));
        }
        icons.insert(id, kept.or_else(|| fresh.map(Arc::new)));
    });
}

/// Loads icons for windows that have none yet and forgets those of closed windows.
fn refresh_icons() -> bool {
    let ids: Vec<isize> = TASKS.with_borrow(|list| list.items().iter().map(|t| t.id).collect());
    let mut changed = false;
    for id in &ids {
        if !ICONS.with_borrow(|icons| icons.contains_key(id)) {
            load_icon(*id);
            changed = true;
        }
    }
    ICONS.with_borrow_mut(|icons| {
        let before = icons.len();
        icons.retain(|id, _| ids.contains(id));
        changed |= icons.len() != before;
    });
    changed
}

fn builtin_clock_changed() -> bool {
    if widgets::clock_placed() {
        LAST_CLOCK.with_borrow_mut(|last| *last = None);
        return false;
    }
    let now = jtb_core::clock::render(&clock_format(), &bar::local_time());
    LAST_CLOCK.with_borrow_mut(|last| {
        if last.as_ref() == Some(&now) {
            false
        } else {
            *last = Some(now);
            true
        }
    })
}

fn fill_exe(list: &mut Tasks, id: isize) {
    if list.get(id).is_some_and(|task| task.exe.is_empty()) {
        list.set_exe(id, tasks::process_path(id).unwrap_or_default());
    }
}

fn effective_rules(config: &Config) -> Vec<NotificationRule> {
    UI_STATE.with_borrow(|s| s.effective_rules(&config.activity.rules))
}

fn create_notification_rule(owner: HWND, id: isize, exe: &str) {
    let exe_name = std::path::Path::new(exe)
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or(if exe.is_empty() { "*" } else { exe });
    let title = TASKS.with_borrow(|list| list.get(id).map(|t| t.title.clone()).unwrap_or_default());
    let prompt_text = format!("Rule for {exe_name} ([filter] prompt [| working [| idle]]):");
    let initial = r"waiting for input|\[y/n\]|\?|approve";
    if let Some(input) = settings::input_box(owner, &prompt_text, initial) {
        if let Some(rule) = activity::parse_rule_input(exe_name, &input) {
            log(&format!("created notification rule: {rule:?}"));
            UI_STATE.with_borrow_mut(|s| s.add_rule(rule));
            save_state();
            let config = current_config();
            let rules = effective_rules(&config);
            TASKS.with_borrow_mut(|list| {
                if let Some(state) = activity::classify_title(&rules, exe, &title) {
                    list.set_activity_state(id, state);
                    if state == ActivityState::Prompt {
                        list.set_flashing(id, true);
                    }
                }
            });
            bar::invalidate_all();
        }
    }
}

fn on_shell_hook(code: usize, id: isize) {
    let config = current_config();
    let rules = effective_rules(&config);

    TASKS.with_borrow_mut(|list| match code {
        tasks::HSHELL_FLASH => {
            if tasks::is_taskbar_window(id) {
                list.upsert(id, tasks::title(id));
                fill_exe(list, id);
                if !list.is_flashing(id) {
                    let exe = list.get(id).map(|t| t.exe.as_str()).unwrap_or("");
                    log(&format!("flash: window {id} ({exe:?}) raised alert"));
                }
                list.set_flashing(id, true);
            }
        }
        tasks::HSHELL_WINDOWCREATED | tasks::HSHELL_REDRAW => {
            if tasks::is_taskbar_window(id) {
                let old_task = list.get(id).cloned();
                let old_title = old_task.as_ref().map(|t| t.title.clone()).unwrap_or_default();
                let old_state = old_task.as_ref().map(|t| t.activity).unwrap_or_default();
                let new_title = tasks::title(id);
                fill_exe(list, id);
                let exe = list.get(id).map(|t| t.exe.clone()).unwrap_or_default();

                if config.activity.record_title_changes && old_title != new_title && !old_title.is_empty() {
                    log(&format!("title_change: id={id} exe={exe:?} old={old_title:?} new={new_title:?}"));
                }

                let classified = config
                    .activity
                    .enabled
                    .then(|| activity::classify_title(&rules, &exe, &new_title))
                    .flatten();
                let redraw = code == tasks::HSHELL_REDRAW;
                let (state, alert) = activity::title_update(old_state, classified, redraw);
                if classified.is_some() {
                    if config.activity.record_title_changes && old_state != state {
                        log(&format!("activity: id={id} state={state:?} (was {old_state:?})"));
                    }
                    if old_state == ActivityState::Working && state == ActivityState::Idle {
                        log(&format!("activity: window {id} ({exe:?}) transitioned Working -> Idle (status change raised)"));
                        list.set_status_changed(id, true);
                    }
                }
                if let Some(alert) = alert {
                    if alert && !list.is_flashing(id) {
                        log(&format!("activity: window {id} ({exe:?}) entered Prompt (alert raised)"));
                    }
                    list.set_flashing(id, alert);
                }
                list.set_activity_state(id, state);

                list.upsert(id, new_title);
            } else {
                list.remove(id);
            }
        }
        tasks::HSHELL_WINDOWDESTROYED | tasks::HSHELL_WINDOWREPLACED => list.remove(id),
        tasks::HSHELL_WINDOWACTIVATED | tasks::HSHELL_RUDEAPPACTIVATED => {
            if id == 0 {
                list.set_active(None);
            } else if tasks::is_taskbar_window(id) {
                list.upsert(id, tasks::title(id));
                fill_exe(list, id);
                list.set_active(Some(id));
            }
        }
        _ => {}
    });
    if code == tasks::HSHELL_REDRAW && TASKS.with_borrow(|list| list.contains(id)) {
        load_icon(id);
    }
    refresh_icons();
    queue_order_save();
    bar::invalidate_all();
}

/// The config file being watched, if the layout did not come from the command line.
fn config_file() -> Option<PathBuf> {
    STATE.with_borrow(|s| s.as_ref().and_then(|s| s.config_path.clone()))
}

/// Right click on empty bar space.
pub fn bar_menu(hwnd: HWND) {
    let about_label = jtb_core::about::menu_label(env!("JTB_VERSION"));
    match shell::popup_menu(
        hwnd,
        &[
            ("Edit widgets", config_file().is_some()),
            ("Advanced options...", true),
            ("Restart", true),
            (about_label.as_str(), true),
            ("Quit", true),
        ],
    ) {
        Some(0) => editor::open(),
        Some(1) => match config_file() {
            Some(path) => settings::open(path),
            None => log("settings: the layout came from the command line, there is no config file"),
        },
        Some(2) => restart(),
        Some(3) => {
            let exe = std::env::current_exe()
                .ok()
                .map(|p| p.display().to_string());
            let cfg = config_file().map(|p| p.display().to_string());
            about::open(hwnd, env!("JTB_VERSION"), exe, cfg);
        }
        Some(4) => quit(),
        _ => {}
    }
}

/// Signals the running app to restart, by spawning a new instance and ending this message loop.
pub fn restart() {
    let Ok(exe) = std::env::current_exe() else {
        log("restart: could not determine current_exe");
        return;
    };
    let args: Vec<std::ffi::OsString> = STARTUP_ARGS.with_borrow(|a| a.clone());
    log(&format!("restart: launching {:?} with {:?}", exe, args));

    RESTARTING.set(true);
    menuhost::close();
    jtb_win::flyout::release_hook();
    bar::destroy_all();
    if tray::give_back(false) {
        log("tray: role given back before restart");
    }

    match std::process::Command::new(&exe).args(&args).spawn() {
        Ok(_) => {
            log("restart: new instance launched, exiting");
            unsafe { PostQuitMessage(0) };
        }
        Err(e) => {
            log(&format!("restart: failed to launch new instance: {e}"));
            RESTARTING.set(false);
            if let Some((config, force)) = current_settings() {
                apply(&config, force);
            }
        }
    }
}

/// Removes all appbars and ends the message loop.
pub fn quit() {
    jtb_win::winkey::uninstall();
    menuhost::close();
    jtb_win::flyout::release_hook();
    bar::destroy_all();
    unsafe { PostQuitMessage(0) };
}

/// Prints the version to the console that started the app; the app has no console of its own.
fn print_version() {
    use windows::Win32::Foundation::GENERIC_WRITE;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Console::{
        AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE,
    };
    unsafe {
        let redirected = GetStdHandle(STD_OUTPUT_HANDLE).is_ok_and(|h| !h.is_invalid());
        if !redirected && AttachConsole(ATTACH_PARENT_PROCESS).is_ok() {
            if let Ok(out) = CreateFileW(
                w!("CONOUT$"),
                GENERIC_WRITE.0,
                FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            ) {
                let _ = SetStdHandle(STD_OUTPUT_HANDLE, out);
            }
        }
    }
    println!("prybar {}", env!("JTB_VERSION"));
}

fn main() -> Result<()> {
    if std::env::args()
        .skip(1)
        .any(|a| a == "--version" || a == "-V")
    {
        print_version();
        return Ok(());
    }
    std::panic::set_hook(Box::new(|info| log(&format!("panic: {info}"))));
    let startup_args: Vec<std::ffi::OsString> = std::env::args_os()
        .skip(1)
        .filter(|a| a != "--restart" && a != "--quit")
        .collect();
    STARTUP_ARGS.with_borrow_mut(|a| *a = startup_args);

    let args = Args::parse();
    if args.restart {
        unsafe {
            if let Ok(hwnd) = FindWindowW(w!("JustTheBarControl"), PCWSTR::null()) {
                if !hwnd.0.is_null() {
                    log("restart: signaling running PryBar to restart");
                    let _ = PostMessageW(Some(hwnd), WM_APP_RESTART, WPARAM(0), LPARAM(0));
                    println!("Signaled running PryBar to restart.");
                    return Ok(());
                }
            }
        }
        println!("PryBar is not currently running. Starting a new instance...");
    }
    if args.quit {
        unsafe {
            if let Ok(hwnd) = FindWindowW(w!("JustTheBarControl"), PCWSTR::null()) {
                if !hwnd.0.is_null() {
                    log("quit: signaling running PryBar to quit");
                    let _ = PostMessageW(Some(hwnd), WM_APP_QUIT, WPARAM(0), LPARAM(0));
                    println!("Signaled running PryBar to quit.");
                    return Ok(());
                }
            }
        }
        println!("PryBar is not running.");
        return Ok(());
    }

    log(&format!(
        "start version={} quit_after={:?} restore={}",
        env!("JTB_VERSION"),
        args.quit_after_secs,
        args.restore_explorer
    ));
    // Not before the returns above: a running older version still reads the old names.
    if let Ok(exe) = std::env::current_exe() {
        for failed in jtb_core::oldfiles::rename(&exe) {
            log(&failed);
        }
    }
    load_state();
    if args.restore_explorer {
        let state = explorer::restore();
        log(&format!("explorer restored, state={state}"));
        tray::give_back(true);
        log("tray: sent TaskbarCreated");
        return Ok(());
    }

    let (config, config_path) = match args.edge {
        Some(edge) => (Config::single(edge, false), None),
        None => {
            let path = exe_sibling("prybar.json");
            let config = match path.as_ref().map(load_config) {
                Some(Ok(config)) => config,
                Some(Err(e)) => {
                    log(&format!("config error, using defaults: {e}"));
                    Config::default()
                }
                None => Config::default(),
            };
            (config, path)
        }
    };
    let config_mtime = config_path.as_ref().and_then(mtime);
    STATE.set(Some(State {
        config: config.clone(),
        config_path,
        config_mtime,
        force_hide_explorer: args.hide_explorer,
    }));

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        bar::register_class()?;

        let instance = GetModuleHandleW(None)?;
        let control_class = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: w!("JustTheBarControl"),
            lpfnWndProc: Some(control_proc),
            ..Default::default()
        };
        RegisterClassW(&control_class);
        // A hidden top-level window: it gets the display-change broadcast and owns the timers.
        let control = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("JustTheBarControl"),
            w!("justthebar control"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        CONTROL.set(Some(control));

        let _guard = ExplorerGuard;
        SHELLHOOK_MESSAGE.set(tasks::register_shell_hook(control));
        sync_tasks();
        let saved_order = load_order();
        TASKS.with_borrow_mut(|list| list.apply_order(&saved_order));
        queue_order_save();
        TASKS.with_borrow_mut(|list| {
            let active = tasks::foreground().filter(|id| list.contains(*id));
            list.set_active(active);
        });
        bar::play_intro();
        apply(&config, args.hide_explorer);
        SetTimer(Some(control), TIMER_CLOCK, 1000, None);
        SetTimer(Some(control), TIMER_WIDGETS, 100, None);
        SetTimer(Some(control), TIMER_CONFIG, 1000, None);
        SetTimer(Some(control), TIMER_ZORDER, 200, None);
        jtb_win::fullscreen::watch_focus(log);
        if let Some(secs) = args.quit_after_secs {
            SetTimer(Some(control), TIMER_QUIT, secs * 1000, None);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

extern "system" fn control_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            match wparam.0 {
                TIMER_HIDE_EXPLORER => {
                    for line in explorer::quiet_open_shell_buttons() {
                        log(&line);
                    }
                    // Explorer keeps its taskbar out of a fullscreen app's way; hiding and
                    // showing it again meanwhile set off display changes in a game.
                    if !bar::fullscreen_active() && explorer::enforce_hidden() {
                        log(&format!(
                            "explorer taskbar was visible, hid it again; {}",
                            jtb_win::fullscreen::describe_foreground()
                        ));
                    }
                }
                TIMER_CLOCK => {
                    let mut dirty = false;
                    dirty |= timed("dead tray icons", drop_dead_tray_icons);
                    timed("microphone icon", drop_stale_microphone_icon);
                    dirty |= timed("widgets", widgets::refresh);
                    dirty |= timed("tasks", sync_tasks);
                    dirty |= builtin_clock_changed();
                    timed("order save", queue_order_save);
                    if dirty {
                        bar::invalidate_all();
                        bar::refresh_tip();
                    }
                    let now = explorer::snapshot();
                    LAST_SNAPSHOT.with_borrow_mut(|last| {
                        if *last != now {
                            log(&format!("changed: {now}"));
                            *last = now;
                        }
                    });
                }
                TIMER_WIDGETS => {
                    if widgets::refresh_quick() {
                        bar::invalidate_all();
                        bar::refresh_tip();
                    }
                    BLINK_COUNTER.set((BLINK_COUNTER.get() + 1) % 5);
                    if BLINK_COUNTER.get() == 0 {
                        let has_flashing = TASKS
                            .with_borrow(|t| t.items().iter().any(|item| t.is_flashing(item.id)));
                        if has_flashing {
                            BLINK_PHASE.set(!BLINK_PHASE.get());
                            bar::invalidate_all();
                        } else if BLINK_PHASE.get() {
                            BLINK_PHASE.set(false);
                            bar::invalidate_all();
                        }
                    }
                    if let Some(line) = jtb_win::flyout::tick() {
                        log(&line);
                    }
                    for line in jtb_win::flyout::take_lines() {
                        log(&line);
                    }
                    if let Some(line) = jtb_win::langmenu::tick() {
                        log(&line);
                    }
                }
                TIMER_ZORDER => {
                    if let Some(line) = bar::follow_fullscreen() {
                        log(&line);
                    }
                    if let Some(line) = bar::keep_on_top() {
                        log(&line);
                    }
                    if let Some(line) = bar::ensure_reserved() {
                        log(&line);
                    }
                    // A new process gets the space back when registering again does not. The
                    // uptime limit keeps a fault that survives it from restarting in a loop.
                    if bar::reservation_stuck() && uptime() > RESTART_AFTER {
                        log("reserve: still no space for a bar, restarting");
                        restart();
                        return LRESULT(0);
                    }
                    if bar::topmost_stuck() && uptime() > RESTART_AFTER {
                        log("zorder: a bar cannot be raised, restarting");
                        restart();
                        return LRESULT(0);
                    }
                    if tray::follow_explorer() {
                        log("tray: Explorer restarted, took the tray role again");
                    }
                    if !bar::fullscreen_active() && tray::keep_on_top() {
                        log("tray: raised our Shell_TrayWnd");
                    }
                }
                TIMER_DISPLAY => {
                    // The bars stay where they are until the fullscreen window is gone: its video
                    // mode is not the desktop's layout.
                    if bar::fullscreen_active() {
                        return LRESULT(0);
                    }
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_DISPLAY);
                    }
                    if bar::any() && LAID_OUT_FOR.with_borrow(|laid| *laid == monitor_rects()) {
                        log("display settled, monitors unchanged, bars kept");
                        return LRESULT(0);
                    }
                    if let Some((config, force)) = current_settings() {
                        log("display settled, laying out the bars");
                        apply(&config, force);
                    }
                }
                TIMER_CONFIG => poll_config(),
                TIMER_QUIT => {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_QUIT);
                    }
                    log("quit timer fired");
                    quit();
                }
                _ => {}
            }
            LRESULT(0)
        }
        // A game changing the video mode sends a burst of these, some while `apply` is waiting on
        // Explorer; laying out the bars in each of them stacked duplicate bars.
        WM_DISPLAYCHANGE => {
            log(&format!(
                "display change to {}x{}, {} bits",
                lparam.0 & 0xffff,
                (lparam.0 >> 16) & 0xffff,
                wparam.0
            ));
            unsafe { SetTimer(Some(hwnd), TIMER_DISPLAY, DISPLAY_SETTLE_MS, None) };
            LRESULT(0)
        }
        WM_APP_RESTART => {
            log("control: restart message received");
            restart();
            LRESULT(0)
        }
        WM_APP_WINKEY => {
            log("start: Windows key pressed alone");
            bar::press_start_at_cursor();
            LRESULT(0)
        }
        WM_APP_QUIT => {
            log("control: quit message received");
            quit();
            LRESULT(0)
        }
        _ if msg != 0 && msg == SHELLHOOK_MESSAGE.get() => {
            on_shell_hook(wparam.0, lparam.0);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
